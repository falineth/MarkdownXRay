// Each keyed editor owns one bridge. The textarea is the native editing
// surface. Send edits with their selection so a new caret offset can never
// be rendered against the previous line boundaries.
const input = document.getElementById(`editor-input-${editorId}`);
if (!input || input.dataset.connected) return;
input.dataset.connected = "true";
const view = input.previousElementSibling;
const lines = view.firstElementChild;
let last = "";
let hover = null;
function report(edited = false) {
    if (edited) suppressHover();
    const state = [input.selectionStart, input.selectionEnd,
        input.selectionDirection === "backward", document.activeElement === input, hover];
    if (!edited && last === state.join()) return;
    last = state.join();
    dioxus.send([state, edited ? input.value : null]);
}
function reportSelection() { report(); }
for (const name of ["select", "focus", "blur", "keyup", "selectionchange"]) {
    input.addEventListener(name, reportSelection);
}
document.addEventListener("selectionchange", reportSelection);

// Keep a stationary mouse from revealing rows during edits or keyboard navigation.
function restoreHover() {
    delete lines.dataset.editing;
}
function setHover(group) {
    if (hover === group) return;
    hover = group;
    report();
}
lines.addEventListener("pointermove", e => {
    const group = e.target.closest(".editor-row")?.dataset.group;
    setHover(group == null ? null : Number(group));
});
lines.addEventListener("pointerleave", () => setHover(null));
function suppressHover() {
    hover = null;
    lines.dataset.editing = "true";
    document.addEventListener("mousemove", restoreHover, { once: true });
}
const navigationKeys = new Set([
    "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End", "PageUp", "PageDown",
]);

function select(anchor, head) {
    input.setSelectionRange(Math.min(anchor, head), Math.max(anchor, head),
        head < anchor ? "backward" : "forward");
    report();
}

function anchorOffset() {
    return input.selectionDirection === "backward" ? input.selectionEnd : input.selectionStart;
}

// Use the browser's text layout for tabs, surrogate pairs and mixed fonts.
function offsetAt(source, base, x) {
    const box = source.getBoundingClientRect();
    if (!source.textContent.length) return base;
    if (x <= box.left) return base;
    if (x >= box.right) return base + source.textContent.length;
    const viewport = view.getBoundingClientRect();
    const y = Math.max(viewport.top + 1, Math.min(viewport.top + view.clientHeight - 1,
        (box.top + box.bottom) / 2));
    const point = document.caretPositionFromPoint?.(x, y);
    const hit = point ? null : document.caretRangeFromPoint?.(x, y);
    const node = point?.offsetNode ?? hit?.startContainer;
    if (!node || !source.contains(node)) return base + source.textContent.length;
    const range = document.createRange();
    range.selectNodeContents(source);
    range.setEnd(node, point?.offset ?? hit.startOffset);
    return base + range.toString().length;
}

function hitTest(x, y) {
    const rows = lines.querySelectorAll(".editor-row");
    if (!rows.length) return 0;
    const row = Array.from(rows).find(r => r.getBoundingClientRect().bottom > y)
        ?? rows[rows.length - 1];
    row.dataset.hit = "true";
    let base = Number(row.dataset.start);
    let source = row.querySelector(".source");
    // Touch, page navigation and fast clicks can land before hover expands
    // the block. Measure just the source line that will be under the pointer.
    const count = Number(row.dataset.count);
    const line = Math.min(count - 1, Math.floor((y - row.getBoundingClientRect().top) / 26));
    if (line > 0) {
        const text = input.value;
        for (let i = 0; i < line; i++) {
            const next = text.indexOf("\n", base);
            if (next < 0) break;
            base = next + 1;
        }
        const end = text.indexOf("\n", base);
        source = source.cloneNode(false);
        source.textContent = text.slice(base, end < 0 ? undefined : end);
        source.style.position = "absolute";
        source.style.top = line * 26 + "px";
        row.append(source);
    }
    const position = offsetAt(source, base, x);
    if (line > 0) source.remove();
    delete row.dataset.hit;
    return position;
}

