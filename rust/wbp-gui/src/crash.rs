//! Start-up safety net (Java `Crash`): instead of the window flashing and vanishing, a crash is written to
//! rust-crash-report.txt next to the settings (or in your home folder), and a crash while starting shows a pop-up
//! with a hint. Later problems on other threads are only written down.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static STARTING: AtomicBool = AtomicBool::new(true);
static SHOWN: AtomicBool = AtomicBool::new(false);
static DIR: OnceLock<PathBuf> = OnceLock::new();

pub const FILE: &str = "rust-crash-report.txt";

/// The window is up: later problems are only written down, not popped up.
pub fn started() {
    STARTING.store(false, Ordering::SeqCst);
}

/// A plain-words guess at what went wrong.
pub fn hint(what: &str, exe: &str) -> &'static str {
    let all = what.to_lowercase();
    let path = exe.to_lowercase();
    if path.contains("\\temp\\") || path.contains(".zip") {
        "It looks like it was opened straight from the zip. Right-click the zip, choose Extract All, then open Rust Puppy in the extracted folder."
    } else if [
        "access is denied",
        "permission denied",
        "operation not permitted",
        "read-only",
    ]
    .iter()
    .any(|w| all.contains(w))
    {
        "Windows won't let it save files in this folder. This often happens on the Desktop or in OneDrive (Windows Security's Controlled folder access). Move the whole folder somewhere like C:\\RustPuppy and open it from there."
    } else if ["wpcap", "npcap", "packet.dll"]
        .iter()
        .any(|w| all.contains(w))
    {
        "It couldn't load the network tools it needs. Install Npcap (npcap.com) with \"WinPcap API-compatible mode\" ticked, then try again."
    } else if all.contains("out of memory") || all.contains("memory allocation") {
        "It ran out of memory. Close some programs and try again."
    } else {
        "Something unexpected went wrong."
    }
}

fn save(text: &str) -> Option<PathBuf> {
    let mut where_ = Vec::new();
    if let Some(d) = DIR.get() {
        where_.push(d.join(FILE));
    }
    if let Some(d) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        where_.push(d.join(FILE));
    }
    if let Some(h) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        where_.push(PathBuf::from(h).join(format!("puppy-{FILE}")));
    }
    where_.into_iter().find(|f| std::fs::write(f, text).is_ok())
}

/// Catches panics from here on. `dir`: where the settings are.
pub fn install(dir: &Path) {
    let _ = DIR.set(dir.to_path_buf());
    let old = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        old(info);
        let msg = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "a panic".into());
        let at = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_default();
        let thread = std::thread::current().name().unwrap_or("?").to_string();
        let exe = std::env::current_exe()
            .map(|e| e.display().to_string())
            .unwrap_or_default();
        let starting = STARTING.load(Ordering::SeqCst);
        let hint = hint(&msg, &exe);
        let text = format!(
            "{} {} crashed{}.\n\n{hint}\n\nOn {} ({})\nFolder: {}\nApp: {exe}\nThread: {thread}\n\n{msg}\nat {at}\n\n{}\n",
            wbp_core::app_name::get(),
            wbp_core::version::shown(),
            if starting { " while starting" } else { "" },
            std::env::consts::OS,
            std::env::consts::ARCH,
            DIR.get().map(|d| d.display().to_string()).unwrap_or_default(),
            std::backtrace::Backtrace::force_capture()
        );
        let saved = save(&text);
        // a pop-up for a problem while starting (or on the window's own thread), once
        if (starting || thread == "main") && !SHOWN.swap(true, Ordering::SeqCst) {
            let body = format!(
                "{hint}\n\n{}{msg}\nat {at}",
                saved
                    .map(|f| format!("The details are in {}.\nSend that file (or a screenshot of this) to Sophie.\n\n", f.display()))
                    .unwrap_or_default()
            );
            pop_up(
                &format!("{} had a problem", wbp_core::app_name::get()),
                &body,
            );
        }
    }));
}

#[cfg(windows)]
fn pop_up(title: &str, body: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let w = |s: &str| {
        s.encode_utf16()
            .chain(std::iter::once(0))
            .collect::<Vec<u16>>()
    };
    let (t, b) = (w(title), w(body));
    // SAFETY: two NUL-ended UTF-16 strings that outlive the call
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            b.as_ptr(),
            t.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
fn pop_up(_: &str, _: &str) {}

#[cfg(test)]
mod tests {
    #[test]
    fn hints() {
        assert!(
            super::hint("Access is denied. (os error 5)", "C:\\pup\\rust-puppy.exe")
                .starts_with("Windows won't")
        );
        assert!(super::hint(
            "x",
            "C:\\Users\\a\\AppData\\Local\\Temp\\x.zip\\rust-puppy.exe"
        )
        .contains("zip"));
        assert!(super::hint("wpcap.dll not found", "").contains("Npcap"));
        assert_eq!(
            super::hint("index out of bounds", ""),
            "Something unexpected went wrong."
        );
    }
}
