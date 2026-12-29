//! Generic render decorations produced by JavaScript plugins.
//!
//! A decoration layer is attached to a document and validated against the
//! document version. Decorations are purely visual: they never modify the
//! buffer text or the editing selections. Per-view filtering (anti-conceal)
//! hides decorations that would overlap the cursor line so the raw source is
//! visible while editing.

use std::collections::BTreeMap;
use std::ops::Range;

use helix_core::syntax::Highlight;
use helix_core::text_annotations::{
    Conceal, LineAnnotation, OwnedInlineEntry, TextAnnotations,
};
use helix_core::Position;
use unicode_segmentation::UnicodeSegmentation;

use crate::document::Document;
use crate::theme::{runtime_highlight, Theme};
use crate::graphics::Style;
use crate::ViewId;

/// A style reference attached to a decoration. Theme scopes are resolved at
/// render time (so they follow theme changes) while concrete style objects are
/// interned in a theme-independent runtime table.
#[derive(Debug, Clone)]
pub enum DecorationStyle {
    Scope(String),
    Style(Style),
}

impl DecorationStyle {
    pub fn resolve(&self, theme: Option<&Theme>) -> Option<Highlight> {
        match self {
            DecorationStyle::Scope(scope) => theme.and_then(|theme| theme.find_highlight(scope)),
            DecorationStyle::Style(style) => Some(runtime_highlight(*style)),
        }
    }

    pub fn resolve_style(&self, theme: &Theme) -> Style {
        match self {
            DecorationStyle::Scope(scope) => theme.try_get(scope).unwrap_or_default(),
            DecorationStyle::Style(style) => *style,
        }
    }
}

/// A contiguous piece of styled virtual text.
#[derive(Debug, Clone)]
pub struct StyledSpan {
    pub text: String,
    pub style: Option<DecorationStyle>,
}

/// A single visual decoration anchored to document positions. Positions are
/// stored as character indices so they survive unrelated view operations.
#[derive(Debug, Clone)]
pub enum DecorationKind {
    /// Hide a character range from rendering (does not include line breaks).
    Conceal { range: Range<usize> },
    /// Insert inline virtual text before the character at `at`.
    VirtualText {
        at: usize,
        spans: Vec<StyledSpan>,
    },
    /// Patch a highlight over a character range.
    Highlight {
        range: Range<usize>,
        style: DecorationStyle,
    },
    /// Fill the background of whole visual lines for the given document rows.
    LineBackground {
        start_row: usize,
        end_row: usize,
        style: DecorationStyle,
    },
    /// Insert virtual lines after the given document row (`anchor_row`).
    VirtualLines {
        anchor_row: usize,
        lines: Vec<Vec<StyledSpan>>,
    },
}

#[derive(Debug, Clone)]
pub struct DecorationMark {
    pub kind: DecorationKind,
    /// When false (the default) the decoration is hidden while the cursor or
    /// a selection is on one of its rows, revealing the raw markdown source.
    pub keep_on_cursor_line: bool,
    /// Inclusive document row range covered by this mark (used for
    /// anti-conceal filtering).
    pub start_row: usize,
    pub end_row: usize,
}

impl DecorationMark {
    pub fn new(kind: DecorationKind, start_row: usize, end_row: usize) -> Self {
        Self {
            kind,
            keep_on_cursor_line: false,
            start_row,
            end_row,
        }
    }

    pub fn keep_on_cursor_line(mut self) -> Self {
        self.keep_on_cursor_line = true;
        self
    }
}

#[derive(Debug, Clone, Default)]
pub struct DecorationLayer {
    pub version: i32,
    pub marks: Vec<DecorationMark>,
}

/// Line annotation reserving virtual lines after document rows. The actual
/// content is painted by the terminal renderer from the same decoration
/// marks, this type only makes the formatter leave enough vertical space.
pub struct DecorationLineAnnotation {
    /// Sorted `(char_idx_of_next_line, line_count)` pairs.
    anchors: Vec<(usize, usize)>,
}

impl DecorationLineAnnotation {
    pub fn new(mut anchors: Vec<(usize, usize)>) -> Self {
        anchors.retain(|(_, count)| *count > 0);
        anchors.sort_by_key(|(char_idx, _)| *char_idx);
        // Merge anchors pointing at the same position.
        let mut merged: Vec<(usize, usize)> = Vec::with_capacity(anchors.len());
        for (char_idx, count) in anchors {
            match merged.last_mut() {
                Some((last_idx, last_count)) if *last_idx == char_idx => {
                    *last_count += count;
                }
                _ => merged.push((char_idx, count)),
            }
        }
        Self { anchors: merged }
    }

    pub fn is_empty(&self) -> bool {
        self.anchors.is_empty()
    }
}

impl LineAnnotation for DecorationLineAnnotation {
    fn insert_virtual_lines(
        &mut self,
        line_end_char_idx: usize,
        _line_end_visual_pos: Position,
        _doc_line: usize,
    ) -> Position {
        let count = self
            .anchors
            .binary_search_by_key(&line_end_char_idx, |(char_idx, _)| *char_idx)
            .map(|idx| self.anchors[idx].1)
            .unwrap_or(0);
        Position::new(count, 0)
    }
}

