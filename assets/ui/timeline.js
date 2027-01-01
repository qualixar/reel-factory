// The timeline. The person can drag, trim, nudge and delete; each change is a normal edit in the log.
import { store, on, emit, edit, film, color, source, TRACKS } from "/ui/store.js";
import { seek } from "/ui/stage.js";

const box = document.getElementById("timeline"), tracks = document.getElementById("tracks");
const ruler = document.getElementById("ruler"), head = document.getElementById("head");
const ROWS = [["video", "Video", 56], ["graphics", "Graphics", 22], ["captions", "Captions", 22], ["sound", "Sound", 18], ["music", "Music", 22]];
const LEFT = 84, RIGHT = 16, MAX_LANES = 4;
let scale = 40, tall = 1;

const sec = (n) => Math.round(n * 1000) / 1000;
const span = () => Math.max(6, store.duration * 1.02);

/** Overlapping clips go on separate lines. */
export function lanes(clips) {
  const ends = [], out = new Map();
  for (const c of [...clips].sort((a, b) => a.start - b.start || a.id.localeCompare(b.id))) {
    let i = ends.findIndex((end) => end <= c.start + 0.001);
    if (i < 0) i = ends.length < MAX_LANES ? ends.push(0) - 1 : ends.indexOf(Math.min(...ends));
    ends[i] = c.start + c.dur;
    out.set(c.id, i);
  }
  return [out, Math.max(1, ends.length)];
}

function wave(canvas, clip, m, width) {
  const w = Math.max(1, Math.round(width)), h = 20, d = devicePixelRatio || 1;
  canvas.width = w * d; canvas.height = h * d;
  canvas.style.cssText = `width:${w}px;height:${h}px`;
  const g = canvas.getContext("2d");
  g.scale(d, d);
  g.fillStyle = "#a9c9ff";
  for (let x = 0; x < w; x += 3) {
    const v = m.peaks[Math.floor(((clip.in || 0) + (x / w) * clip.dur) * 25)] || 0;
    g.fillRect(x, h / 2 - Math.max(0.6, v * 9), 2, Math.max(1.2, v * 18));
  }
}

function paint(el, clip, width) {
  const m = source(clip.src), text = el.querySelector("span");
  const beat = /^(?:factory|billboard|worlds)-(.+)/.exec(clip.fx || "")?.[1];
  text.textContent = (beat && beat[0].toUpperCase() + beat.slice(1)) || (clip.text || "").replaceAll("|", " ") || (clip.fx === "custom" ? clip.id : clip.fx) || clip.src;
  if (clip.track !== "video" || !m) return;
  const pic = el.querySelector(".pic") || el.insertBefore(Object.assign(document.createElement("div"), { className: "pic" }), text);
  pic.style.backgroundImage = `url("${film(`media/${m.name}-strip.jpg`)}")`;
  pic.style.backgroundSize = `${m.dur * scale}px 100%`;
  pic.style.backgroundPosition = `${-(clip.in || 0) * scale}px 0`;
  const sig = `${clip.in}|${clip.dur}|${width}`;
  if (el.dataset.sig === sig) return;
  el.dataset.sig = sig;
  wave(el.querySelector("canvas") || el.appendChild(document.createElement("canvas")), clip, m, width);
}

function make(clip) {
  const el = document.createElement("div");
  el.dataset.id = clip.id;
  el.tabIndex = 0;
  el.setAttribute("role", "button");
  el.append(document.createElement("span"));
  el.addEventListener("pointerdown", (e) => drag(e, el, clip.id));
  el.addEventListener("focus", () => select(clip.id));
  el.addEventListener("keydown", (e) => keys(e, clip.id));
  if (!loadingAll) el.classList.add("new");
  return el;
}

let loadingAll = false;
export function draw() {
  scale = Math.max(4, (box.clientWidth - LEFT - RIGHT) / span());
  const sorted = ROWS.map(([id, , high]) => { const clips = Object.values(store.clips).filter((c) => c.track === id); return [id, high, clips, ...lanes(clips)]; });
  const natural = sorted.reduce((n, [id, high, clips, , count]) => n + (id === "music" && !clips.length ? 0 : count * (high + 4) + 7), 0), sized = document.getElementById("desk").style.getPropertyValue("--tl");
  tall = sized ? Math.max(0.75, Math.min(3.2, (parseFloat(sized) - 40) / natural)) : 1;
  for (const [id, base, clips, where, count] of sorted) {
    const high = Math.round(base * tall), row = tracks.querySelector(`[data-track=${id}]`);
    row.hidden = id === "music" && !clips.length;
    const lane = row.querySelector(".lane"), old = new Map([...lane.children].map((e) => [e.dataset.id, e]));
    row.style.height = `${count * (high + 4) + 6}px`;
    for (const c of clips) {
      const el = old.get(c.id) || lane.appendChild(make(c)), width = Math.max(5, c.dur * scale - 2);
      old.delete(c.id);
      el.className = `clip ${id} ${el.classList.contains("new") ? "new" : ""} ${el.classList.contains("drag") ? "drag" : ""} ${store.selected === c.id ? "sel" : ""} ${c.fx === "custom" && !store.scenes.has(c.id) ? "wait" : ""} ${width > 92 ? "roomy" : ""}`;
      el.style.cssText = `--c:${TRACKS[id]};--by:${color(c.by)};left:${c.start * scale}px;width:${width}px;top:${4 + where.get(c.id) * (high + 4)}px;height:${high}px`;
      el.setAttribute("aria-label", `${c.text || c.fx || c.src}, ${c.start.toFixed(1)} to ${(c.start + c.dur).toFixed(1)} seconds, by ${c.by}`);
      paint(el, c, width);
    }
    old.forEach((el) => el.remove());
  }
  drawRuler();
  move();
}

