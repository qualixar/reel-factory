// The panels around the film: log, code, motion, and the creator's plain view.
import { store, on, emit, edit, film, color, label, key, source } from "/ui/store.js";
import { seek } from "/ui/stage.js";
import { select } from "/ui/timeline.js";

const $ = (id) => document.getElementById(id);
const el = (tag, cls, text) => Object.assign(document.createElement(tag), { className: cls || "", textContent: text ?? "" });
const tint = (node, agent) => { node.style.setProperty("--c", color(agent)); return node; };
const KEEP = 60;

/** Scene code as readable lines: agents often send a whole scene on one line. Only for showing. */
function sceneLines(html) {
  const lines = html.split("\n");
  if (lines.every((l) => l.length <= 160)) return lines.filter((l) => l.trim());
  let out = "", quote = "", parens = 0;
  for (let i = 0; i < html.length; i += 1) {
    const ch = html[i];
    out += ch;
    if (quote) { if (ch === quote && html[i - 1] !== "\\") quote = ""; continue; }
    if (ch === '"' || ch === "`") quote = ch;
    else if (ch === "(") parens += 1;
    else if (ch === ")") parens = Math.max(0, parens - 1);
    else if (ch === "\n") parens = 0;
    else if ((parens === 0 && (ch === ";" || ch === "}")) || (ch === ">" && html[i + 1] === "<")) out += "\n";
  }
  return out.split("\n").filter((l) => l.trim());
}

/** One short technical line per edit, for the log. */
function line(op) {
  const at = (c) => `${Number(c.start ?? 0).toFixed(1)}s`;
  switch (op.do) {
    case "add": return `${op.track === "video" ? "cut" : op.fx === "custom" ? `new scene ${op.id}` : op.fx || op.src} ${op.text ? `"${op.text.replaceAll("|", " ")}" ` : op.track === "video" ? `${op.src} ` : ""}@${at(op)}`;
    case "set": return `set ${op.id} ${Object.entries({ ...op, ...op.params }).filter(([k]) => !["do", "id", "params"].includes(k)).map(([k, v]) => `${k}=${typeof v === "object" ? "…" : v}`).join(" ")}`;
    case "scene": return `scene ${op.id}, ${sceneLines(op.html).length} lines`;
    case "undo": return `undo edit ${op.seq}`;
    case "remove": return `remove ${op.id}`;
    default: return op.text;
  }
}

/** The same edit in plain words, for the creator. */
function plain(op) {
  const words = (op.text || "").replaceAll("|", ", ");
  if (op.do === "say") return op.text;
  if (op.do === "note") return `You asked: ${op.text}`;
  if (op.do === "add" && op.track === "video") return "Chose a piece of your clip";
  if (op.do === "add" && op.track === "captions") return `Added the caption "${words}"`;
  if (op.do === "add" && op.track === "sound") return `Added the ${op.src} sound`;
  if (op.do === "add" && op.track === "music") return "Put music under it";
  if (op.do === "add" && ["factory", "billboard", "worlds"].includes(op.fx)) return "Opened a 3D world";
  if (op.do === "add" && /^(factory|billboard|worlds)-/.test(op.fx || "")) return `Directed the ${op.fx.split("-").slice(1).join(" ")} moment`;
  if (op.do === "add" && op.fx === "custom") return "Started drawing a scene just for this video";
  if (op.do === "add") return words ? `Added "${words}" on screen` : `Added ${(op.fx || op.src || "a piece").replace("block:", "").replaceAll("-", " ")}`;
  if (op.do === "scene") return "Finished a custom scene";
  if (op.do === "set") return "Adjusted a piece";
  if (op.do === "remove") return "Took a piece out";
  return "Took back a change";
}

function addLog(e, first) {
  const li = tint(el("li", e.op.do), e.agent), t = (e.t - first) / 1000;
  const body = el("span");
  body.append(el("b", "", label(e.agent)), ` ${line(e.op)}`);
  li.append(el("time", "", t < 1000 ? t.toFixed(1) : `${Math.round(t / 60)}m`), body);
  const list = $("log").querySelector("ol");
  list.prepend(li);
  while (list.children.length > KEEP) list.lastChild.remove();
}

function addSaid(e) {
  if (e.op.do === "say" || e.op.do === "note" || !$("now").textContent) $("now").textContent = plain(e.op);
  const text = plain(e.op), list = $("said"), last = list.firstChild;
  if (last?.lastChild.textContent === text) return;
  const li = tint(el("li"), e.agent);
  li.append(el("i"), el("span", "", text));
  list.prepend(li);
  while (list.children.length > 24) list.lastChild.remove();
}

