// Panel edges the person can drag, with the mouse or the arrow keys. Each view remembers its own sizes.
const desk = document.getElementById("desk");
const EDGES = [
  { key: "lib", panel: "library", side: "right", min: 180, max: 620, name: "library" },
  { key: "log", panel: "log", side: "right", min: 170, max: 700, name: "agent log" },
  { key: "mot", panel: "motion", side: "left", min: 170, max: 480, name: "motion panel" },
  { key: "feed", panel: "feed", side: "left", min: 260, max: 900, name: "messages" },
  { key: "stage", panel: "stage", side: "left", min: 220, max: 1100, name: "video", view: "developer" },
  { key: "ask", panel: "ask-box", side: "top", min: 104, max: 460, name: "message box" },
  { key: "tl", panel: "timeline", side: "top", min: 110, max: 700, name: "timeline" },
];
const view = () => document.body.dataset.mode;
const saved = (() => { try { return JSON.parse(localStorage.getItem("sizes")) || {}; } catch { return {}; } })();
const keep = () => { try { localStorage.setItem("sizes", JSON.stringify(saved)); } catch { /* private window: sizes last until it closes */ } };
const upright = (e) => e.side === "left" || e.side === "right";

function set(edge, px) {
  const sizes = (saved[view()] ??= {});
  if (px === null) { delete sizes[edge.key]; desk.style.removeProperty(`--${edge.key}`); } else {
    const room = upright(edge) ? desk.clientWidth * 0.7 : desk.clientHeight * 0.72;
    sizes[edge.key] = Math.round(Math.max(edge.min, Math.min(edge.max, room, px)));
    desk.style.setProperty(`--${edge.key}`, `${sizes[edge.key]}px`);
  }
  place();
}

/** Put every handle on its panel's edge. */
function place() {
  const d = desk.getBoundingClientRect();
  for (const e of EDGES) {
    const r = document.getElementById(e.panel).getBoundingClientRect(), on = r.width > 0 && r.height > 0 && (!e.view || e.view === view());
    e.bar.hidden = !on;
    if (!on) continue;
    Object.assign(e.bar.style, upright(e)
      ? { left: `${(e.side === "left" ? r.left - 8 : r.right) - d.left}px`, top: `${r.top - d.top}px`, width: "8px", height: `${r.height}px` }
      : { left: `${r.left - d.left}px`, top: `${r.top - 8 - d.top}px`, width: `${r.width}px`, height: "8px" });
    e.bar.setAttribute("aria-valuenow", Math.round(upright(e) ? r.width : r.height));
  }
}

function drag(edge, down) {
  if (down.button) return;
  const r = document.getElementById(edge.panel).getBoundingClientRect(), wide = upright(edge), from = wide ? down.clientX : down.clientY, size = wide ? r.width : r.height, sign = edge.side === "right" ? 1 : -1;
  edge.bar.setPointerCapture(down.pointerId);
  document.body.classList.add("sizing");
  const move = (m) => set(edge, size + sign * ((wide ? m.clientX : m.clientY) - from));
  edge.bar.addEventListener("pointermove", move);
  edge.bar.addEventListener("lostpointercapture", () => { edge.bar.removeEventListener("pointermove", move); document.body.classList.remove("sizing"); keep(); }, { once: true });
}

function keys(edge, e) {
  const wide = upright(edge), grow = edge.side === "right" ? "ArrowRight" : wide ? "ArrowLeft" : "ArrowUp", shrink = edge.side === "right" ? "ArrowLeft" : wide ? "ArrowRight" : "ArrowDown";
  if (e.key !== grow && e.key !== shrink) return;
  e.preventDefault();
  const r = document.getElementById(edge.panel).getBoundingClientRect();
  set(edge, (wide ? r.width : r.height) + (e.key === grow ? 20 : -20));
  keep();
}

/** Apply the sizes this view remembers. */
export function restore() {
  for (const e of EDGES) { const px = saved[view()]?.[e.key]; px ? desk.style.setProperty(`--${e.key}`, `${px}px`) : desk.style.removeProperty(`--${e.key}`); }
  place();
}
export function reset() { delete saved[view()]; keep(); restore(); }

export function start() {
  for (const e of EDGES) {
    const b = document.createElement("div");
    b.className = `edge ${upright(e) ? "x" : "y"}`;
    b.tabIndex = 0;
    b.setAttribute("role", "separator");
    b.setAttribute("aria-orientation", upright(e) ? "vertical" : "horizontal");
    b.setAttribute("aria-label", `Resize the ${e.name}`);
    b.title = "Drag to resize, double-click to reset";
    b.onpointerdown = (d) => drag(e, d);
    b.onkeydown = (k) => keys(e, k);
    b.ondblclick = () => { set(e, null); keep(); };
    e.bar = b;
    desk.append(b);
  }
  new ResizeObserver(place).observe(desk);
  new ResizeObserver(place).observe(document.getElementById("timeline"));
  restore();
}
