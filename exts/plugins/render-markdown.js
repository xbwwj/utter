// Render Markdown in the editor: tables, todo checkboxes, code block
// backgrounds, links, block quotes, and list/heading highlighting.
//
// This is a self-registering JS plugin. Import it from init.js:
//   import "gh:xbwwj/utter@main/exts/plugins/render-markdown.js";
//
// Rendering is viewport-friendly: the decoration set is recomputed only when
// the document revision or window width changes. Hiding decorations on the
// cursor line (anti-conceal) is handled by the editor core.

const config = {
    // Modes in which markdown is rendered, mirroring render-markdown.nvim's
    // `render_modes` (Helix's normal/select/insert). In other modes only
    // highlight marks are emitted, so the raw source is shown without
    // dropping tree-sitter highlighting.
    renderModes: ["normal"],
    heading: {
        enabled: true,
        highlight: (level) => `markup.heading.${level}`,
    },
    list: {
        enabled: true,
        style: "markup.list",
    },
    link: {
        enabled: true,
        hyperlink: "󰌹 ",
        email: "󰀓 ",
        image: "󰋩 ",
        style: "markup.link.url",
        textStyle: "markup.link.text",
        hideAutolinkDelimiters: true,
    },
    checkbox: {
        enabled: true,
        unchecked: { icon: "󰄱 ", style: "markup.list.unchecked" },
        checked: { icon: "󰱒 ", style: "markup.list.checked" },
        // Optional highlight for the whole list item of a checked task.
        checkedScopeStyle: null,
    },
    quote: {
        enabled: true,
        icon: "▋",
        highlight: "markup.quote",
    },
    code: {
        enabled: true,
        // Set to a style to paint a background behind code block rows.
        background: null,
        borderStyle: { fg: "gray" },
        labelStyle: { fg: "gray" },
        showLanguage: true,
    },
    table: {
        enabled: true,
        padding: 1,
        minWidth: 0,
        cell: "padded",
        alignmentIndicator: "━",
        borderStyle: { fg: "gray" },
        headStyle: "markup.heading",
        rowStyle: null,
        border: ["┌", "┬", "┐", "├", "┼", "┤", "└", "┴", "┘", "│", "─"],
    },
};

export function configure(options) {
    merge(config, options);
}

function merge(target, source) {
    if (!source || typeof source !== "object") return;
    for (const [key, value] of Object.entries(source)) {
        if (
            value !== null &&
            typeof value === "object" &&
            !Array.isArray(value) &&
            target[key] !== null &&
            typeof target[key] === "object" &&
            !Array.isArray(target[key])
        ) {
            merge(target[key], value);
        } else {
            target[key] = value;
        }
    }
}

const BLOCK_QUERY = `
(atx_heading) @heading
(setext_heading) @setextHeading
(list_item) @listItem
(fenced_code_block) @codeBlock
(pipe_table) @table
(block_quote_marker) @quoteMarker
(block_continuation) @quoteContinuation
`;

const INLINE_QUERY = `
(inline_link) @link
(image) @image
(uri_autolink) @uri
(email_autolink) @email
`;

let blockQuery = null;
let inlineQuery = null;
const state = {
    bufferId: null,
    revision: null,
    width: null,
    rendered: null,
};

function modeRenders(mode) {
    const modes = config.renderModes;
    if (typeof modes === "boolean") return modes;
    return Array.isArray(modes) && modes.includes(mode);
}

function onRender(ctx) {
    if (ctx.language !== "markdown") {
        if (state.bufferId === ctx.bufferId) {
            utter.decorations.clear("render-markdown");
            state.bufferId = null;
            state.revision = null;
            state.width = null;
            state.rendered = null;
        }
        return;
    }
    const render = modeRenders(ctx.mode);
    if (
        state.bufferId === ctx.bufferId &&
        state.revision === ctx.revision &&
        state.width === ctx.width &&
        state.rendered === render
    ) {
        return;
    }
    state.bufferId = ctx.bufferId;
    state.revision = ctx.revision;
    state.width = ctx.width;
    state.rendered = render;

    if (!blockQuery) {
        blockQuery = utter.treesitter.query("markdown", BLOCK_QUERY);
        inlineQuery = utter.treesitter.query("markdown_inline", INLINE_QUERY);
    }

    const marks = buildMarks(ctx);
    utter.decorations.set(
        "render-markdown",
        render ? marks : marks.filter((mark) => mark.type === "highlight"),
    );
}