function drawRuler() {
  const w = box.clientWidth, d = devicePixelRatio || 1, g = ruler.getContext("2d");
  ruler.width = w * d; ruler.height = 24 * d;
  g.scale(d, d);
  g.font = "11px Geist, sans-serif";
  const step = [0.5, 1, 2, 5, 10, 30, 60].find((s) => s * scale > 62) || 120;
  for (let t = 0; t <= span(); t += step / 5) {
    const x = LEFT + t * scale, big = Math.abs(t / step - Math.round(t / step)) < 0.01;
    g.fillStyle = big ? "#9aa1b2" : "#353b4b";
    g.fillRect(x, big ? 14 : 18, 1, big ? 10 : 6);
    if (big) g.fillText(`${Math.round(t * 10) / 10}s`, x + 4, 12);
  }
}

const move = () => { head.style.left = `${LEFT + store.time * scale - 1}px`; };

export function select(id) {
  if (store.selected === id) return;
  store.selected = id;
  tracks.querySelectorAll(".clip").forEach((el) => el.classList.toggle("sel", el.dataset.id === id));
  emit("selected", id);
}

const change = (op) => edit(op).catch((e) => { emit("problem", e.message); draw(); });

function drag(e, el, id) {
  if (e.button || store.replaying) return;
  const was = { ...store.clips[id] }, r = el.getBoundingClientRect(), x0 = e.clientX;
  const edge = r.width > 26 ? (x0 - r.left < 8 ? "left" : r.right - x0 < 8 ? "right" : "") : "";
  let next = null;
  select(id);
  el.setPointerCapture(e.pointerId);
  el.classList.add("drag");
  const onMove = (m) => {
    const by = (m.clientX - x0) / scale;
    if (Math.abs(m.clientX - x0) < 3 && !next) return;
    if (edge === "right") next = { dur: sec(Math.max(0.1, was.dur + by)) };
    else if (edge === "left") {
      const d = Math.max(-was.start, Math.min(by, was.dur - 0.1), was.src ? -(was.in || 0) : -Infinity);
      next = { start: sec(was.start + d), dur: sec(was.dur - d), ...(was.src ? { in: sec((was.in || 0) + d) } : {}) };
    } else next = { start: sec(Math.max(0, was.start + by)) };
    store.clips[id] = { ...was, ...next };
    draw();
  };
  const onUp = () => {
    el.removeEventListener("pointermove", onMove);
    el.classList.remove("drag");
    store.clips[id] = was;
    if (next) change({ do: "set", id, ...next });
    else seek(was.start + (x0 - r.left) / scale);
  };
  el.addEventListener("pointermove", onMove);
  el.addEventListener("pointerup", onUp, { once: true });
}

function keys(e, id) {
  const c = store.clips[id];
  if (!c) return;
  if (e.key === "Delete" || e.key === "Backspace") { e.preventDefault(); change({ do: "remove", id }); }
  if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
    e.preventDefault();
    change({ do: "set", id, start: sec(Math.max(0, c.start + (e.key === "ArrowLeft" ? -0.1 : 0.1))) });
  }
}

export function start() {
  for (const [id, name] of ROWS) {
    const row = document.createElement("div");
    row.className = "track";
    row.dataset.track = id;
    row.innerHTML = `<span>${name}</span><div class="lane"></div>`;
    tracks.append(row);
  }
  const scrub = (e) => seek((e.clientX - ruler.getBoundingClientRect().left - LEFT) / scale);
  ruler.onpointerdown = (e) => { ruler.setPointerCapture(e.pointerId); scrub(e); ruler.onpointermove = scrub; };
  ruler.onpointerup = () => { ruler.onpointermove = null; };
  on("loaded", () => { loadingAll = true; draw(); loadingAll = false; });
  on("edit", draw);
  on("synced", draw);
  on("time", move);
  new ResizeObserver(draw).observe(box);
}
