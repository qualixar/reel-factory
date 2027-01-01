// The library: which folder this is, what is in it, and what the film is using right now.
import { store, on, emit, api, film, color, label, TRACKS } from "/ui/store.js";
import { seek } from "/ui/stage.js";

const $ = (id) => document.getElementById(id);
const el = (tag, cls, text) => Object.assign(document.createElement(tag), { className: cls || "", textContent: text ?? "" });
const TABS = ["media", "scenes", "sounds", "effects"];
let files = { folder: "", images: [], renders: [], scenes: [] }, chosenAt = 0, shown = "media";

const size = (n) => (n > 1e6 ? `${(n / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1000))} KB`);
const head = (text, n) => { const h = el("p", "head", text); if (n !== undefined) h.append(el("span", "", n)); return h; };
const keyed = (node, ...keys) => { node.dataset.use = keys.filter(Boolean).join(" "); return node; };

function open(name, byHand) {
  if (byHand) chosenAt = Date.now();
  if (shown === name && !byHand) return;
  shown = name;
  for (const t of TABS) { $(`tab-${t}`).setAttribute("aria-selected", t === name); $(`list-${t}`).hidden = t !== name; }
}

function clipRow(m) {
  const b = keyed(el("button", "clip-row"), `m:${m.name}`), pic = el("i", "src"), name = el("span", "src-name");
  if (m.strip) pic.style.backgroundImage = `url("${film(`media/${m.name}-strip.jpg`)}")`; else pic.classList.add("sound");
  name.append(el("b", "", m.name), el("span", "", `${m.dur.toFixed(1)}s`));
  b.append(pic, name);
  if (m.width > 0 && !m.cutout) {
    const cut = el("button", "mini", "Cut me out");
    cut.title = "Separate the speaker from the room, for 3D sets";
    cut.onclick = (e) => { e.stopPropagation(); cut.disabled = true; cut.textContent = "Cutting"; api(`/api/cutout?name=${m.name}`, "").catch(() => drawMedia()); };
    const box = el("div", "clip-box"); box.append(b, cut); return wire(b, m, box);
  }
  return wire(b, m, b);
}
function wire(b, m, out) {
  b.title = `media/${m.file}`;
  b.onclick = () => { const c = Object.values(store.clips).find((x) => x.src === m.name || x.text === m.name); if (c) seek(c.start + 0.05); };
  return out;
}

function picture(url, name, use, place) {
  const f = keyed(el("figure", "shot"), use), i = el("i");
  i.style.backgroundImage = `url("${url}")`;
  if (place) Object.assign(i.style, place);
  f.title = name;
  f.append(i);
  return f;
}

function pictures() {
  const grid = el("div", "pics");
  for (const m of store.media.filter((x) => x.cutout)) {
    for (let i = 0; i < 8; i += 1) grid.append(picture(film(`media/${m.name}-stills.jpg`), `${m.name}, still ${i + 1}`, `p:${m.name}`, { backgroundSize: "800% 100%", backgroundPosition: `${(i / 7) * 100}% 0` }));
  }
  for (const f of files.images) grid.append(picture(film(`images/${encodeURIComponent(f.name)}`), `images/${f.name}`, `i:${f.name}`));
  return grid;
}

function drawMedia() {
  const clips = store.media.filter((m) => m.width > 0), pics = pictures(), out = [head("Clips", clips.length), ...clips.map(clipRow)];
  out.push(head("Pictures", pics.children.length), pics.children.length ? pics : el("p", "none", "Put pictures in the images folder and they appear here."));
  out.push(head("Exports", files.renders.length));
  if (!files.renders.length) out.push(el("p", "none", "Nothing exported yet."));
  for (const f of files.renders) { const a = Object.assign(el("a", "file", f.name), { href: film(`renders/${encodeURIComponent(f.name)}`), target: "_blank" }); a.append(el("span", "", size(f.size))); out.push(a); }
  $("list-media").replaceChildren(...out);
}

function drawScenes() {
  const sets = Object.values(store.clips).filter((c) => /^(factory|billboard|worlds)/.test(c.fx || "")).sort((a, b) => a.start - b.start), own = files.scenes, out = [];
  const go = (c, text, about) => { const b = keyed(el("button", "item"), `c:${c.id}`); b.append(el("b", "", text), el("span", "", about)); b.onclick = () => seek(c.start + 0.05); return b; };
  if (sets.length) out.push(head("3D set", sets.length), ...sets.map((c) => go(c, c.fx.replace(/^(factory|billboard|worlds)-/, "").replace(/^(factory|billboard|worlds)$/, "Whole set: $1"), `${c.start.toFixed(1)} to ${(c.start + c.dur).toFixed(1)}s`)));
  out.push(head("Scenes", own.length));
  if (!own.length) out.push(el("p", "none", "Scenes an agent draws for this video land here."));
  for (const f of own) { const id = f.name.replace(/\.html$/, ""), c = store.clips[id]; out.push(c ? go(c, id, `scenes/${f.name}, ${size(f.size)}`) : Object.assign(el("p", "file", f.name))); }
  $("list-scenes").replaceChildren(...out);
}

