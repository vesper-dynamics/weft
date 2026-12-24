//! Choose native overlays only on local graphics terminals. Keep all font I/O here.
use bd_terminal::{Graphic, Overlay};
use bd_ui::{Panel, raster::Fonts};
use std::{env, fs, io, sync::OnceLock};

pub(super) fn enabled() -> bool {
    if bd_terminal::Capabilities::detect().multiplexed
        || ["SSH_TTY", "SSH_CONNECTION", "ZELLIJ"]
            .iter()
            .any(|v| env::var_os(v).is_some())
    {
        return false;
    }
    match env::var("WEFT_OVERLAY").as_deref() {
        Ok("graphics") => true,
        Ok(_) => false,
        Err(_) => env::var("TERM_PROGRAM").is_ok_and(|s| s.eq_ignore_ascii_case("kwi")),
    }
}

// A local display must never start a shell helper, inspect scrollback or
// inherit a user-controlled executable from the working directory.
fn fonts(wide: bool) -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    static WIDE: OnceLock<Fonts> = OnceLock::new();
    let cache = if wide { &WIDE } else { &FONTS };
    cache.get_or_init(|| {
        let mut fonts = Fonts::default();
        for path in [
            "/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf",
            "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
            "/usr/share/fonts/dejavu-sans-mono-fonts/DejaVuSansMono.ttf",
            "/usr/share/fonts/noto/NotoSansMono-Regular.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/noto/NotoSansSymbols2-Regular.ttf",
        ] {
            if let Ok(bytes) = fs::read(path) {
                fonts.add(bytes);
            }
        }
        if wide {
            for path in [
                "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            ] {
                if let Ok(bytes) = fs::read(path)
                    && fonts.add(bytes)
                {
                    break;
                }
            }
        }
        fonts
    })
}

/// Stay on the text path once an unsupported glyph or resize forced a fallback.
#[derive(Default)]
pub(super) struct Native {
    previous: Option<(Panel, (u16, u16))>,
}
impl Native {
    pub fn active(&self) -> bool {
        self.previous.is_some()
    }
    pub fn draw(
        &mut self,
        display: &mut Overlay,
        panel: Panel,
        size: (u16, u16),
        top: u16,
    ) -> io::Result<Option<Panel>> {
        if !enabled() {
            return Ok(Some(panel));
        }
        if self.previous.as_ref().is_some_and(|(old, dimensions)| {
            *dimensions == size
                && old.top == top
                && old.left == panel.left
                && old.buffer == panel.buffer
        }) {
            return Ok(None);
        }
        let cell = bd_terminal::cell_pixels().unwrap_or((9, 19));
        let wide = panel
            .buffer
            .content
            .iter()
            .any(|c| unicode_width::UnicodeWidthStr::width(c.symbol()) > 1);
        let Some(rgb) = fonts(wide).paint(&panel, cell) else {
            if self.previous.take().is_some() {
                display.close()?;
            }
            return Ok(Some(panel));
        };
        let area = panel.buffer.area;
        let image = Graphic {
            origin: (panel.left, top),
            cells: (area.width, area.height),
            pixels: (
                usize::from(area.width) * cell.0,
                usize::from(area.height) * cell.1,
            ),
            rgb: &rgb,
        };
        if display.present_graphic(size, image)? {
            let mut panel = panel;
            panel.top = top;
            self.previous = Some((panel, size));
        }
        Ok(None)
    }
}
