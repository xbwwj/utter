use std::collections::HashSet;

use helix_core::Position;
use helix_view::theme::Style;
use helix_view::graphics::Rect;

use crate::ui::document::{LinePos, TextRenderer};
use crate::ui::text_decorations::Decoration;

/// Renders plugin-provided line backgrounds and virtual lines. Inline text,
/// conceal ranges and highlight overlays are handled through
/// `TextAnnotations`/`OverlayHighlights` instead.
pub struct PluginDecorations {
    /// Inclusive document row ranges with a full-line background style.
    line_backgrounds: Vec<(usize, usize, Style)>,
    /// Virtual lines keyed by the document row after which they are drawn.
    virtual_lines: Vec<(usize, Vec<Vec<(String, Style)>>)>,
    drawn: HashSet<usize>,
    area_x: u16,
    area_width: u16,
}

impl PluginDecorations {
    pub fn new(
        line_backgrounds: Vec<(usize, usize, Style)>,
        virtual_lines: Vec<(usize, Vec<Vec<(String, Style)>>)>,
        area: Rect,
    ) -> Self {
        Self {
            line_backgrounds,
            virtual_lines,
            drawn: HashSet::new(),
            area_x: area.x,
            area_width: area.width,
        }
    }
}

impl Decoration for PluginDecorations {
    fn decorate_line(&mut self, renderer: &mut TextRenderer, pos: LinePos) {
        for (start, end, style) in &self.line_backgrounds {
            if *start <= pos.doc_line && pos.doc_line <= *end {
                renderer.set_style(
                    Rect::new(self.area_x, pos.visual_line, self.area_width, 1),
                    *style,
                );
            }
        }
    }

    fn render_virt_lines(
        &mut self,
        renderer: &mut TextRenderer,
        pos: LinePos,
        virt_off: Position,
    ) -> Position {
        let mut drawn = 0usize;
        let mut row_cursor = pos.visual_line + virt_off.row as u16;
        for (anchor_row, lines) in &self.virtual_lines {
            if *anchor_row != pos.doc_line || self.drawn.contains(anchor_row) {
                continue;
            }
            self.drawn.insert(*anchor_row);
            for line in lines {
                let mut col = 0u16;
                for (text, style) in line {
                    let remaining = renderer.viewport.width.saturating_sub(col) as usize;
                    if remaining == 0 {
                        break;
                    }
                    let (end_x, _) = renderer.set_string_truncated(
                        renderer.viewport.x + col,
                        row_cursor,
                        text,
                        remaining,
                        |_| *style,
                        false,
                        false,
                    );
                    col = end_x.saturating_sub(renderer.viewport.x);
                }
                row_cursor += 1;
                drawn += 1;
            }
        }
        Position::new(drawn, 0)
    }
}