utter.events.on("render", onRender);

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

const widthCache = new Map();

function displayWidth(text) {
    if (!text) return 0;
    let cached = widthCache.get(text);
    if (cached !== undefined) return cached;
    cached = utter.text.width(text);
    if (widthCache.size > 20000) widthCache.clear();
    widthCache.set(text, cached);
    return cached;
}

let docLines = null;
let docLineChars = null;

function resetDocumentText() {
    docLines = utter.editor.getText().split("\n");
    docLineChars = new Map();
}

function lineLength(row) {
    let chars = docLineChars.get(row);
    if (!chars) {
        chars = Array.from((docLines[row] ?? "").replace(/\r$/, ""));
        docLineChars.set(row, chars);
    }
    return chars.length;
}

function charAt(row, col) {
    const chars = docLineChars.get(row) ?? Array.from((docLines[row] ?? "").replace(/\r$/, ""));
    docLineChars.set(row, chars);
    return chars[col];
}

function widthOfRowRange(row, startCol, endCol) {
    if (endCol <= startCol) return 0;
    const chars = docLineChars.get(row) ?? Array.from((docLines[row] ?? "").replace(/\r$/, ""));
    docLineChars.set(row, chars);
    return displayWidth(chars.slice(startCol, endCol).join(""));
}

function styled(text, style) {
    if (style === null || style === undefined) return { text };
    return { text, style };
}

function cycle(value, level) {
    if (Array.isArray(value)) {
        return value[(level - 1) % value.length];
    }
    return value;
}

function range(node) {
    return { start: node.start, end: node.end };
}

function buildMarks(ctx) {
    resetDocumentText();
    widthCache.clear();
    const marks = [];
    const ledger = new Map();

    const addHide = (r, startCol, endCol, opts = {}) => {
        if (endCol <= startCol) return;
        recordHide(ledger, r, startCol, endCol);
        marks.push({
            type: "hide",
            range: {
                start: { row: r, col: startCol },
                end: { row: r, col: endCol },
            },
            ...(opts.keepOnCursorLine ? { keepOnCursorLine: true } : {}),
        });
    };
    const addReplace = (rng, content, opts = {}) => {
        if (content === null || content === undefined) return;
        const spans = Array.isArray(content) ? content : [content];
        marks.push({
            type: "replace",
            range: rng,
            content: spans,
            ...(opts.keepOnCursorLine ? { keepOnCursorLine: true } : {}),
        });
    };
    const addText = (at, content, opts = {}) => {
        const spans = Array.isArray(content) ? content : [content];
        recordInsert(ledger, at.row, at.col, spansWidth(spans));
        marks.push({
            type: "text",
            at,
            content: spans,
            ...(opts.keepOnCursorLine ? { keepOnCursorLine: true } : {}),
        });
    };
    const addHighlight = (rng, style, opts = {}) => {
        if (style === null || style === undefined) return;
        marks.push({
            type: "highlight",
            range: rng,
            style,
            ...(opts.keepOnCursorLine ? { keepOnCursorLine: true } : {}),
        });
    };

    // -- inline pass: links / images / autolinks --------------------------
    const inlineCaptures = inlineQuery.captures();
    for (const { capture, node } of inlineCaptures) {
        const linkCfg = config.link;
        if (!linkCfg.enabled) break;
        if (capture === "link" || capture === "image") {
            const isImage = capture === "image";
            const textNode = findChild(node, isImage ? "image_description" : "link_text");
            const destNode = findChild(node, "link_destination");
            addText(node.start, styled(isImage ? linkCfg.image : linkCfg.hyperlink, linkCfg.style));
            if (textNode) {
                addHighlight(range(textNode), linkCfg.textStyle, { keepOnCursorLine: true });
            }
            if (destNode) {
                addHighlight(range(destNode), linkCfg.style, { keepOnCursorLine: true });
            }
        } else if (capture === "uri" || capture === "email") {
            const icon = capture === "email" ? linkCfg.email : linkCfg.hyperlink;
            addText(node.start, styled(icon, linkCfg.style));
            addHighlight(range(node), linkCfg.style, { keepOnCursorLine: true });
            if (linkCfg.hideAutolinkDelimiters && node.start.row === node.end.row) {
                const len = node.end.col - node.start.col;
                if (len >= 2) {
                    addHide(node.start.row, node.start.col, node.start.col + 1);
                    addHide(node.start.row, node.end.col - 1, node.end.col);
                }
            }
        }
    }

    // -- block pass --------------------------------------------------------
    const blockCaptures = blockQuery.captures();
    for (const { capture, node } of blockCaptures) {
        if (capture === "heading" || capture === "setextHeading") {
            renderHeading(capture, node, addHighlight);
        } else if (capture === "listItem") {
            renderListItem(node, ctx, addHide, addReplace, addHighlight);
        } else if (capture === "codeBlock") {
            renderCodeBlock(node, ctx, addReplace, lineBackground(marks));
        } else if (capture === "quoteMarker" || capture === "quoteContinuation") {
            renderQuoteMarker(node, addReplace);
        } else if (capture === "table") {
            renderTable(node, ctx, ledger, {
                addHide,
                addReplace,
                addText,
                addHighlight,
                addVirtualLines: (row, placement, lines) => {
                    marks.push({
                        type: "virtualLines",
                        row,
                        placement,
                        lines,
                        keepOnCursorLine: true,
                    });
                },
            });
        }
    }

    return marks;
}