let drag;
function extend() {
    if (!drag) return;
    const box = view.getBoundingClientRect();
    const { x, y, anchor } = drag;
    const outside = (p, min, max) => p < min ? p - min : p > max ? p - max : 0;
    const dx = outside(x, box.left, box.right);
    const dy = outside(y, box.top, box.bottom);
    if (dx || dy) view.scrollBy(dx / 3, dy / 3);
    select(anchor, hitTest(x, Math.min(box.bottom - 1, Math.max(box.top, y))));
    if (dx || dy) drag.frame = requestAnimationFrame(extend);
}

lines.addEventListener("pointerdown", e => {
    if (e.button !== 0) return;
    e.preventDefault();
    group = null;
    const pos = hitTest(e.clientX, e.clientY);
    const anchor = e.shiftKey ? anchorOffset() : pos;
    input.focus({ preventScroll: true });
    select(anchor, pos);
    lines.setPointerCapture(e.pointerId);
    drag = { anchor, x: e.clientX, y: e.clientY };
});
lines.addEventListener("pointermove", e => {
    if (!drag) return;
    cancelAnimationFrame(drag.frame);
    drag.x = e.clientX;
    drag.y = e.clientY;
    extend();
});
lines.addEventListener("lostpointercapture", () => { drag = null; });
lines.addEventListener("dblclick", e => {
    const pos = hitTest(e.clientX, e.clientY);
    const word = new Intl.Segmenter(undefined, { granularity: "word" })
        .segment(input.value).containing(pos);
    if (word) select(word.index, word.index + word.segment.length);
});

function lineIndent(text, pos) {
    const start = pos === 0 ? 0 : text.lastIndexOf("\n", pos - 1) + 1;
    let first = start;
    while (text[first] === " " || text[first] === "\t") first++;
    return [start, first];
}

// History belongs to this mounted textarea. Keep both selections because the
// user can move the caret between an edit and the corresponding undo.
function snapshot() {
    return { text: input.value, start: input.selectionStart, end: input.selectionEnd,
        direction: input.selectionDirection };
}

const undo = [];
const redo = [];
let before = snapshot();
let composing = false;
let group = null;

function record(kind) {
    const after = snapshot();
    if (before.text !== after.text) {
        const now = performance.now();
        const consecutive = ["insertText", "deleteContentBackward", "deleteContentForward"].includes(kind)
            && before.start === before.end && after.start === after.end;
        if (consecutive && group?.kind === kind && now - group.time < 750
            && before.start === group.caret) {
            undo.at(-1).after = after;
        } else {
            undo.push({ before, after });
        }
        // Cap history at 200 edits and roughly 16 MiB of UTF-16 text.
        // Always allow undoing the latest edit, even for a larger document.
        let remaining = 8_000_000;
        for (let i = undo.length - 1; i >= 0; i--) {
            remaining -= undo[i].before.text.length + undo[i].after.text.length;
            if (remaining < 0 || undo.length - i > 200) {
                undo.splice(0, Math.min(i + 1, undo.length - 1));
                break;
            }
        }
        group = consecutive ? { kind, time: now, caret: after.end } : null;
        redo.length = 0;
    }
    before = after;
    report(true);
}

function restore(isRedo) {
    group = null;
    const edit = (isRedo ? redo : undo).pop();
    if (!edit) return;
    (isRedo ? undo : redo).push(edit);
    before = isRedo ? edit.after : edit.before;
    input.value = before.text;
    input.setSelectionRange(before.start, before.end, before.direction);
    report(true);
}

input.addEventListener("beforeinput", e => {
    if (composing) return;
    if (e.inputType === "historyUndo" || e.inputType === "historyRedo") {
        e.preventDefault();
        restore(e.inputType === "historyRedo");
        return;
    }
    before = snapshot();
});
input.addEventListener("input", e => {
    if (composing) report(true);
    else record(e.inputType);
});
input.addEventListener("compositionstart", () => {
    group = null;
    composing = true;
    before = snapshot();
});
input.addEventListener("compositionend", () => {
    composing = false;
    record();
});
input.addEventListener("blur", () => { group = null; });

function replace(from, to, text, start, end) {
    before = snapshot();
    if (before.text.slice(from, to) === text) return;
    input.setRangeText(text, from, to, "end");
    input.setSelectionRange(start, end, before.direction);
    record();
}

