//! A picture of the game window for a post (Windows only, and only when it's turned on): the pup's `GameShot`.
//!
//! It finds the RotMG Exalt window and asks Windows for that window's own picture, so other windows in front of it
//! never end up in the post. If Windows can't give it, the screen is copied instead, but only while the game is the
//! window in front; otherwise there's no picture. A minimised game is skipped. Nothing is saved.

/// Whether a window is the game: "RotMG" or "Realm of the Mad God" in its title, not this app's own window or a
/// browser tab about the game, and Unity's window class (or a title starting "RotMG").
pub fn is_game(title: &str, class: &str) -> bool {
    let t = title.to_lowercase();
    if !(t.contains("rotmg") || t.contains("realm of the mad god")) {
        return false;
    }
    // the pup's own window, under either name (Java 2.34.51)
    let me = wbp_core::app_name::get().to_lowercase();
    if ["white bag pup", me.as_str(), "chrome", "firefox", "edge"]
        .iter()
        .any(|w| t.contains(w))
    {
        return false;
    }
    class == "UnityWndClass" || t.starts_with("rotmg")
}

/// A picture `w` by `h`, 0xRRGGBB a pixel, top row first.
pub struct Picture {
    pub w: u32,
    pub h: u32,
    pub rgb: Vec<u32>,
}

/// A blank (all black) picture means Windows couldn't read the game's graphics: fewer than 1 in 50 of every 97th
/// pixel lit.
pub fn looks_blank(px: &[u32]) -> bool {
    let sampled = px.iter().step_by(97);
    let n = px.len().div_ceil(97);
    let lit = sampled.filter(|&&p| p & 0xFF_FFFF != 0).count();
    lit < n / 50
}

/// The picture at most `max_w` wide, keeping its shape, each new pixel the average of the old ones it covers.
pub fn fit(p: Picture, max_w: u32) -> Picture {
    if p.w <= max_w || p.w == 0 {
        return p;
    }
    let w = max_w;
    let h = ((p.h as f64 * (max_w as f64 / p.w as f64)).round() as u32).max(1);
    let (sx, sy) = (p.w as f64 / w as f64, p.h as f64 / h as f64);
    let mut out = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let (y0, y1) = (
            (y as f64 * sy) as u32,
            (((y + 1) as f64 * sy).ceil() as u32).min(p.h).max(1),
        );
        for x in 0..w {
            let (x0, x1) = (
                (x as f64 * sx) as u32,
                (((x + 1) as f64 * sx).ceil() as u32).min(p.w).max(1),
            );
            let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
            for yy in y0..y1.max(y0 + 1) {
                for xx in x0..x1.max(x0 + 1) {
                    let c = p.rgb[(yy * p.w + xx) as usize];
                    r += ((c >> 16) & 255) as u64;
                    g += ((c >> 8) & 255) as u64;
                    b += (c & 255) as u64;
                    n += 1;
                }
            }
            out.push(((r / n) << 16 | (g / n) << 8 | (b / n)) as u32);
        }
    }
    Picture { w, h, rgb: out }
}

/// A JPEG of the picture, at the pup's quality (0.85).
pub fn jpeg(p: &Picture) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(p.rgb.len() * 3);
    for c in &p.rgb {
        bytes.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, *c as u8]);
    }
    let mut out = Vec::new();
    let enc = jpeg_encoder::Encoder::new(&mut out, 85);
    enc.encode(&bytes, p.w as u16, p.h as u16, jpeg_encoder::ColorType::Rgb)
        .ok()?;
    Some(out)
}

/// The game window's picture as a JPEG (at most 1280 wide), or why there's none.
pub fn capture() -> Result<Vec<u8>, String> {
    let p = windows::grab()?;
    jpeg(&fit(p, 1280)).ok_or_else(|| "couldn't make the picture".to_string())
}

#[cfg(not(windows))]
mod windows {
    pub fn grab() -> Result<super::Picture, String> {
        Err("screenshots only work on Windows".into())
    }
}