function lineBackground(marks) {
    return (startRow, endRow, style) => {
        if (style === null || style === undefined || endRow < startRow) return;
        marks.push({
            type: "lineBackground",
            startRow,
            endRow,
            style,
            keepOnCursorLine: true,
        });
    };
}

function spansWidth(spans) {
    let total = 0;
    for (const span of spans) {
        total += displayWidth(typeof span === "string" ? span : span.text);
    }
    return total;
}

function recordHide(ledger, row, startCol, endCol) {
    let entry = ledger.get(row);
    if (!entry) {
        entry = { hides: [], inserts: [] };
        ledger.set(row, entry);
    }
    entry.hides.push({ startCol, endCol, width: widthOfRowRange(row, startCol, endCol) });
}

function recordInsert(ledger, row, col, width) {
    if (width <= 0) return;
    let entry = ledger.get(row);
    if (!entry) {
        entry = { hides: [], inserts: [] };
        ledger.set(row, entry);
    }
    entry.inserts.push({ col, width });
}

function rowAdjustment(ledger, row, startCol, endCol) {
    const entry = ledger.get(row);
    if (!entry) return 0;
    let delta = 0;
    for (const hide of entry.hides) {
        const start = Math.max(startCol, hide.startCol);
        const end = Math.min(endCol, hide.endCol);
        if (start < end) {
            delta -= hide.width * ((end - start) / (hide.endCol - hide.startCol));
        }
    }
    for (const insert of entry.inserts) {
        if (insert.col >= startCol && insert.col < endCol) {
            delta += insert.width;
        }
    }
    return delta;
}

function findChild(node, type) {
    return node.children.find((child) => child.type === type) ?? null;
}

function childrenOf(node, predicate) {
    return node.children.filter(predicate);
}

// ---------------------------------------------------------------------------
// Headings and lists
// ---------------------------------------------------------------------------

function renderHeading(capture, node, addHighlight) {
    if (!config.heading.enabled) return;
    let level = null;
    if (capture === "heading") {
        for (const child of node.children) {
            const match = /^atx_h([1-6])_marker$/.exec(child.type);
            if (match) {
                level = Number(match[1]);
                break;
            }
        }
        if (!level) {
            const hashes = /^#+/.exec(node.text);
            level = hashes ? Math.min(hashes[0].length, 6) : 1;
        }
    } else {
        const text = node.text.trimEnd();
        level = text.endsWith("=") ? 1 : 2;
    }
    addHighlight(range(node), config.heading.highlight(level), { keepOnCursorLine: true });
}

