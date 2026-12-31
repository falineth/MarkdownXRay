const divider = document.querySelector(".tree-divider");
if (!divider) return;
const workspace = divider.parentElement;
const tree = divider.previousElementSibling;
let preferred;
let offset;

function resize() {
    const width = workspace.clientWidth;
    const min = Math.min(140, Math.floor(width / 4));
    const max = Math.floor(width / 2);
    if (preferred === undefined) {
        workspace.style.removeProperty("--tree-width");
    } else {
        const size = Math.max(min, Math.min(max, preferred));
        workspace.style.setProperty("--tree-width", size + "px");
    }
    divider.setAttribute("aria-valuemin", min);
    divider.setAttribute("aria-valuemax", max);
    divider.setAttribute("aria-valuenow", tree.offsetWidth);
}

new ResizeObserver(resize).observe(workspace);
divider.onpointerdown = event => {
    if (event.button !== 0 || !event.isPrimary) return;
    divider.setPointerCapture(event.pointerId);
    offset = event.clientX - tree.offsetWidth;
};
divider.onpointermove = event => {
    if (!event.isPrimary || !divider.hasPointerCapture(event.pointerId)) return;
    preferred = event.clientX - offset;
    resize();
};
divider.onkeydown = event => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    preferred = tree.offsetWidth + (event.key === "ArrowLeft" ? -16 : 16);
    resize();
};
divider.ondblclick = () => {
    preferred = undefined;
    resize();
};
