// Running the whole thing from the page: ask for a reel, choose who works, sign in, add files, record.
import { store, on, emit, api, base, color } from "/ui/store.js";
import * as layout from "/ui/layout.js";

const $ = (id) => document.getElementById(id);
const el = (tag, cls, text) => Object.assign(document.createElement(tag), { className: cls || "", textContent: text ?? "" });
const SHORT = { claude: "Claude", codex: "Codex", antigravity: "Antigravity" };
const ROLES = { auto: "Any job", cuts: "Cuts and captions only", graphics: "Graphics only", sound: "Sound only" };
const EFFORT = { none: "None", minimal: "Minimal", low: "Low", medium: "Medium", high: "High", xhigh: "Extra high", max: "Maximum" };
let info = { agents: [], settings: { agents: {}, powers: {} }, powers: [], working: [], words: true, reel: "reel" }, signing = new Set();
const runs = {};
let began = 0;

export function toast(text, bad) {
  const t = el("p", bad ? "bad" : "", text);
  $("toasts").append(t);
  setTimeout(() => t.remove(), bad ? 9000 : 4500);
}
const quiet = (p) => p.catch((e) => { if (!e.closed) toast(e.message, true); });
const chosen = (a) => info.settings.agents[a.id] || { on: false, model: "", effort: "", role: "auto" };
const ready = (a) => a.installed && a.signedIn;

async function save() {
  drawChips(); drawSettings();
  await api("/api/settings", JSON.stringify(info.settings));
  await look();
}

function drawChips() {
  $("who").replaceChildren(...info.agents.map((a) => {
    const run = runs[a.id], busy = run?.state === "working", b = el("button", "who"), c = chosen(a);
    b.type = "button";
    b.style.setProperty("--c", color(a.id));
    b.classList.toggle("busy", busy);
    b.setAttribute("aria-pressed", ready(a) && c.on);
    b.append(el("i"), el("b", "", SHORT[a.id]));
    if (busy) b.append(el("span", "", run.text || "Working"));
    else if (!a.installed) b.append(el("span", "", "Not installed"));
    else if (!a.signedIn) b.append(el("span", "", "Sign in"));
    b.title = busy ? `Stop ${SHORT[a.id]}` : ready(a) ? `${c.on ? "Leave out" : "Include"} ${SHORT[a.id]}` : "Open settings";
    if (busy) b.append(el("em", "", "Stop"));
    b.onclick = () => {
      if (busy) return quiet(api(`/api/stop?agent=${a.id}`, ""));
      if (!ready(a)) return openSettings();
      info.settings.agents[a.id] = { ...c, on: !c.on };
      quiet(save());
    };
    return b;
  }));
  $("send").disabled = busyNow();
  document.body.classList.toggle("working", busyNow());
  forecast();
}
const busyNow = () => Object.values(runs).some((r) => r.state === "working");
const team = () => info.agents.filter((a) => ready(a) && chosen(a).on).map((a) => a.id);
const asked = () => ({ text: $("note").value.trim(), agents: team(), at: Math.round(store.time * 100) / 100, again: !$("again").hidden && $("again-box").checked });

// Who will do what, shown before anything is sent. The editor decides it; this only says it.
let planTimer = 0;
function inWords(p) {
  const does = p.parts.map((x) => `${SHORT[x.agent]}: ${x.does}`).join(" · ");
  const more = [p.nobody.length && `Nobody you chose may do ${p.nobody.join(" or ")}`, p.build && p.idle.length && `${p.idle.map((i) => SHORT[i]).join(" and ")} ${p.idle.length > 1 ? "have" : "has"} nothing to do`].filter(Boolean).join(". ");
  return { does, more };
}
function forecast() {
  clearTimeout(planTimer);
  $("again").hidden = !Object.keys(store.clips).length || busyNow();
  if (busyNow()) return;
  planTimer = setTimeout(async () => {
    if (!team().length || (!asked().text && !asked().again && Object.keys(store.clips).length)) { $("plan").textContent = ""; return; }
    try {
      const p = inWords(await api("/api/plan", JSON.stringify(asked())));
      if (!busyNow()) $("plan").replaceChildren(el("span", "", p.more ? `${p.does}. ` : p.does), el("b", "", p.more ? `${p.more}.` : ""));
    } catch { $("plan").textContent = ""; }
  }, 250);
}