function renderListItem(node, ctx, addHide, addReplace, addHighlight) {
    const marker = node.children.find((child) => child.type.startsWith("list_marker_"));
    const task = node.children.find(
        (child) =>
            child.type === "task_list_marker_checked" ||
            child.type === "task_list_marker_unchecked",
    );

    if (task && config.checkbox.enabled) {
        const checked = task.type === "task_list_marker_checked";
        const cfg = checked ? config.checkbox.checked : config.checkbox.unchecked;
        if (marker && marker.start.row === task.start.row && marker.start.col < task.start.col) {
            addHide(marker.start.row, marker.start.col, task.start.col);
        }
        let endCol = task.end.col;
        if (task.start.row === task.end.row && charAt(task.start.row, endCol) === " ") {
            endCol += 1;
        }
        addReplace(
            {
                start: task.start,
                end: { row: task.end.row, col: endCol },
            },
            [styled(cfg.icon, cfg.style)],
        );
        // Keep the raw `[x]`/`[ ]` colored while the cursor reveals the source.
        addHighlight({ start: task.start, end: task.end }, cfg.style, {
            keepOnCursorLine: true,
        });
        if (checked && config.checkbox.checkedScopeStyle) {
            addHighlight(range(node), config.checkbox.checkedScopeStyle);
        }
        return;
    }

    if (marker && config.list.enabled) {
        addHighlight(range(marker), config.list.style, { keepOnCursorLine: true });
    }
}

// ---------------------------------------------------------------------------
// Block quotes
// ---------------------------------------------------------------------------

