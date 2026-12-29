use helix_core::syntax::TREE_SITTER_MATCH_LIMIT;
use helix_core::tree_sitter::{InactiveQueryCursor, Node, Query};
use helix_core::{Rope, RopeSlice};
use helix_view::decorations::{
    DecorationKind, DecorationLayer, DecorationMark, DecorationStyle, StyledSpan,
};
use helix_view::Editor;
use serde_json::{json, Map, Value as JsonValue};

use super::config::json_to_toml;
use super::ConfigState;

pub(crate) struct TsQuery {
    pub(crate) language: String,
    pub(crate) query: Query,
}

/// JS decoration marks are plain objects. Positions use zero-based document
/// rows and character (Unicode scalar) columns.
pub(crate) fn set_decorations(
    editor: &mut Editor,
    name: &str,
    marks_json: &str,
) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("decoration layer name must not be empty".to_string());
    }
    let value: JsonValue = serde_json::from_str(marks_json)
        .map_err(|err| format!("invalid decoration marks: {err}"))?;
    let array = value
        .as_array()
        .ok_or_else(|| "decorations must be an array".to_string())?;

    let (doc_id, version, text) = {
        let (_, doc) = helix_view::current_ref!(editor);
        (doc.id(), doc.version(), doc.text().clone())
    };

    let mut marks = Vec::new();
    for value in array {
        convert_mark(&text, value, &mut marks)?;
    }

    if let Some(doc) = editor.documents.get_mut(&doc_id) {
        doc.set_decoration_layer(
            name.to_string(),
            DecorationLayer { version, marks },
        );
    }
    helix_event::request_redraw();
    Ok(())
}

fn convert_mark(
    text: &Rope,
    value: &JsonValue,
    out: &mut Vec<DecorationMark>,
) -> Result<(), String> {
    let obj = value
        .as_object()
        .ok_or_else(|| "each decoration must be an object".to_string())?;
    let kind = get_str(obj, "type")?;
    let keep = obj
        .get("keepOnCursorLine")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false);

    let mark = |kind: DecorationKind, start_row: usize, end_row: usize, keep: bool| {
        let mut mark = DecorationMark::new(kind, start_row, end_row);
        if keep {
            mark = mark.keep_on_cursor_line();
        }
        mark
    };

    match kind {
        "hide" => {
            let range = get_value(obj, "range")?;
            let (start, end, start_row, end_row) = parse_range(text, range)?;
            if start < end {
                out.push(mark(
                    DecorationKind::Conceal { range: start..end },
                    start_row,
                    end_row,
                    keep,
                ));
            }
        }
        "replace" => {
            let range = get_value(obj, "range")?;
            let (start, end, start_row, end_row) = parse_range(text, range)?;
            if start < end {
                out.push(mark(
                    DecorationKind::Conceal { range: start..end },
                    start_row,
                    end_row,
                    keep,
                ));
            }
            if let Some(content) = obj.get("content").filter(|value| !value.is_null()) {
                let spans = parse_content(content)?;
                if !spans.is_empty() {
                    out.push(mark(
                        DecorationKind::VirtualText { at: start, spans },
                        start_row,
                        end_row,
                        keep,
                    ));
                }
            }
        }
        "text" => {
            let at = get_value(obj, "at")?;
            let (char_idx, row, _) = parse_position(text, at)?;
            let content = get_value(obj, "content")?;
            let spans = parse_content(content)?;
            if !spans.is_empty() {
                out.push(mark(
                    DecorationKind::VirtualText {
                        at: char_idx,
                        spans,
                    },
                    row,
                    row,
                    keep,
                ));
            }
        }
        "highlight" => {
            let range = get_value(obj, "range")?;
            let (start, end, start_row, end_row) = parse_range(text, range)?;
            let style = get_value(obj, "style")?;
            if start < end {
                if let Some(style) = parse_style(style)? {
                    out.push(mark(
                        DecorationKind::Highlight {
                            range: start..end,
                            style,
                        },
                        start_row,
                        end_row,
                        keep,
                    ));
                }
            }
        }
        "lineBackground" => {
            let start_row = get_uint(obj, "startRow")?;
            let end_row = get_uint(obj, "endRow")?;
            if end_row < start_row {
                return Err("lineBackground endRow must be >= startRow".to_string());
            }
            let style = get_value(obj, "style")?;
            if let Some(style) = parse_style(style)? {
                out.push(mark(
                    DecorationKind::LineBackground {
                        start_row,
                        end_row,
                        style,
                    },
                    start_row,
                    end_row,
                    keep,
                ));
            }
        }
        "virtualLines" => {
            let row = get_uint(obj, "row")?;
            let placement = obj
                .get("placement")
                .and_then(JsonValue::as_str)
                .unwrap_or("below");
            let anchor_row = match placement {
                "below" => row,
                "above" => {
                    if row == 0 {
                        // There is no row before the first line to anchor to.
                        return Ok(());
                    }
                    row - 1
                }
                other => {
                    return Err(format!(
                        "virtualLines placement must be 'above' or 'below', got '{other}'"
                    ));
                }
            };
            let lines_value = get_value(obj, "lines")?;
            let lines_array = lines_value
                .as_array()
                .ok_or_else(|| "virtualLines lines must be an array".to_string())?;
            let mut lines = Vec::new();
            for line in lines_array {
                let spans = parse_content(line)?;
                lines.push(spans);
            }
            if !lines.is_empty() {
                out.push(mark(
                    DecorationKind::VirtualLines { anchor_row, lines },
                    row,
                    row,
                    keep,
                ));
            }
        }
        other => return Err(format!("unknown decoration type '{other}'")),
    }
    Ok(())
}