#[cfg(windows)]
mod windows {
    use super::{is_game, looks_blank, Picture};
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, SRCCOPY,
    };
    use windows_sys::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
    use windows_sys::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetClientRect, GetForegroundWindow, GetWindowTextW, IsIconic,
        IsWindowVisible,
    };

    unsafe extern "system" fn each(h: HWND, found: LPARAM) -> BOOL {
        let found = &mut *(found as *mut Vec<HWND>);
        if IsWindowVisible(h) != 0 {
            let mut t = [0u16; 256];
            let n = GetWindowTextW(h, t.as_mut_ptr(), t.len() as i32).max(0) as usize;
            let mut c = [0u16; 128];
            let m = GetClassNameW(h, c.as_mut_ptr(), c.len() as i32).max(0) as usize;
            if is_game(
                &String::from_utf16_lossy(&t[..n]),
                &String::from_utf16_lossy(&c[..m]),
            ) {
                found.push(h);
            }
        }
        1
    }

    /// The game window: the one in front if it's the game (handy with two clients open), else the first found.
    fn find_game() -> Option<HWND> {
        let mut found: Vec<HWND> = Vec::new();
        unsafe {
            EnumWindows(Some(each), &mut found as *mut Vec<HWND> as LPARAM);
            let front = GetForegroundWindow();
            found
                .iter()
                .copied()
                .find(|&h| h == front)
                .or_else(|| found.first().copied())
        }
    }

    /// Copies a window's client area into a picture: with PrintWindow (its own picture, whatever is in front), or
    /// from the screen (only right while it's in front).
    unsafe fn copy(game: HWND, w: i32, h: i32, print: bool) -> Option<Picture> {
        let screen = GetDC(game);
        if screen.is_null() {
            return None;
        }
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let mut out = None;
        if !mem.is_null() && !bmp.is_null() {
            let old = SelectObject(mem, bmp);
            // PW_CLIENTONLY | PW_RENDERFULLCONTENT: just the inside, including what the graphics card draws
            let ok = if print {
                PrintWindow(game, mem, 3 as PRINT_WINDOW_FLAGS) != 0
            } else {
                BitBlt(mem, 0, 0, w, h, screen, 0, 0, SRCCOPY) != 0
            };
            SelectObject(mem, old);
            if ok {
                let mut info: BITMAPINFO = std::mem::zeroed();
                info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                info.bmiHeader.biWidth = w;
                info.bmiHeader.biHeight = -h; // top row first
                info.bmiHeader.biPlanes = 1;
                info.bmiHeader.biBitCount = 32;
                let mut px = vec![0u32; (w * h) as usize];
                if GetDIBits(
                    mem,
                    bmp,
                    0,
                    h as u32,
                    px.as_mut_ptr().cast(),
                    &mut info,
                    DIB_RGB_COLORS,
                ) != 0
                {
                    for p in &mut px {
                        *p &= 0xFF_FFFF;
                    }
                    out = Some(Picture {
                        w: w as u32,
                        h: h as u32,
                        rgb: px,
                    });
                }
            }
        }
        if !bmp.is_null() {
            DeleteObject(bmp);
        }
        if !mem.is_null() {
            DeleteDC(mem);
        }
        ReleaseDC(game, screen);
        out
    }

    pub fn grab() -> Result<Picture, String> {
        unsafe {
            // real pixels, not ones scaled for 125% or 150% screens
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let game = find_game().ok_or("couldn't find the game window")?;
            if IsIconic(game) != 0 {
                return Err("the game is minimised".into());
            }
            let mut r: RECT = std::mem::zeroed();
            let mut origin = POINT { x: 0, y: 0 };
            if GetClientRect(game, &mut r) == 0 || ClientToScreen(game, &mut origin) == 0 {
                return Err("couldn't read the game window's position".into());
            }
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            if w < 50 || h < 50 {
                return Err("the game window is too small".into());
            }
            // 1. the game window's own picture: right even when other windows are in front of it
            if let Some(p) = copy(game, w, h, true).filter(|p| !looks_blank(&p.rgb)) {
                return Ok(p);
            }
            // 2. otherwise the screen, but only with the game in front, so no other window can be in the picture
            if GetForegroundWindow() != game {
                return Err(
                    "the game was behind another window, so no picture (keep the game in front)"
                        .into(),
                );
            }
            copy(game, w, h, false).ok_or_else(|| "the game window is off screen".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_window_is_the_game() {
        assert!(is_game("RotMG Exalt", "UnityWndClass"));
        assert!(is_game("Realm of the Mad God", "UnityWndClass"));
        assert!(is_game("RotMG Exalt", "Other"), "a title starting RotMG");
        assert!(!is_game("Realm of the Mad God", "Other"));
        assert!(!is_game("RotMG wiki - Google Chrome", "Chrome_WidgetWin_1"));
        assert!(!is_game("White Bag Puppy - RotMG", "SunAwtFrame"));
        assert!(!is_game("Notepad", "UnityWndClass"));
    }

    #[test]
    fn blank_and_fit() {
        assert!(looks_blank(&vec![0; 10_000]));
        let mut px = vec![0; 10_000];
        for p in px.iter_mut().step_by(97).take(10) {
            *p = 0x112233;
        }
        assert!(!looks_blank(&px));
        let p = fit(
            Picture {
                w: 2560,
                h: 1440,
                rgb: vec![0x808080; 2560 * 1440],
            },
            1280,
        );
        assert_eq!((p.w, p.h), (1280, 720));
        assert!(p.rgb.iter().all(|&c| c == 0x808080));
        let small = fit(
            Picture {
                w: 800,
                h: 600,
                rgb: vec![1; 480_000],
            },
            1280,
        );
        assert_eq!(small.w, 800);
        let j = jpeg(&p).unwrap();
        assert_eq!(&j[..2], &[0xFF, 0xD8], "a JPEG");
    }
}