input.addEventListener("correct", ({ detail: { start, word, replacement } }) => {
    const end = start + word.length;
    if (input.value.slice(start, end) !== word) return;
    input.focus({ preventScroll: true });
    const caret = start + replacement.length;
    replace(start, end, replacement, caret, caret);
});

function selectedLines(text, start, end) {
    const from = start === 0 ? 0 : text.lastIndexOf("\n", start - 1) + 1;
    const stop = end > start && text[end - 1] === "\n" ? end - 1 : end;
    const next = text.indexOf("\n", stop);
    const to = next < 0 ? text.length : next;
    return [from, to, text.slice(from, to).split("\n")];
}

function quote(text, start, end) {
    const [from, to, rows] = selectedLines(text, start, end);
    // Match the editor's two-column tab stops. Blank rows don't lower the margin.
    const width = (column, char) => char === "\t" ? 2 - column % 2 : 1;
    let margin = Infinity;
    for (const row of rows) {
        let column = 0;
        for (const char of row) {
            if (char !== " " && char !== "\t") {
                margin = Math.min(margin, column);
                break;
            }
            column += width(column, char);
        }
    }
    if (margin === Infinity) margin = 0;

    let offset = from;
    let newStart = start;
    let newEnd = end;
    const replacement = rows.map(row => {
        let i = 0, column = 0;
        while (column < margin && i < row.length) {
            column += width(column, row[i++]);
        }
        // Pad short blank rows or split a tab that crosses the margin.
        const splitTab = column > margin;
        const prefix = splitTab ? " >  " : " ".repeat(margin - column) + "> ";
        const at = splitTab ? i - 1 : i;
        const delta = prefix.length - (i - at);
        if (start >= offset + i) newStart += delta;
        if (end >= offset + i) newEnd += delta;
        offset += row.length + 1;
        return row.slice(0, at) + prefix + row.slice(i);
    }).join("\n");
    return [from, to, replacement, newStart, newEnd];
}

function indent(text, start, end, outdent) {
    const step = "  ";
    if (!outdent && start === end) return [start, end, step, start + step.length, start + step.length];
    const [from, to, rows] = selectedLines(text, start, end);
    const change = line => outdent ? line.replace(/^(\t| {1,2})/, "") : step + line;
    const replacement = rows.map(change).join("\n");
    const map = pos => {
        if (pos > to) return pos + replacement.length - (to - from);
        const prefix = text.slice(from, pos);
        return from + prefix.split("\n").map(change).join("\n").length;
    };
    return [from, to, replacement, map(start), map(end)];
}

const surroundingPairs = new Map([
    ["(", ")"], ["[", "]"], ["{", "}"], ["<", ">"],
    ['"', '"'], ["'", "'"], ["`", "`"], ["|", "|"],
    ["*", "*"], ["_", "_"], ["~", "~"], ["$", "$"], ["=", "="],
]);