impl Document {
    pub fn set_decoration_layer(&mut self, name: String, layer: DecorationLayer) {
        self.decorations.insert(name, layer);
    }

    pub fn clear_decoration_layer(&mut self, name: &str) {
        self.decorations.remove(name);
    }

    /// All decoration marks of up-to-date layers visible in the given view,
    /// with anti-conceal filtering applied.
    pub fn visible_decorations(&self, view_id: ViewId) -> Vec<&DecorationMark> {
        let text = self.text().slice(..);
        let revealed: Vec<usize> = self
            .selection(view_id)
            .iter()
            .map(|range| range.cursor_line(text))
            .collect();
        let version = self.version();
        let mut result = Vec::new();
        for layer in self.decorations.values() {
            if layer.version != version {
                continue;
            }
            for mark in &layer.marks {
                if !mark.keep_on_cursor_line
                    && revealed
                        .iter()
                        .any(|row| mark.start_row <= *row && *row <= mark.end_row)
                {
                    continue;
                }
                result.push(mark);
            }
        }
        result
    }
}

/// Split a character range into per-line ranges that never include line
/// ending characters, since concealing a newline would corrupt line layout.
pub fn conceal_ranges_for(
    doc: &Document,
    range: Range<usize>,
) -> Vec<Range<usize>> {
    let text = doc.text().slice(..);
    let len = text.len_chars();
    let start = range.start.min(len);
    let end = range.end.min(len);
    if start >= end {
        return Vec::new();
    }
    let start_row = text.char_to_line(start);
    let end_row = text.char_to_line(end.saturating_sub(1).max(start));
    let mut result = Vec::new();
    for row in start_row..=end_row {
        let line_start = text.line_to_char(row);
        let line_end_with_ending = if row + 1 < text.len_lines() {
            text.line_to_char(row + 1)
        } else {
            len
        };
        let mut content_end = line_end_with_ending;
        if content_end > line_start && text.char(content_end - 1) == '\n' {
            content_end -= 1;
            if content_end > line_start && text.char(content_end - 1) == '\r' {
                content_end -= 1;
            }
        }
        let span_start = start.max(line_start);
        let span_end = end.min(content_end);
        if span_start < span_end {
            result.push(span_start..span_end);
        }
    }
    result
}

pub(crate) struct DecorationLines {
    pub anchors: Vec<(usize, usize)>,
}

impl DecorationLines {
    pub fn collect(doc: &Document, marks: &[&DecorationMark]) -> Self {
        let text = doc.text().slice(..);
        let mut anchors = Vec::new();
        for mark in marks {
            if let DecorationKind::VirtualLines { anchor_row, lines } = &mark.kind {
                let char_idx = if *anchor_row + 1 < text.len_lines() {
                    text.line_to_char(anchor_row + 1)
                } else {
                    text.len_chars()
                };
                anchors.push((char_idx, lines.len()));
            }
        }
        Self { anchors }
    }
}

/// Helper used by the renderer to keep deterministic ordering of layers.
pub type DecorationMap = BTreeMap<String, DecorationLayer>;


/// Convert visible decoration marks of a view into core text annotations
/// (conceal ranges, styled inline text and virtual line reservations).
pub fn add_view_annotations<'a>(
    doc: &'a Document,
    view_id: ViewId,
    theme: Option<&Theme>,
    annotations: &mut TextAnnotations<'a>,
) {
    let marks = doc.visible_decorations(view_id);
    let mut inline_entries: Vec<OwnedInlineEntry> = Vec::new();
    let mut conceals: Vec<Conceal> = Vec::new();

    for mark in &marks {
        match &mark.kind {
            DecorationKind::VirtualText { at, spans } => {
                let mut graphemes = Vec::new();
                for span in spans {
                    let highlight = span.style.as_ref().and_then(|style| style.resolve(theme));
                    for grapheme in UnicodeSegmentation::graphemes(span.text.as_str(), true) {
                        graphemes.push((grapheme.to_string(), highlight));
                    }
                }
                if !graphemes.is_empty() {
                    inline_entries.push(OwnedInlineEntry::new(*at, graphemes));
                }
            }
            DecorationKind::Conceal { range } => {
                for range in conceal_ranges_for(doc, range.clone()) {
                    conceals.push(Conceal::new(range.start, range.end));
                }
            }
            _ => {}
        }
    }

    inline_entries.sort_by_key(|entry| entry.char_idx);
    annotations
        .add_owned_inline_annotations(inline_entries)
        .add_conceals(conceals);

    let virtual_lines = DecorationLines::collect(doc, &marks);
    if !virtual_lines.anchors.is_empty() {
        annotations.add_line_annotation(Box::new(DecorationLineAnnotation::new(
            virtual_lines.anchors,
        )));
    }
}