async function send(e) {
  e?.preventDefault();
  const want = asked();
  if (busyNow()) return;
  if (!want.text) { say("Write what you want first."); $("note").focus(); return; }
  if (!want.agents.length && !store.listening) { say("Choose at least one agent, or sign in under Settings."); return; }
  $("send").disabled = true;
  try {
    const p = await api("/api/ask", JSON.stringify(want));
    $("note").value = ""; $("again-box").checked = false;
    const t = inWords(p);
    $("plan").replaceChildren(el("span", "", t.more ? `${t.does}. ` : t.does), el("b", "", t.more ? `${t.more}.` : ""));
    say(p.parts.length ? "" : "An agent in your terminal heard you.");
  } catch (err) { say(err.message); }
  drawChips();
}
const say = (text) => { $("heard").textContent = text; };

function onRun(m) {
  const was = runs[m.agent]?.text, busy = () => Object.values(runs).some((r) => r.state === "working"), before = busy(), made = () => store.events.filter((e) => e.op.do !== "say" && e.op.do !== "note").length;
  runs[m.agent] = { ...m, text: m.text || was };
  if (!before && busy()) began = made();
  if (m.state === "done" && m.text) say(`${SHORT[m.agent]}: ${m.text.split("\n")[0]}`);
  if (m.state === "failed") { say(`${SHORT[m.agent]} stopped: ${m.text}`); toast(`${SHORT[m.agent]}: ${m.text}`, true); }
  if (m.state === "stopped") say(`${SHORT[m.agent]} stopped.`);
  drawChips();
}

function onTeam(m) {
  if (m.state === "taken") toast(m.text);
  if (m.state === "lost") toast(m.text, true);
  if (m.state !== "done") return;
  const made = store.events.filter((e) => e.op.do !== "say" && e.op.do !== "note").length;
  store.problems = m.problems;
  if (m.problems.length) toast(`Worth a look: ${m.problems.join(" ")}`, true);
  if (made > began) emit("finished");
  drawChips();
}

// ---- settings ----
function choice(label, options, value, change) {
  const box = el("label", "field", label), s = el("select");
  for (const [v, t] of options) s.append(Object.assign(el("option", "", t), { value: v, selected: v === value }));
  s.onchange = () => change(s.value);
  box.append(s);
  return box;
}
function toggle(label, value, change, off) {
  const box = el("label", "toggle"), i = Object.assign(el("input"), { type: "checkbox", checked: value, disabled: Boolean(off) });
  i.onchange = () => change(i.checked);
  box.append(i, el("span", "", label));
  return box;
}