input.addEventListener("keydown", e => {
    if (composing || e.isComposing) return;
    const key = e.key.toLowerCase();
    if ((e.ctrlKey || e.metaKey) && !e.altKey && (key === "z" || key === "y")) {
        e.preventDefault();
        restore(key === "y" || e.shiftKey);
        return;
    }
    if ((e.ctrlKey || e.metaKey) && key === "s") {
        group = null;
        e.preventDefault();
        input.closest(".editor").querySelector(".save").click();
        return;
    }
    if (navigationKeys.has(e.key)) {
        group = null;
        suppressHover();
        report();
    }
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.key === ">" && input.selectionStart !== input.selectionEnd) {
        e.preventDefault();
        replace(...quote(input.value, input.selectionStart, input.selectionEnd));
        return;
    }
    const close = surroundingPairs.get(e.key);
    if (close && input.selectionStart !== input.selectionEnd) {
        e.preventDefault();
        const { value, selectionStart: from, selectionEnd: to } = input;
        const wrapped = e.key + value.slice(from, to) + close;
        // Keep the inner text selected so another keystroke can wrap it again.
        replace(from, to, wrapped, from + e.key.length, to + e.key.length);
        return;
    }
    if (e.key === "Escape") { input.blur(); return; }
    if (e.key === "Enter") {
        const { value, selectionStart: from, selectionEnd: to } = input;
        const [start, first] = lineIndent(value, from);
        if (first === start) return;
        e.preventDefault();
        // When splitting inside the indent, the remaining whitespace moves with the text.
        const prefix = value.slice(start, Math.min(from, first));
        const caret = from + 1 + prefix.length + Math.max(0, first - to);
        replace(from, to, "\n" + prefix, caret, caret);
        return;
    }
    if (e.key === "Home") {
        e.preventDefault();
        const head = input.selectionDirection === "backward" ? input.selectionStart : input.selectionEnd;
        const text = input.value;
        const [start, first] = lineIndent(text, head);
        const target = head === first || first === text.length || text[first] === "\n" ? start : first;
        select(e.shiftKey ? anchorOffset() : target, target);
        return;
    }
    if (e.key === "PageUp" || e.key === "PageDown") {
        e.preventDefault();
        const caret = lines.querySelector(".editor-caret");
        const box = view.getBoundingClientRect();
        const page = Math.max(1, view.clientHeight - 26);
        const shift = e.key === "PageUp" ? -page : page;
        const point = caret?.getBoundingClientRect();
        const x = point?.left ?? box.left;
        const y = Math.min(box.top + view.clientHeight - 1,
            Math.max(box.top + 1, (point?.top ?? box.top) + 12));
        const before = view.scrollTop;
        view.scrollTop += shift;
        const anchor = anchorOffset();
        // Wait for the virtual window to cover the requested destination.
        const move = (attempt) => {
            if (!input.isConnected || document.activeElement !== input) return;
            const rows = lines.querySelectorAll(".editor-row");
            const ready = rows.length && rows[0].getBoundingClientRect().top <= y &&
                rows[rows.length - 1].getBoundingClientRect().bottom >= y;
            if (!ready && attempt < 8 && view.scrollTop !== before) {
                requestAnimationFrame(() => move(attempt + 1));
                return;
            }
            const pos = before === view.scrollTop
                ? (shift < 0 ? 0 : input.value.length) : hitTest(x, y);
            select(e.shiftKey ? anchor : pos, pos);
        };
        move(0);
        return;
    }
    if (e.code !== "Tab") return;
    e.preventDefault();
    replace(...indent(input.value, input.selectionStart, input.selectionEnd, e.shiftKey));
});

// Follow keyboard navigation even when the destination isn't mounted yet.
let following = false;
const layout = new MutationObserver(records => {
    if (document.activeElement !== input) return;
    // Hover can reflow blocks above the caret while browsing elsewhere.
    if (records.some(r => r.target === lines && r.attributeName === "data-head")) {
        following = true;
        const top = Number(lines.dataset.top);
        const bottom = top + Number(lines.dataset.height);
        if (top < view.scrollTop) view.scrollTop = top;
        if (bottom > view.scrollTop + view.clientHeight) view.scrollTop = bottom - view.clientHeight;
    }
    const caret = lines.querySelector(".editor-caret");
    if (!caret) return;
    const box = view.getBoundingClientRect();
    const point = caret.getBoundingClientRect();
    const left = point.left - box.left;
    const limit = view.clientWidth - 12;
    const gutter = lines.querySelector(".line-number").offsetWidth;
    const shift = following ? Math.min(0, left - gutter) + Math.max(0, left - limit) : 0;
    if (shift) view.scrollLeft += shift;
    following = false;
    input.style.left = Math.max(0, left - shift) + "px";
    input.style.top = Math.max(0, point.top - box.top) + "px";
});
layout.observe(lines, { childList: true, subtree: true, characterData: true,
    attributes: true, attributeFilter: ["data-top", "data-head", "data-height"] });

await new Promise(resolve => {
    const removal = new MutationObserver(() => {
        if (input.isConnected) return;
        document.removeEventListener("selectionchange", reportSelection);
        document.removeEventListener("mousemove", restoreHover);
        layout.disconnect();
        removal.disconnect();
        resolve();
    });
    removal.observe(document.body, { childList: true, subtree: true });
});
