// One cursor per agent. It moves only when that agent really did something, to the thing it touched.
import { store, on, color, label, key } from "/ui/store.js";

const layer = document.getElementById("cursors"), wires = document.getElementById("wires");
const all = new Map();
const ARROW = "M2 1.5 2 16.2 6 12.6 8.6 18.4 11.3 17.2 8.7 11.5 14.2 11.3Z";

function cursor(agent) {
  const k = key(agent);
  if (all.has(k)) return all.get(k);
  const el = document.createElement("div");
  el.className = "cursor";
  el.style.setProperty("--c", color(agent));
  el.innerHTML = `<svg viewBox="0 0 17 20"><path d="${ARROW}"/></svg><b></b>`;
  layer.append(el);
  const c = { el, x: innerWidth / 2, y: 40, timer: 0 };
  all.set(k, c);
  return c;
}

function wire(agent, x, y) {
  const chip = document.querySelector(`.agent[data-k="${CSS.escape(key(agent))}"]`);
  if (!chip) return;
  const r = chip.getBoundingClientRect(), fx = r.left + r.width / 2, fy = r.bottom;
  const p = document.createElementNS("http://www.w3.org/2000/svg", "path");
  p.setAttribute("d", `M${fx} ${fy}C${fx} ${fy + (y - fy) * 0.55} ${x} ${fy + (y - fy) * 0.35} ${x} ${y}`);
  p.setAttribute("stroke", color(agent));
  wires.append(p);
  setTimeout(() => { p.style.opacity = 0; }, 260);
  setTimeout(() => p.remove(), 1000);
}

function target(e) {
  const clip = e.op.id && document.querySelector(`.clip[data-id="${CSS.escape(e.op.id)}"]`);
  const dev = document.body.dataset.mode === "developer";
  const el = clip || (dev ? document.getElementById(e.op.do === "scene" ? "code" : "log") : document.getElementById("now"));
  const r = el?.getBoundingClientRect();
  if (!r || !r.width) return null;
  return clip ? [Math.min(r.right - 10, r.left + Math.max(8, r.width * 0.72)), r.top + r.height * 0.55] : [r.left + Math.min(r.width * 0.6, 260), r.top + 46];
}

on("edit", (e) => {
  // The editor's own work is not an agent's: no cursor, no lines.
  if (e.agent === "reel") return;
  const at = target(e);
  if (!at) return;
  const c = cursor(e.agent), [x, y] = at;
  c.el.querySelector("b").textContent = e.role ? `${label(e.agent)}, ${e.role}` : label(e.agent);
  c.el.style.transform = `translate(${Math.min(x, innerWidth - 120)}px,${Math.min(y, innerHeight - 34)}px)`;
  c.el.classList.remove("rest");
  clearTimeout(c.timer);
  c.timer = setTimeout(() => c.el.classList.add("rest"), 2500);
  if (e.op.do !== "say") wire(e.agent, x, y);
});
on("loaded", () => { if (store.replaying) { all.forEach((c) => c.el.remove()); all.clear(); } });