function agentCard(a) {
  const card = el("section", "card"), top = el("header"), c = chosen(a), put = (more) => { info.settings.agents[a.id] = { ...c, ...more }; quiet(save()); };
  card.style.setProperty("--c", color(a.id));
  top.append(el("i"), el("h3", "", a.label), el("small", ready(a) ? "good" : "", !a.installed ? "Not installed" : signing.has(a.id) ? "Finish signing in, in the window that opened" : a.signedIn ? "Signed in" : "Signed out"));
  if (!a.installed) top.append(Object.assign(el("a", "btn", "Get it"), { href: a.site, target: "_blank", rel: "noreferrer" }));
  else if (!a.signedIn) { const b = el("button", "main", "Sign in"); b.disabled = signing.has(a.id); b.onclick = () => { signing.add(a.id); drawSettings(); quiet(api(`/api/login?agent=${a.id}`, "")); }; top.append(b); }
  card.append(top);
  if (a.installed) {
    const row = el("div", "row"), newest = a.offers[0], now = a.offers.find((o) => o.id === a.uses.model), efforts = now?.efforts || [];
    const names = a.offers.map((o) => [o.id, o.name]);
    if (c.model && !a.offers.some((o) => o.id === c.model)) names.unshift([c.model, `${c.model} (your own)`]);
    row.append(toggle("Takes part", c.on, (v) => put({ on: v }), !a.signedIn));
    row.append(choice("Model", [["", newest ? `Newest: ${newest.name}` : "Newest"], ...names, ["+", "Another model…"]], c.model, (v) => {
      if (v !== "+") return put({ model: v, effort: a.offers.find((o) => o.id === v)?.efforts.includes(c.effort) ? c.effort : "" });
      const name = prompt(`Model name for ${a.label}`);
      if (name?.trim()) put({ model: name.trim(), effort: "" }); else drawSettings();
    }));
    if (efforts.length) row.append(choice("Effort", [["", now.usual ? `Usual (${EFFORT[now.usual] || now.usual})` : "Usual"], ...efforts.map((x) => [x, EFFORT[x] || x])], c.effort || "", (v) => put({ effort: v })));
    row.append(choice("May do", Object.entries(ROLES), c.role, (v) => put({ role: v })));
    const took = Object.entries(a.times || {}).map(([k, t]) => `${k} ${t} s`);
    if (took.length) card.append(el("p", "took", `Measured here with this model: ${took.join(", ")}`));
    card.append(row);
  }
  return card;
}

function command(label, text) {
  const d = el("div", "cmd"), b = el("button", "", "Copy");
  d.append(el("b", "", label), el("code", "", text), b);
  b.onclick = () => navigator.clipboard.writeText(text).then(() => { b.textContent = "Copied"; setTimeout(() => { b.textContent = "Copy"; }, 1500); }, () => toast("Could not copy. Select the text and copy it.", true));
  return d;
}

function drawSettings() {
  $("set-agents").replaceChildren(...info.agents.map(agentCard));
  $("set-powers").replaceChildren(...info.powers.map((p) => {
    const d = el("div", "power"), t = toggle(p.id, Boolean(info.settings.powers[p.id]) && p.installed, (v) => { info.settings.powers[p.id] = v; quiet(save()); }, !p.installed);
    d.append(t, el("span", "", p.about), Object.assign(el("a", "", p.installed ? "About" : "Get it"), { href: p.site, target: "_blank", rel: "noreferrer" }));
    return d;
  }));
  const reel = info.reel.includes(" ") ? `"${info.reel}"` : info.reel;
  $("set-connect").replaceChildren(command("Claude Code", `claude mcp add reel-factory -- ${reel} mcp`), command("Codex", `codex mcp add reel-factory -- ${reel} mcp`), command("Antigravity", `agy mcp add reel-factory ${reel} mcp`));
  $("set-words").textContent = info.words ? "Speech model found. New clips get a transcript." : "No speech model found, so new clips get no transcript and no captions. Put a whisper.cpp ggml model in ~/.reel/models.";
}
function openSettings() { drawSettings(); $("settings").showModal(); quiet(look()); }

async function look(fresh) {
  info = await api(`/api/studio${fresh ? "?refresh=true" : ""}`);
  for (const id of info.working) runs[id] ??= { agent: id, state: "working", text: "Working" };
  drawChips();
  if ($("settings").open) drawSettings();
}