function drawSounds() {
  const row = (name, url, about) => {
    const b = keyed(el("button", "item"), `s:${name}`, `m:${name}`);
    b.append(el("b", "", name), el("span", "", about));
    b.setAttribute("aria-label", `Play ${name}`);
    b.onclick = () => { const a = new Audio(url); a.volume = 0.7; a.play().catch(() => emit("problem", `${name} could not be played`)); };
    return b;
  };
  const music = store.media.filter((m) => !m.width);
  $("list-sounds").replaceChildren(head("Music and voice", music.length), ...music.map((m) => row(m.name, film(`media/${m.file}`), `${m.dur.toFixed(1)}s`)), head("Effects", store.sounds.length), ...store.sounds.map((s) => row(s.name, film(`assets/sfx/${s.name}.ogg`), `${s.dur}s, by ${s.author}`)));
}

async function drawEffects(q = "") {
  const r = await api(`/api/fx?limit=60&q=${encodeURIComponent(q)}`);
  const item = (name, about, title) => { const d = keyed(el("div", "item"), `f:${name}`); d.append(el("b", "", title || name), el("span", "", about)); return d; };
  $("effects").replaceChildren(head("Built in", r.own.length), ...r.own.map((f) => item(f.name, f.about)), head("HyperFrames blocks", r.totalBlocks), ...r.blocks.map((b) => item(`block:${b.name}`, b.description, b.title || b.name)));
}

/** What one timeline clip takes from the library. */
function uses(c) {
  const set = ["factory-clips", "factory-mistake", "billboard-city"].includes(c.fx) ? store.media.filter((m) => m.cutout).map((m) => `p:${m.name}`) : [];
  return [`c:${c.id}`, c.src && `m:${c.src}`, c.src && `s:${c.src}`, c.fx && `f:${c.fx}`, c.fx === "picture" && `i:${c.text}`, ["filmstrip", "factory-mac", "billboard-mac", "billboard-live", "worlds-mac", "worlds-screen", "worlds-show"].includes(c.fx) && `m:${c.text}`, ...set].filter(Boolean);
}

/** Light up everything under the playhead. */
function now() {
  const t = store.time, on_ = new Map();
  for (const c of Object.values(store.clips)) if (t >= c.start && t < c.start + c.dur) for (const u of uses(c)) on_.set(u, TRACKS[c.track]);
  let n = 0;
  document.querySelectorAll("#library [data-use]").forEach((node) => {
    const by = node.dataset.use.split(" ").map((u) => on_.get(u)).find(Boolean);
    node.classList.toggle("live", Boolean(by));
    if (by) { node.style.setProperty("--c", by); n += node.closest("[hidden]") ? 0 : 1; }
  });
  $("in-use").textContent = n ? `${n} in use at this moment` : "";
}

/** An agent reached for something: show it, unless the person is browsing. */
function follow(e) {
  const c = e.op.do === "add" ? e.op : store.clips[e.op.id];
  if (!c) return;
  const tab = e.op.do === "scene" || /^(factory|billboard|worlds)/.test(c.fx || "") || c.fx === "custom" ? "scenes" : c.track === "sound" || c.track === "music" ? "sounds" : c.track === "video" || c.fx === "picture" ? "media" : "effects";
  if (e.agent !== "you" && Date.now() - chosenAt > 12000) open(tab);
  if (tab === "scenes") drawScenes();
  const names = uses(c), node = [...document.querySelectorAll("#library [data-use]")].find((x) => x.dataset.use.split(" ").some((u) => names.includes(u) && !u.startsWith("c:")));
  if (!node) return;
  node.style.setProperty("--c", color(e.agent));
  node.classList.remove("took"); void node.offsetWidth; node.classList.add("took");
  const list = node.closest(".list");
  if (!list.hidden) list.scrollTop = node.offsetTop - list.offsetTop - 70;
  $("in-use").textContent = `${label(e.agent)} took ${c.src || c.fx}`;
}

async function readFolder() {
  const next = await api("/api/files");
  if (JSON.stringify(next) === JSON.stringify(files)) return;
  files = next;
  const parts = files.folder.split("/");
  $("folder").textContent = parts.slice(-2).join(" / ");
  $("folder").title = files.folder;
  drawMedia(); drawScenes(); now();
}

export function start() {
  for (const t of TABS) $(`tab-${t}`).onclick = () => open(t, true);
  $("open-folder").onclick = () => api("/api/open", "").catch((e) => emit("problem", e.message));
  const quiet = (p) => p.catch((e) => emit("problem", e.message));
  on("loaded", () => { drawMedia(); drawScenes(); drawSounds(); quiet(readFolder()); });
  on("edit", follow);
  on("synced", () => { drawScenes(); now(); });
  on("time", now);
  on("render", (r) => { if (r.state === "done" || r.state === "saved") quiet(readFolder()); });
  let typing = 0;
  $("find").oninput = () => { chosenAt = Date.now(); clearTimeout(typing); typing = setTimeout(() => quiet(drawEffects($("find").value)), 160); };
  setInterval(() => { if (!document.hidden) quiet(readFolder()); }, 5000);
  quiet(drawEffects());
  open("media", true); chosenAt = 0;
}
