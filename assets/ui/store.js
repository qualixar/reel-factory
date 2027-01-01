// What the page knows. Everything here came from the edit log; nothing is invented.
const token = document.body.dataset.token;
const COLORS = { claude: "#ff8f63", codex: "#d3d8ff", antigravity: "#5b9dff", you: "#ffffff" };
const SPARE = ["#ffc83d", "#ff7ac0", "#8fdc5a", "#b78bff", "#ff6b5e"];
export const TRACKS = { video: "#3f87ff", graphics: "#ff5a4a", captions: "#ffc42e", sound: "#58cf57", music: "#a46bff" };

export const store = {
  project: { title: "", width: 1080, height: 1920 }, clips: {}, scenes: new Set(), media: [], events: [], fx: [], sounds: [],
  duration: 0, filmPort: 0, filmBase: "", parked: {}, problems: [], listening: 0, time: 0, playing: false, selected: null, replaying: 0, delays: [],
};

const hooks = {};
export const on = (name, fn) => (hooks[name] ??= []).push(fn);
export const emit = (name, data) => (hooks[name] || []).forEach((fn) => fn(data));

export const key = (agent) => agent.toLowerCase().split(/[ :]/)[0];
export const color = (agent) => {
  const k = key(agent);
  if (!COLORS[k]) COLORS[k] = SPARE[[...k].reduce((n, c) => n + c.charCodeAt(0), 0) % SPARE.length];
  return COLORS[k];
};
export const label = (agent) => agent === "reel" ? "Editor" : agent.charAt(0).toUpperCase() + agent.slice(1);
/** This project's place in the app, such as /p/my-reel. */
export const base = location.pathname.replace(/\/$/, "");
export const film = (path) => `http://${location.hostname}:${store.filmPort}${store.filmBase}/${path}`;
export const source = (name) => store.media.find((m) => m.name === name);

export async function api(path, body) {
  let r;
  // No answer at all means the app is closed. The page says so once, at the top, instead of "Failed to fetch" for every try.
  try { r = await fetch(base + path, { method: body === undefined ? "GET" : "POST", headers: { "X-Reel-Token": token }, body }); } catch { emit("lost"); throw Object.assign(new Error("Reel Factory is closed."), { closed: true }); }
  const text = await r.text();
  if (!r.ok) throw new Error(text);
  return JSON.parse(text);
}
export const edit = (...ops) => api("/api/do", JSON.stringify(ops));

// Same rules as the engine, used only to show a batch step by step before the engine's own result replaces it.
function applyLocal(e) {
  const op = e.op;
  if (op.do === "add") store.clips[op.id] = { ...op, by: e.agent };
  if (op.do === "set" && store.clips[op.id]) {
    const { do: _, id, params, ...rest } = op;
    store.clips[id] = { ...store.clips[id], ...rest, params: { ...store.clips[id].params, ...params } };
  }
  if (op.do === "remove") delete store.clips[op.id];
  if (op.do === "scene") store.scenes.add(op.id);
  store.duration = Object.values(store.clips).reduce((m, c) => Math.max(m, c.start + c.dur), 0);
}

const wait = (ms) => new Promise((r) => setTimeout(r, ms));
let line = Promise.resolve(), onShown = null;
on("shown", () => onShown?.());

let toured = false, shown = Promise.resolve();
/** Resolves when everything that arrived has been shown. */
export const settled = () => line;

async function show(msg) {
  toured = false;
  const many = msg.events.length > 1, quick = Math.min(170, Math.max(45, 2200 / msg.events.length));
  const beat = (e) => /^(factory|billboard|worlds)-/.test(e.op.fx || "");
  for (const e of msg.events) {
    // The moments of a 3D set land one by one, each on its own picture, so wait for the set to be on screen.
    if (many && beat(e) && !toured) { toured = true; await Promise.race([shown, wait(5000)]); }
    const gap = !many ? 0 : beat(e) ? 620 : quick;
    applyLocal(e);
    store.events.push(e);
    emit("edit", e);
    if (gap) await wait(gap);
  }
  store.clips = msg.clips;
  store.parked = msg.parked;
  store.scenes = new Set(msg.scenes);
  store.duration = msg.duration;
  emit("synced");
}

function timePaint(msg) {
  const sent = msg.events[0].t;
  requestAnimationFrame(() => requestAnimationFrame(() => {
    store.delays = [...store.delays, Date.now() - sent].slice(-50);
    emit("stats");
  }));
}

export async function load() {
  const s = await api("/api/state");
  Object.assign(store, s, { scenes: new Set(s.scenes) });
  emit("loaded");
}

let dropped = false;
export function listen() {
  const live = new EventSource(`${base}/api/live?token=${token}`);
  // The browser tries again by itself, except when it was told no. Then we do, so a tab left open comes back with the app.
  live.onerror = () => { dropped = true; emit("lost"); if (live.readyState === EventSource.CLOSED) setTimeout(listen, 3000); };
  live.onopen = () => { if (dropped) { dropped = false; emit("back"); load().catch(() => {}); } };
  live.onmessage = (m) => {
    const msg = JSON.parse(m.data);
    if (msg.type === "edits") { shown = new Promise((r) => { onShown = r; }); line = line.then(() => show(msg)); timePaint(msg); emit("film"); }
    if (["render", "run", "team", "login", "job"].includes(msg.type)) emit(msg.type, msg);
    if (msg.type === "listening") { store.listening = msg.n; emit("stats"); }
    if (msg.type === "reload") load();
  };
}

/** Play the real log again at one constant speed. */
export async function replay() {
  const events = store.events.slice();
  if (!events.length || store.replaying) return;
  const span = events[events.length - 1].t - events[0].t;
  const speed = Math.max(1, Math.round(span / 14000));
  // Edits that arrive meanwhile wait their turn in `line`, so none is lost and none shows out of order.
  line = line.then(async () => {
    Object.assign(store, { replaying: speed, clips: {}, scenes: new Set(), events: [] });
    emit("loaded");
    // Edits sent in one batch share a time. Space them out so each one can be seen landing.
    const gap = Math.min(620, Math.max(130, 15000 / events.length));
    let last = events[0].t, shownAt = performance.now() - gap;
    for (const e of events) {
      const due = shownAt + Math.min(2500, Math.max(gap, (e.t - last) / speed)) - performance.now();
      if (due > 4) await wait(due);
      last = e.t;
      shownAt = performance.now();
      applyLocal(e);
      store.events.push(e);
      emit("edit", e);
    }
    store.replaying = 0;
    // The true state, with anything that came in while this was playing.
    await load();
  });
  await line;
}