fn get_value<'a>(obj: &'a Map<String, JsonValue>, key: &str) -> Result<&'a JsonValue, String> {
    obj.get(key)
        .ok_or_else(|| format!("missing '{key}' in decoration"))
}

fn get_str<'a>(obj: &'a Map<String, JsonValue>, key: &str) -> Result<&'a str, String> {
    obj.get(key)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| format!("decoration field '{key}' must be a string"))
}

fn get_uint(obj: &Map<String, JsonValue>, key: &str) -> Result<usize, String> {
    obj.get(key)
        .and_then(JsonValue::as_u64)
        .map(|value| value as usize)
        .ok_or_else(|| format!("decoration field '{key}' must be a non-negative integer"))
}

/// Convert `{ row, col }` to `(char_idx, row, clamped_col)`.
fn parse_position(text: &Rope, value: &JsonValue) -> Result<(usize, usize, usize), String> {
    let obj = value
        .as_object()
        .ok_or_else(|| "position must be an object { row, col }".to_string())?;
    let row = get_uint(obj, "row")?;
    let col = obj
        .get("col")
        .and_then(JsonValue::as_u64)
        .unwrap_or(0) as usize;
    let line_count = text.len_lines().max(1);
    let row = row.min(line_count - 1);
    let line_start = text.line_to_char(row);
    let line_end = if row + 1 < line_count {
        text.line_to_char(row + 1)
    } else {
        text.len_chars()
    };
    let max_col = line_end.saturating_sub(line_start);
    let col = col.min(max_col);
    Ok((line_start + col, row, col))
}

/// Convert `{ start, end }` to `(start_char, end_char, start_row, end_row)`.
fn parse_range(
    text: &Rope,
    value: &JsonValue,
) -> Result<(usize, usize, usize, usize), String> {
    let obj = value
        .as_object()
        .ok_or_else(|| "range must be an object { start, end }".to_string())?;
    let start = get_value(obj, "start")?;
    let end = get_value(obj, "end")?;
    let (start_char, start_row, _) = parse_position(text, start)?;
    let (end_char, end_row, _) = parse_position(text, end)?;
    if end_char < start_char {
        return Err("range end must not be before range start".to_string());
    }
    Ok((start_char, end_char, start_row, end_row))
}

fn parse_content(value: &JsonValue) -> Result<Vec<StyledSpan>, String> {
    match value {
        JsonValue::String(text) => Ok(vec![StyledSpan {
            text: text.clone(),
            style: None,
        }]),
        JsonValue::Array(items) => {
            let mut spans = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    JsonValue::String(text) => spans.push(StyledSpan {
                        text: text.clone(),
                        style: None,
                    }),
                    JsonValue::Object(obj) => {
                        let text = obj
                            .get("text")
                            .and_then(JsonValue::as_str)
                            .ok_or_else(|| "styled span is missing a string 'text'".to_string())?;
                        let style = match obj.get("style") {
                            Some(style) if !style.is_null() => parse_style(style)?,
                            _ => None,
                        };
                        spans.push(StyledSpan {
                            text: text.to_string(),
                            style,
                        });
                    }
                    _ => {
                        return Err(
                            "content array entries must be strings or { text, style } objects"
                                .to_string(),
                        );
                    }
                }
            }
            Ok(spans)
        }
        _ => Err("content must be a string or an array of styled spans".to_string()),
    }
}