function renderQuoteMarker(node, addReplace) {
    const cfg = config.quote;
    if (!cfg.enabled) return;
    for (let row = node.start.row; row <= node.end.row; row++) {
        const startCol = row === node.start.row ? node.start.col : 0;
        const endCol = row === node.end.row ? node.end.col : lineLength(row);
        for (let col = startCol; col < endCol; col++) {
            if (charAt(row, col) !== ">") continue;
            let level = 0;
            for (let i = 0; i <= col; i++) {
                if (charAt(row, i) === ">") level += 1;
            }
            const icon = cycle(cfg.icon, level);
            if (typeof icon !== "string") continue;
            const style = cycle(cfg.highlight, level);
            addReplace(
                {
                    start: { row, col },
                    end: { row, col: col + 1 },
                },
                [styled(icon, style)],
                // The quote icon is width-preserving, so keep it rendered even
                // when the cursor is on the quote line.
                { keepOnCursorLine: true },
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Code blocks
// ---------------------------------------------------------------------------

function renderCodeBlock(node, ctx, addReplace, lineBackground) {
    const cfg = config.code;
    if (!cfg.enabled) return;
    if (node.end.row - node.start.row <= 1) return;

    const delimiters = childrenOf(node, (child) => child.type === "fenced_code_block_delimiter");
    if (delimiters.length < 2) return;
    const opening = delimiters[0];
    const closing = delimiters[delimiters.length - 1];
    const info = findChild(node, "info_string");
    const languageNode = info ? findChild(info, "language") : null;
    const language = languageNode ? languageNode.text.trim() : info ? info.text.trim() : "";

    const openingRow = opening.start.row;
    const closingRow = closing.start.row;
    const openingCol = opening.start.col;
    // Leave one column free so softwrap does not push the trailing newline
    // onto an extra visual line.
    const available = Math.max(1, ctx.width - openingCol - 1);

    let openingSpans;
    if (cfg.showLanguage && language) {
        const label = ` ${language} `;
        const dashes = Math.max(0, available - 1 - displayWidth(label));
        openingSpans = [
            styled("─", cfg.borderStyle),
            styled(label, cfg.labelStyle ?? cfg.borderStyle),
            styled("─".repeat(dashes), cfg.borderStyle),
        ];
    } else {
        openingSpans = [styled("─".repeat(available), cfg.borderStyle)];
    }

    addReplace(
        {
            start: { row: openingRow, col: openingCol },
            end: { row: openingRow, col: lineLength(openingRow) },
        },
        openingSpans,
    );
    addReplace(
        {
            start: { row: closingRow, col: closing.start.col },
            end: { row: closingRow, col: lineLength(closingRow) },
        },
        [
            styled(
                "─".repeat(Math.max(1, ctx.width - closing.start.col - 1)),
                cfg.borderStyle,
            ),
        ],
    );

    const startRow = openingRow + 1;
    const endRow = closingRow - 1;
    if (endRow >= startRow) {
        lineBackground(startRow, endRow, cfg.background);
    }
}

// ---------------------------------------------------------------------------
// Pipe tables
// ---------------------------------------------------------------------------

function renderTable(node, ctx, ledger, api) {
    const cfg = config.table;
    if (!cfg.enabled) return;

    let delimiter = null;
    const rowNodes = [];
    for (const child of node.children) {
        if (child.type === "pipe_table_delimiter_row") {
            delimiter = child;
        } else if (child.type === "pipe_table_header" || child.type === "pipe_table_row") {
            rowNodes.push(child);
        }
    }
    if (!delimiter || rowNodes.length === 0) return;

    const delimiterParts = rowParts(delimiter, "pipe_table_delimiter_cell");
    if (!delimiterParts) return;

    const cols = delimiterParts.cells.map((cell, index) => {
        const startCol = delimiterParts.pipes[index].end.col;
        const endCol = delimiterParts.pipes[index + 1].start.col;
        let width = Math.max(0, endCol - startCol);
        if (cfg.cell === "padded") {
            width = Math.max(width, cfg.minWidth);
        } else if (cfg.cell === "trimmed") {
            width = cfg.minWidth;
        }
        return { width, alignment: alignmentOf(cell) };
    });
    if (cols.length === 0) return;

    rowNodes.sort((a, b) => a.start.row - b.start.row);
    const rows = [];
    for (const rowNode of rowNodes) {
        const row = parseRow(rowNode, cols.length, ledger);
        if (row) rows.push(row);
    }
    if (rows.length === 0) return;

    for (const row of rows) {
        for (let i = 0; i < row.cells.length; i++) {
            const cell = row.cells[i];
            const space = cell.space.left + cell.space.right;
            const available = space - 2 * cfg.padding;
            let width = cell.width;
            if (available < 0) width -= available;
            if (cfg.cell === "trimmed") width -= Math.max(available, 0);
            cols[i].width = Math.max(cols[i].width, width);
        }
    }

    const baseCol = delimiter.start.col;
    const prefix = " ".repeat(baseCol);
    const border = cfg.border;
    const headStyle = cfg.headStyle;
    const rowStyle = cfg.rowStyle;
    const borderStyle = cfg.borderStyle;

    const borderLine = (positions) => {
        const parts = cols.map((col, i) => {
            const base = border[10];
            if (
                positions.delimiter &&
                col.alignment !== "default" &&
                col.width >= 3 &&
                displayWidth(cfg.alignmentIndicator) === 1
            ) {
                if (col.alignment === "left") return cfg.alignmentIndicator + base.repeat(col.width - 1);
                if (col.alignment === "right") return base.repeat(col.width - 1) + cfg.alignmentIndicator;
                return (
                    cfg.alignmentIndicator +
                    base.repeat(Math.max(0, col.width - 2)) +
                    cfg.alignmentIndicator
                );
            }
            return base.repeat(col.width);
        });
        const text =
            border[positions.index] +
            parts.join(border[positions.index + 1]) +
            border[positions.index + 2];
        return text;
    };

    const rowBorderStyle = (isHead) => headStyle ?? borderStyle ?? rowStyle;

    // Top border above the header row.
    const headerRow = rows[0];
    const top = {
        index: 0,
        delimiter: false,
    };
    if (headerRow.node.start.row > 0) {
        api.addVirtualLines(headerRow.node.start.row, "above", [
            [styled(prefix, null), styled(borderLine(top), borderStyle)],
        ]);
    }

    // Delimiter row becomes the middle border.
    const delimiterEnd = lineLength(delimiter.start.row);
    api.addReplace(
        {
            start: { row: delimiter.start.row, col: baseCol },
            end: { row: delimiter.start.row, col: delimiterEnd },
        },
        [styled(borderLine({ index: 3, delimiter: true }), borderStyle)],
    );

    // Bottom border below the last body row.
    if (rows.length > 1) {
        const last = rows[rows.length - 1];
        api.addVirtualLines(last.node.start.row, "below", [
            [styled(prefix, null), styled(borderLine({ index: 6, delimiter: false }), borderStyle)],
        ]);
    }

    // Render each row: replace pipes, align cells.
    for (const row of rows) {
        const isHead = row.node.type === "pipe_table_header";
        const rowHighlight = isHead ? headStyle : rowStyle;
        if (rowHighlight) {
            api.addHighlight(range(row.node), rowHighlight, { keepOnCursorLine: true });
        }
        // Apply cell shifts before replacing pipes so padding inserted at a
        // cell boundary is emitted before the pipe sitting at that position.
        for (let i = 0; i < row.cells.length; i++) {
            const cell = row.cells[i];
            const col = cols[i];
            const [left, right] = shifts(col, cell, cfg.padding);
            shiftCell(row.node.start.row, cell.node.start.col, left, rowHighlight, api);
            shiftCell(row.node.start.row, cell.node.end.col, right, rowHighlight, api);
        }
        for (const pipe of row.pipes) {
            api.addReplace(
                { start: pipe.start, end: pipe.end },
                [styled(border[9], borderStyle)],
            );
        }
    }
}

function rowParts(node, cellType) {
    const pipes = [];
    const cells = [];
    for (const child of node.children) {
        if (child.type === "|") {
            pipes.push(child);
        } else if (child.type === cellType) {
            cells.push(child);
        }
    }
    if (pipes.length === 0 || cells.length === 0 || pipes.length !== cells.length + 1) {
        return null;
    }
    pipes.sort((a, b) => a.start.col - b.start.col);
    cells.sort((a, b) => a.start.col - b.start.col);
    return { pipes, cells };
}

function alignmentOf(cell) {
    const left = findChild(cell, "pipe_table_align_left");
    const right = findChild(cell, "pipe_table_align_right");
    if (left && right) return "center";
    if (left) return "left";
    if (right) return "right";
    return "default";
}

function trailingSpaces(text) {
    const match = /[ \t]*$/.exec(text);
    return match ? displayWidth(match[0]) : 0;
}

function parseRow(node, numCols, ledger) {
    const parts = rowParts(node, "pipe_table_cell");
    if (!parts || parts.cells.length !== numCols) return null;
    const cells = parts.cells.map((cell, index) => {
        const regionStart = parts.pipes[index].end.col;
        const regionEnd = parts.pipes[index + 1].start.col;
        const rawLen = cell.end.col - cell.start.col;
        const delta = rowAdjustment(ledger, cell.start.row, cell.start.col, cell.end.col);
        const renderedWidth = displayWidth(cell.text) + delta;
        const width = Math.max(0, regionEnd - regionStart - rawLen + renderedWidth);
        const space = {
            left: Math.max(cell.start.col - regionStart, 0),
            right: Math.max(trailingSpaces(cell.text), 0),
        };
        return { node: cell, width, space };
    });
    return { node, pipes: parts.pipes, cells };
}

function shifts(col, cell, padding) {
    const space = cell.space;
    const fill = col.width - cell.width;
    if (col.alignment === "center") {
        const shift = Math.floor((fill + space.right - space.left) / 2);
        return [shift, fill - shift];
    }
    if (col.alignment === "right") {
        const shift = space.right - padding;
        return [fill + shift, -shift];
    }
    const shift = space.left - padding;
    return [-shift, fill + shift];
}

function shiftCell(row, col, amount, style, api) {
    if (amount > 0) {
        api.addText(
            { row, col },
            [styled(" ".repeat(amount), style ?? null)],
        );
    } else if (amount < 0) {
        api.addHide(row, col + amount, col);
    }
}
