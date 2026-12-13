//! Your own background picture: `background.png` beside the settings (any picture the Java's ImageIO reads: PNG,
//! JPEG, BMP or GIF, whatever it's called), behind the whole window. "background.fit" is fill (cover the window,
//! trimming the overflow), fit (show it all) or stretch; "background.position" which part stays in view (center, top,
//! bottom, left, right). In dark mode it's dimmed so light text reads over it.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, Pos2, Rect, TextureHandle, TextureOptions, Vec2};

/// The file it's read from.
pub fn file(dir: &Path) -> PathBuf {
    dir.join("background.png")
}

/// Reads it (none if there isn't one, or it isn't a picture). Very big ones are made smaller first.
pub fn load(path: &Path) -> Option<egui::ColorImage> {
    let img = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let img = if img.width().max(img.height()) > 4096 {
        img.resize(4096, 4096, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}

/// The picture, once read (and the folder it was looked for in).
#[derive(Default)]
pub struct Picture {
    tex: Option<TextureHandle>,
    looked_in: Option<PathBuf>,
}

impl Picture {
    /// Looks for it in `dir` (once per folder; `again` looks again).
    pub fn find(&mut self, ctx: &egui::Context, dir: &Path, again: bool) {
        if self.looked_in.as_deref() == Some(dir) && !again {
            return;
        }
        self.looked_in = Some(dir.to_path_buf());
        self.tex = load(&file(dir))
            .map(|img| ctx.load_texture("background-picture", img, TextureOptions::LINEAR));
    }

    pub fn have(&self) -> bool {
        self.tex.is_some()
    }

    /// Where it goes in `area`, by `fit` and `position` (as the Java's backdrop works it out).
    pub fn place(size: Vec2, area: Rect, fit: &str, position: &str) -> Rect {
        let (sw, sh) = (area.width() / size.x, area.height() / size.y);
        let (w, h) = match fit {
            "stretch" => (area.width(), area.height()),
            "fit" => (size.x * sw.min(sh), size.y * sw.min(sh)),
            _ => (size.x * sw.max(sh), size.y * sw.max(sh)),
        };
        let mut x = area.left() + (area.width() - w) / 2.0;
        let mut y = area.top() + (area.height() - h) / 2.0;
        match position {
            "top" => y = area.top(),
            "bottom" => y = area.bottom() - h,
            "left" => x = area.left(),
            "right" => x = area.right() - w,
            _ => {}
        }
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
    }

    /// Paints it over `area` (on the page colour, which shows around it in "fit"); dimmed in dark mode.
    pub fn paint(
        &self,
        ui: &egui::Ui,
        area: Rect,
        fit: &str,
        position: &str,
        page: Color32,
        dark: bool,
    ) {
        let p = ui.painter_at(area);
        p.rect_filled(area, 0.0, page);
        let Some(t) = &self.tex else { return };
        let r = Self::place(t.resolution_vec2(), area, fit, position);
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        p.image(t.id(), r, uv, Color32::WHITE);
        if dark {
            p.rect_filled(
                area,
                0.0,
                Color32::from_rgba_unmultiplied(0x16, 0x12, 0x1D, 150),
            );
        }
    }

    /// A small preview of it filling `r`.
    pub fn preview(&self, ui: &egui::Ui, r: Rect) {
        if let Some(t) = &self.tex {
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            ui.painter_at(r).image(
                t.id(),
                Self::place(t.resolution_vec2(), r, "fill", "center"),
                uv,
                Color32::WHITE,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_fit_and_stretch() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 500.0));
        let pic = Vec2::new(200.0, 200.0);
        // fill covers the window: 1000 x 1000, centred (the top and bottom trimmed)
        assert_eq!(
            Picture::place(pic, area, "fill", "center"),
            Rect::from_min_size(Pos2::new(0.0, -250.0), Vec2::new(1000.0, 1000.0))
        );
        assert_eq!(Picture::place(pic, area, "fill", "top").top(), 0.0);
        // fit shows all of it: 500 x 500 in the middle
        assert_eq!(
            Picture::place(pic, area, "fit", "center"),
            Rect::from_min_size(Pos2::new(250.0, 0.0), Vec2::new(500.0, 500.0))
        );
        assert_eq!(Picture::place(pic, area, "fit", "right").right(), 1000.0);
        assert_eq!(Picture::place(pic, area, "stretch", "center"), area);
    }

    #[test]
    fn reads_a_jpeg_called_png() {
        let dir = std::env::temp_dir().join(format!("wbp-picture-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let img = image::RgbImage::from_pixel(8, 4, image::Rgb([200, 100, 50]));
        img.save_with_format(file(&dir), image::ImageFormat::Jpeg)
            .unwrap();
        let got = load(&file(&dir)).unwrap();
        assert_eq!(got.resolution(), [8, 4]);
        assert!(load(&dir.join("none.png")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