/// Parse a JS style value: a theme scope string or a theme TOML style object.
pub(crate) fn parse_style(value: &JsonValue) -> Result<Option<DecorationStyle>, String> {
    match value {
        JsonValue::Null => Ok(None),
        JsonValue::String(scope) => Ok(Some(DecorationStyle::Scope(scope.clone()))),
        JsonValue::Object(_) => {
            let toml_value = json_to_toml(value)?;
            let style = helix_view::theme::parse_style_value(toml_value)?;
            Ok(Some(DecorationStyle::Style(style)))
        }
        _ => Err("style must be a highlight scope string or a style object".to_string()),
    }
}

pub(crate) fn text_width(text: &str) -> usize {
    unicode_segmentation::UnicodeSegmentation::graphemes(text, true)
        .map(helix_core::graphemes::grapheme_width)
        .sum()
}

pub(crate) fn create_query(
    state: &mut ConfigState,
    editor: &Editor,
    language: &str,
    source: &str,
) -> Result<usize, String> {
    use helix_core::syntax::LanguageLoader;

    let loader = editor.syn_loader.load();
    let loader_ref: &helix_core::syntax::Loader = &loader;
    let lang = loader_ref
        .language_for_name(language.to_string())
        .ok_or_else(|| format!("unknown language '{language}'"))?;
    let config = loader_ref
        .get_config(lang)
        .ok_or_else(|| format!("no compiled syntax configuration for language '{language}'"))?;
    let query = Query::new(config.grammar, source, |_, _| Ok(()))
        .map_err(|err| format!("failed to compile tree-sitter query: {err}"))?;
    state.queries.push(TsQuery {
        language: language.to_string(),
        query,
    });
    Ok(state.queries.len() - 1)
}

pub(crate) fn query_captures(
    state: &ConfigState,
    editor: &Editor,
    id: usize,
) -> Result<String, String> {
    let entry = state
        .queries
        .get(id)
        .ok_or_else(|| format!("unknown query handle {id}"))?;
    let (_, doc) = helix_view::current_ref!(editor);
    let Some(syntax) = doc.syntax() else {
        return Ok("[]".to_string());
    };
    let text = doc.text().slice(..);
    let loader = editor.syn_loader.load();
    let loader_ref: &helix_core::syntax::Loader = &loader;
    let byte_len = text.len_bytes() as u32;

    let mut results: Vec<(usize, JsonValue)> = Vec::new();
    for (_, layer) in syntax.layers() {
        let Some(tree) = layer.tree() else {
            continue;
        };
        let name = loader_ref.language(layer.language).config().language_id.clone();
        if name != entry.language {
            continue;
        }
        let root = tree.root_node();
        let mut cursor = InactiveQueryCursor::new(0..byte_len, TREE_SITTER_MATCH_LIMIT)
            .execute_query(&entry.query, &root, text);
        while let Some(mat) = cursor.next_match() {
            for matched in mat.matched_nodes() {
                let capture = entry.query.capture_name(matched.capture).to_string();
                let start_char = text.byte_to_char(matched.node.start_byte() as usize);
                let node = node_to_json(matched.node.clone(), text);
                results.push((start_char, json!({ "capture": capture, "node": node })));
            }
        }
    }
    results.sort_by_key(|(start, _)| *start);
    let values: Vec<JsonValue> = results.into_iter().map(|(_, value)| value).collect();
    serde_json::to_string(&values).map_err(|err| format!("failed to serialize captures: {err}"))
}

fn node_to_json(node: Node<'_>, text: RopeSlice<'_>) -> JsonValue {
    let start_byte = node.start_byte() as usize;
    let end_byte = node.end_byte() as usize;
    let byte_len = text.len_bytes();
    let start_byte = start_byte.min(byte_len);
    let end_byte = end_byte.min(byte_len);
    let start_char = text.byte_to_char(start_byte);
    let end_char = text.byte_to_char(end_byte);
    let start_row = text.char_to_line(start_char);
    let end_row = text.char_to_line(end_char);
    let start_col = start_char - text.line_to_char(start_row);
    let end_col = end_char - text.line_to_char(end_row);
    let node_text = text.byte_slice(start_byte..end_byte).to_string();
    let children: Vec<JsonValue> = node
        .children()
        .map(|child| node_to_json(child, text))
        .collect();
    json!({
        "type": node.kind(),
        "start": { "row": start_row, "col": start_col },
        "end": { "row": end_row, "col": end_col },
        "text": node_text,
        "children": children,
    })
}
