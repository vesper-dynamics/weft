//! Share one presentation across all pages. Native placements leave the primary intact.
use super::Frame;
use crate::terminal::{cols, rows};
use bd_editor::{Draft, layout::layout};
use bd_ui::{
    Canvas, Position, Role,
    scene::{Layer, Scene},
    surface::Surface,
};
use bd_ui::{Panel, Theme};
use std::io;

pub(crate) fn size() -> (u16, u16) {
    (cols() as u16, rows() as u16)
}

pub(crate) fn colors(theme: Theme) -> Theme {
    if std::env::var_os("NO_COLOR").is_some() {
        Theme::Mono
    } else {
        theme
    }
}

/// The host retains the original prompt and line. Only the cursor row of a
/// wrapped draft needs to be visible while a picker owns focus.
pub(crate) struct Inline<'a> {
    frame: &'a mut Frame,
    prompt: &'a str,
    draft: &'a Draft,
}

impl<'a> Inline<'a> {
    pub fn new(frame: &'a mut Frame, prompt: &'a str, draft: &'a Draft) -> Self {
        Self {
            frame,
            prompt,
            draft,
        }
    }

    pub fn draw(&mut self, mut panel: Panel, size: (u16, u16)) -> io::Result<()> {
        let (w, h) = (usize::from(size.0), usize::from(size.1));
        // Avoid allocating a full grid for extreme terminal reports.
        let h = h.min(bd_ui::surface::CELLS / w);
        let viewport = h as u16;
        let width = w.saturating_sub(1).max(1);
        // Native panels park the primary grid. Remove only our decoration
        // before the terminal can reflow its right edge during a resize.
        if !self.frame.overlay_active()
            && super::graphics::enabled()
            && let Some((column, below)) = self.frame.badge.take()
        {
            let mut out = String::from("\x1b[?2026h\x1b7");
            if below > 0 {
                out.push_str(&format!("\x1b[{below}B"));
            }
            out.push_str(&format!("\x1b[{column}G\x1b[K\x1b8\x1b[?2026l"));
            crate::terminal::emit(&out)?;
        }
        let state = &mut self.frame.inline;
        let display = self
            .frame
            .display
            .as_mut()
            .ok_or_else(|| io::Error::other("missing display"))?;
        if panel.buffer.content.is_empty() {
            let mut tiny = Canvas::new(1, 1, Theme::Mono);
            tiny.text(0, 0, 1, "?", Role::Active);
            panel = tiny.finish();
        }
        if state.scene.is_none() {
            let prompt_rows = self.frame.painted_rows.max(1);
            let top = size
                .1
                .saturating_sub(prompt_rows)
                .saturating_sub(panel.buffer.area.height);
            let Some(fallback) = state.native.draw(display, panel, size, top)? else {
                return Ok(());
            };
            panel = fallback;
        }
        let refresh = state.key != Some(size);
        let mut base = None;
        if refresh {
            if state.scene.is_none() {
                state.pane = super::pane::capture(size);
            }
            if let Some((pane, caret)) = state
                .pane
                .as_ref()
                .and_then(|(source, row)| bd_ui::viewport::anchored(source, *row, viewport))
            {
                base = Some(Layer::new((), pane, Position::new(0, 0)));
                state.anchor = caret.saturating_sub(self.frame.row as u16);
            } else {
                let view = layout(
                    self.prompt,
                    self.draft.text(),
                    self.draft.cursor(),
                    width,
                    &[],
                );
                let row = crate::panel::safe(&view.lines[view.y]);
                let mut c = Canvas::new(width, 1, Theme::Mono);
                c.text(0, 0, width, &row, Role::Body);
                state.anchor = viewport - 1;
                base = Some(Layer::new((), c.finish(), Position::new(0, state.anchor)));
            }
        }
        let height = panel.buffer.area.height;
        let top = state.anchor.checked_sub(height).unwrap_or_else(|| {
            state
                .anchor
                .saturating_add(self.frame.painted_rows.max(1))
                .min(viewport.saturating_sub(height))
        });
        let x = panel.left;
        let layer = Layer::new((), panel, Position::new(x, top));
        if let Some(base) = base {
            let mut scene = Scene::new(base).map_err(io::Error::other)?;
            scene.push(layer).map_err(io::Error::other)?;
            state.scene = Some(scene);
            state.key = Some(size);
        } else if let Some(scene) = &mut state.scene {
            scene.replace(1, layer).map_err(io::Error::other)?;
        }
        let scene = state
            .scene
            .as_ref()
            .ok_or_else(|| io::Error::other("missing overlay"))?;
        let image = state
            .surface
            .draw((w, h), Theme::Mono.into(), |c| scene.paint(c))
            .map_err(io::Error::other)?;
        display.present((w, usize::from(size.1)), image.rows)?;
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Previous {
    native: super::graphics::Native,
    pane: Option<(Panel, u16)>,
    anchor: u16,
    key: Option<(u16, u16)>,
    scene: Option<Scene<()>>,
    surface: Surface,
}
impl Frame {
    pub fn overlay_active(&self) -> bool {
        self.inline.scene.is_some() || self.inline.native.active()
    }
    pub fn attach(&mut self, lease: &mut bd_terminal::Lease) -> io::Result<()> {
        self.display = Some(lease.overlay()?);
        Ok(())
    }
    pub fn restore(&mut self) -> io::Result<()> {
        if let Some(display) = &mut self.display {
            display.close()?;
        }
        self.inline = Previous::default();
        Ok(())
    }
}