// ---- files ----
async function addFiles(files) {
  for (const f of files) {
    const r = new XMLHttpRequest(), line = el("p", "", `Sending ${f.name}`);
    $("toasts").append(line);
    await new Promise((done) => {
      r.open("POST", `${base}/api/upload?name=${encodeURIComponent(f.name)}`);
      r.setRequestHeader("X-Reel-Token", document.body.dataset.token);
      r.upload.onprogress = (p) => { line.textContent = p.loaded < p.total ? `Sending ${f.name}, ${Math.round((p.loaded / p.total) * 100)}%` : `Reading ${f.name}: picture, sound and words`; };
      r.onload = () => { line.remove(); if (r.status !== 200) toast(r.responseText, true); done(); };
      r.onerror = () => { line.remove(); toast(`${f.name} could not be sent`, true); done(); };
      r.send(f);
    });
  }
}
function dropping() {
  let depth = 0;
  const has = (e) => e.dataTransfer?.types.includes("Files");
  addEventListener("dragenter", (e) => { if (has(e)) { depth += 1; document.body.classList.add("dropping"); } });
  addEventListener("dragleave", (e) => { if (has(e) && (depth -= 1) <= 0) { depth = 0; document.body.classList.remove("dropping"); } });
  addEventListener("dragover", (e) => { if (has(e)) e.preventDefault(); });
  addEventListener("drop", (e) => { if (!has(e)) return; e.preventDefault(); depth = 0; document.body.classList.remove("dropping"); addFiles([...e.dataTransfer.files]); });
}

// ---- recording the editor ----
let recorder = null;
async function record() {
  if (recorder) { recorder.stop(); return; }
  if (!navigator.mediaDevices?.getDisplayMedia) { toast("This browser cannot record a tab. Open the editor in Chrome.", true); return; }
  let stream;
  try { stream = await navigator.mediaDevices.getDisplayMedia({ video: { frameRate: 60 }, audio: true, preferCurrentTab: true, selfBrowserSurface: "include" }); } catch { return; }
  const type = ["video/mp4;codecs=avc1,mp4a.40.2", "video/webm;codecs=vp9,opus", "video/webm"].find((t) => MediaRecorder.isTypeSupported(t)), parts = [];
  recorder = new MediaRecorder(stream, { mimeType: type, videoBitsPerSecond: 24e6 });
  recorder.ondataavailable = (e) => { if (e.data.size) parts.push(e.data); };
  recorder.onstop = async () => {
    recorder = null;
    stream.getTracks().forEach((t) => t.stop());
    $("record").setAttribute("aria-pressed", false); $("record").lastChild.textContent = "Record";
    const name = `screen-${new Date().toISOString().slice(0, 19).replace(/[T:]/g, "-")}.${type.includes("mp4") ? "mp4" : "webm"}`;
    try { await api(`/api/recording?name=${name}`, new Blob(parts, { type })); toast(`Saved renders/${name}`); emit("render", { state: "saved" }); } catch (e) { toast(e.message, true); }
  };
  stream.getVideoTracks()[0].onended = () => recorder?.stop();
  recorder.start(1000);
  $("record").setAttribute("aria-pressed", true); $("record").lastChild.textContent = "Stop recording";
}

export function start() {
  $("ask").onsubmit = send;
  $("note").onkeydown = (e) => { if (e.key === "Enter" && !e.shiftKey && !e.isComposing) send(e); };
  $("gear").onclick = openSettings;
  $("settings-close").onclick = () => $("settings").close();
  $("settings").onclick = (e) => { if (e.target === $("settings")) $("settings").close(); };
  $("layout-reset").onclick = () => { layout.reset(); toast("Panels are back to their first sizes."); };
  $("record").onclick = record;
  $("add").onclick = () => $("files").click();
  $("files").onchange = () => { const f = [...$("files").files]; $("files").value = ""; addFiles(f); };
  dropping();
  on("run", onRun);
  on("team", onTeam);
  on("synced", forecast);
  on("loaded", forecast);
  $("note").oninput = forecast;
  $("again-box").onchange = forecast;
  $("fresh").onclick = async () => { const b = $("fresh"); b.disabled = true; b.textContent = "Asking…"; await quiet(look(true)); b.disabled = false; b.textContent = "Check for new models"; };
  on("login", (m) => { signing.delete(m.agent); toast(m.ok ? `${SHORT[m.agent]} is signed in.` : `${SHORT[m.agent]} sign-in did not finish.`, !m.ok); quiet(look()); });
  on("job", (m) => { if (m.state !== "running") toast(m.text, m.state === "failed"); else say(m.text); });
  on("problem", (t) => { if (!document.body.classList.contains("lost")) toast(t, true); });
  quiet(look());
}