const TOKENS = /("(?:[^"\\]|\\.)*")|(\b\d+(?:\.\d+)?\b)|(<\/?[a-zA-Z][\w-]*|\b(?:const|let|return|function|window|gsap|do|add|set)\b)/g;
function codeLine(text, fresh) {
  const row = el("div", fresh ? "new" : "");
  let at = 0;
  for (const m of text.matchAll(TOKENS)) {
    row.append(text.slice(at, m.index), el("span", m[1] ? "s" : m[2] ? "n" : "k", m[0]));
    at = m.index + m[0].length;
  }
  row.append(text.slice(at));
  return row;
}

/** An edit as an agent would type it: what it does first, empty fields left out. */
function compact(op) {
  const { do: kind, id, track, by: _by, params, ...rest } = op;
  const { words: _words, ...own } = params || {};
  const kept = Object.fromEntries(Object.entries({ id, track, ...rest }).filter(([, v]) => v !== undefined && v !== ""));
  return JSON.stringify({ do: kind, ...kept, ...(Object.keys(own).length ? { params: own } : {}) });
}

let sceneShown = 0;
function showCode(e) {
  const pre = $("code").querySelector("pre"), rows = Math.max(6, Math.floor(pre.clientHeight / 19.2));
  if (e.op.do !== "scene" && Date.now() - sceneShown < 4000) return;
  tint($("code"), e.agent);
  $("code-who").textContent = e.role ? `${label(e.agent)}, ${e.role}` : label(e.agent);
  if (e.op.do === "scene") {
    sceneShown = Date.now();
    $("code-name").textContent = `scenes/${e.op.id}.html`;
    const all = sceneLines(e.op.html);
    pre.replaceChildren(...all.slice(0, rows).map((l) => codeLine(l.slice(0, 160), true)));
    return;
  }
  if (sceneShown) { sceneShown = 0; pre.replaceChildren(); }
  $("code-name").textContent = "edits.jsonl";
  pre.querySelectorAll(".new").forEach((d) => d.classList.remove("new"));
  pre.append(codeLine(compact(e.op).slice(0, 220), true));
  while (pre.children.length > rows) pre.firstChild.remove();
}

const SLIDERS = {
  video: [["zoom", 1, 3, 0.05, 1], ["focus", 0, 100, 1, 50]],
  graphics: [["y", 0, 1800, 10, 300], ["size", 30, 320, 2, 120]],
  captions: [["y", 0, 1800, 10, 1270], ["size", 30, 180, 2, 96]],
  sound: [["volume", 0, 2, 0.05, 0.6]], music: [["volume", 0, 2, 0.05, 0.3]],
};
/** The sliders that change something for this clip: a custom scene places itself, a block takes a scale. */
function slidersFor(c) {
  if (c.fx === "custom") return [];
  if (c.fx?.startsWith("block:")) return [["y", -600, 1800, 10, 0], ["scale", 0.2, 2, 0.05, 1]];
  return SLIDERS[c.track];
}
function showMotion(id) {
  const c = store.clips[id];
  if (!c) return;
  tint($("motion"), c.by);
  const [a, b, x, y] = (store.fx.find((f) => f.name === c.fx) || { ease: [0.3, 0, 0.3, 1] }).ease;
  $("curve").setAttribute("d", `M10 110C${10 + a * 180} ${110 - b * 90} ${10 + x * 180} ${110 - y * 90} 190 20`);
  $("motion-name").textContent = c.fx === "custom" ? c.id : c.fx || c.src;
  const rows = [["start", 0, Math.max(10, store.duration), 0.05, c.start], ["length", 0.1, 12, 0.05, c.dur], ...slidersFor(c).map(([k, lo, hi, st, d]) => [k, lo, hi, st, c.params?.[k] ?? d])];
  $("sliders").replaceChildren(...rows.map(([name, lo, hi, step, value]) => {
    const row = el("label", "", name), input = el("input"), out = el("output");
    Object.assign(input, { type: "range", min: lo, max: hi, step, value });
    out.textContent = Math.round(value * 100) / 100;
    input.oninput = () => { out.textContent = input.value; };
    input.onchange = () => {
      const v = Number(input.value), op = name === "start" ? { start: v } : name === "length" ? { dur: v } : { params: { [name]: v } };
      edit({ do: "set", id, ...op }).catch((e) => emit("problem", e.message));
    };
    row.append(input, out);
    return row;
  }));
}

