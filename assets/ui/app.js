import { store, on, api, edit, emit, film, listen, load, replay } from "/ui/store.js";
import * as stage from "/ui/stage.js";
import * as timeline from "/ui/timeline.js";
import * as panels from "/ui/panels.js";
import * as library from "/ui/library.js";
import * as studio from "/ui/studio.js";
import * as layout from "/ui/layout.js";
import "/ui/cursors.js";

const $ = (id) => document.getElementById(id);

function mode(name) {
  document.body.dataset.mode = name;
  $("to-creator").setAttribute("aria-pressed", name === "creator");
  $("to-developer").setAttribute("aria-pressed", name === "developer");
  try { localStorage.setItem("mode", name); } catch { /* private window: the choice just is not kept */ }
  layout.restore();
  timeline.draw();
}

function fonts() {
  for (const [name, file, weight] of [["Geist", "Geist-Variable.woff2", "100 900"], ["Geist Mono", "GeistMono-Medium.woff2", "500"]]) {
    const f = new FontFace(name, `url(${film(`assets/fonts/${file}`)})`, { weight });
    f.load().then(() => document.fonts.add(f), () => {});
  }
}

function keys(e) {
  if (e.target.matches("input, textarea, select") || document.querySelector("dialog[open]")) return;
  if (e.key === "m") stage.mute();
  if (e.key === "Home") { e.preventDefault(); stage.seek(0); }
  if (e.key === " " && !e.target.matches("button")) { e.preventDefault(); stage.play(); }
  if (e.key === "z" && (e.metaKey || e.ctrlKey)) { e.preventDefault(); edit({ do: "undo" }).catch((err) => emit("problem", err.message)); }
}

async function begin() {
  const s = await api("/api/state");
  Object.assign(store, { filmPort: s.filmPort, filmBase: s.filmBase });
  fonts();
  timeline.start();
  panels.start();
  library.start();
  layout.start();
  studio.start();
  await stage.start();
  on("lost", () => { document.body.classList.add("lost"); });
  on("back", () => { document.body.classList.remove("lost"); });
  await load();
  listen();
  const asked = new URLSearchParams(location.search).get("mode");
  let kept = null;
  try { kept = localStorage.getItem("mode"); } catch { /* private window */ }
  mode([asked, kept].find((m) => m === "creator" || m === "developer") || "creator");
  $("to-creator").onclick = () => mode("creator");
  $("to-developer").onclick = () => mode("developer");
  $("replay").onclick = replay;
  $("render").onclick = () => api("/api/render?quality=standard", "").catch((e) => emit("problem", e.message));
  addEventListener("keydown", keys);
}

begin().catch((e) => { $("empty").textContent = `The editor could not start: ${e.message}`; });
