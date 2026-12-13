// Each keyed editor owns one bridge. The textarea is the native editing
// surface. Only source offsets cross the selection channel into Rust.
const input = document.querySelector(".editor-input");
if (!input || input.dataset.connected) return;
input.dataset.connected = "true";
const view = input.previousElementSibling;
const lines = view.firstElementChild;
let last = "";
function report() {
    const state = [input.selectionStart, input.selectionEnd,
        input.selectionDirection === "backward", document.activeElement === input];
    if (last === state.join()) return;
    last = state.join();
    dioxus.send(state);
}
for (const name of ["input", "select", "focus", "blur", "keyup", "selectionchange"]) {
    input.addEventListener(name, report);
}
document.addEventListener("selectionchange", report);

function select(anchor, head) {
    input.setSelectionRange(Math.min(anchor, head), Math.max(anchor, head),
        head < anchor ? "backward" : "forward");
    report();
}

function anchorOffset() {
    return input.selectionDirection === "backward" ? input.selectionEnd : input.selectionStart;
}

// Use the browser's text layout for tabs, surrogate pairs and mixed fonts.
function offsetAt(row, x) {
    const base = Number(row.dataset.start);
    const source = row.querySelector(".source");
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
    const position = offsetAt(row, x);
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

// Keep an indentation change in the native undo stack as one replacement.
function indent(text, start, end, outdent) {
    if (!outdent && start === end) return [start, end, "    ", start + 4, start + 4];
    const from = start === 0 ? 0 : text.lastIndexOf("\n", start - 1) + 1;
    const stop = end > start && text[end - 1] === "\n" ? end - 1 : end;
    const next = text.indexOf("\n", stop);
    const to = next < 0 ? text.length : next;
    const old = text.slice(from, to);
    const change = line => outdent ? line.replace(/^(\t| {1,4})/, "") : "    " + line;
    const replacement = old.split("\n").map(change).join("\n");
    const map = pos => {
        if (pos > to) return pos + replacement.length - old.length;
        const prefix = text.slice(from, pos);
        return from + prefix.split("\n").map(change).join("\n").length;
    };
    return [from, to, replacement, map(start), map(end)];
}

input.addEventListener("keydown", e => {
    if (e.isComposing || e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.key === "Escape") { input.blur(); return; }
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
    if (e.key !== "Tab") return;
    e.preventDefault();
    const direction = input.selectionDirection;
    const [from, to, text, start, end] = indent(input.value, input.selectionStart,
        input.selectionEnd, e.shiftKey);
    if (input.value.slice(from, to) === text) return;
    input.setSelectionRange(from, to);
    if (!document.execCommand(text ? "insertText" : "delete", false, text)) {
        input.setRangeText(text, from, to, "end");
        input.dispatchEvent(new Event("input", { bubbles: true }));
    }
    input.setSelectionRange(start, end, direction);
    report();
});

// Follow keyboard navigation even when the destination isn't mounted yet.
let following = false;
const layout = new MutationObserver(records => {
    if (document.activeElement !== input) return;
    if (records.some(r => r.target === lines && r.type === "attributes")) {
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
        document.removeEventListener("selectionchange", report);
        layout.disconnect();
        removal.disconnect();
        resolve();
    });
    removal.observe(document.body, { childList: true, subtree: true });
});