function showAgents() {
  const seen = new Map(), now = Date.now();
  for (const e of store.events) {
    const k = key(e.agent), a = seen.get(k) || { agent: e.agent, n: 0, last: 0, roles: new Map() };
    a.n += 1; a.last = e.t;
    if (e.role) a.roles.set(e.role, (a.roles.get(e.role) || 0) + 1);
    seen.set(k, a);
  }
  $("agents").replaceChildren(...[...seen].map(([k, a]) => {
    const busy = store.replaying || now - a.last < 8000, chip = tint(el("div", `agent${busy ? " busy" : ""}`), a.agent);
    chip.dataset.k = k;
    chip.append(el("i"), label(a.agent), el("small", "", `${a.n} ${a.n === 1 ? "edit" : "edits"}`));
    return chip;
  }));
  const roles = [...seen.values()].flatMap((a) => (a.roles.size ? [...a.roles] : [["", a.n]]).map(([r, n]) => [a.agent, r, n]));
  $("roles").replaceChildren(...roles.slice(0, 7).map(([agent, role, n]) => {
    const d = tint(el("div"), agent);
    d.append(el("i"), role ? `${label(agent)}, ${role}` : label(agent), el("small", "", n));
    return d;
  }));
}

function showStats() {
  const sorted = [...store.delays].sort((a, b) => a - b), mid = sorted[Math.floor(sorted.length / 2)];
  const rows = [["Edits", store.events.length], ["Clips", Object.keys(store.clips).length], ["On screen in", mid === undefined ? "–" : `${mid} ms`], ["Waiting for you", store.listening]];
  $("stats").replaceChildren(...rows.flatMap(([k, v]) => [el("dt", "", k), el("dd", "", v)]));
  $("log-count").textContent = store.replaying ? `Replay, ${store.replaying}× speed` : store.events.length;
  $("replay").textContent = store.replaying ? "Replaying" : "Replay the edit";
  $("replay").disabled = Boolean(store.replaying);
}

function showParts() {
  const cuts = Object.values(store.clips).filter((c) => c.track === "video").sort((a, b) => a.start - b.start).slice(0, 8);
  $("parts").replaceChildren(...cuts.map((c) => {
    const b = el("button", "part"), m = source(c.src);
    b.setAttribute("aria-label", `Go to ${c.start.toFixed(1)} seconds`);
    b.style.flexGrow = c.dur;
    if (m) Object.assign(b.style, { backgroundImage: `url("${film(`media/${m.name}-strip.jpg`)}")`, backgroundSize: `${m.strip * 100}px 56px`, backgroundPosition: `${-Math.floor((c.in || 0) / m.strip_step) * 100}px 0` });
    b.onclick = () => { seek(c.start + 0.05); select(c.id); };
    return b;
  }));
}

function renderState(r) {
  const box = $("render-state");
  $("render").disabled = r.state === "running";
  if (r.state === "running") box.textContent = `Exporting ${r.percent}%`;
  if (r.state === "failed") box.textContent = r.error;
  if (r.state === "done") {
    const a = Object.assign(el("a", "", "Open your video"), { href: film(r.file), target: "_blank" });
    box.replaceChildren(a, ` in ${r.secs}s`);
  }
}

function everything() {
  $("title").textContent = store.project.title;
  $("log").querySelector("ol").replaceChildren();
  $("said").replaceChildren();
  $("code").querySelector("pre").replaceChildren();
  $("now").textContent = store.replaying ? "" : store.events.length ? "Your reel is ready to watch." : "Ready when your agents are.";
  const first = store.events[0]?.t ?? 0;
  for (const e of store.events.slice(-KEEP)) { addLog(e, first); addSaid(e); showCode(e); }
  const last = store.events.findLast((e) => e.op.do === "say");
  if (last) $("now").textContent = last.op.text;
  sync();
}
function sync() {
  $("length").textContent = `${store.duration.toFixed(1)}s, ${store.project.width}×${store.project.height}`;
  showAgents(); showStats(); showParts();
}

export function start() {
  on("loaded", () => { everything(); });
  on("edit", (e) => { showAgents(); addLog(e, store.events[0].t); addSaid(e); showCode(e); if (e.op.id && e.agent !== "you") showMotion(e.op.id); showStats(); });
  on("synced", sync);
  on("stats", showStats);
  on("selected", showMotion);
  on("render", renderState);
  setInterval(showAgents, 2000);
}
