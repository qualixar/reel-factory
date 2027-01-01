// The first page: your reels, what is open, and what it costs this computer.
const $ = (id) => document.getElementById(id), token = document.body.dataset.token;
const el = (tag, cls, text) => Object.assign(document.createElement(tag), { className: cls || "", textContent: text ?? "" });
const NAMES = { claude: "Claude", codex: "Codex", antigravity: "Antigravity" };
let gone = false;

async function api(path, body) {
  const r = await fetch(path, { method: body === undefined ? "GET" : "POST", headers: { "X-Reel-Token": token }, body });
  const text = await r.text();
  if (!r.ok) throw new Error(text);
  return JSON.parse(text);
}
const say = (t) => { $("note").textContent = t; };
const ago = (ms) => { const m = Math.round((Date.now() - ms) / 60000); return m < 1 ? "just now" : m < 60 ? `${m} min ago` : m < 1440 ? `${Math.round(m / 60)} h ago` : new Date(ms).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" }); };

function row(p) {
  const li = el("li"), a = el("a"), status = p.working.length ? `${p.working.map((w) => NAMES[w] || w).join(", ")} working` : p.viewers ? "Open in a tab" : p.open ? "Open" : "";
  a.href = `/p/${p.id}/`;
  a.append(el("strong", "", p.title || p.id), el("small", "", p.dir));
  li.append(a, el("span", p.working.length ? "on busy" : p.open ? "on" : "", status), el("time", "", ago(p.opened)));
  if (p.open) { const b = el("button", "", "Close"); b.onclick = () => api(`/api/close?id=${encodeURIComponent(p.id)}`, "").then(draw, (e) => say(e.message)); li.append(b); }
  return li;
}

async function draw() {
  if (gone) return;
  try {
    const h = await api("/api/home"), open = h.projects.filter((p) => p.open).length;
    $("list").replaceChildren(...h.projects.map(row));
    $("reels-folder").textContent = h.folder; $("version").textContent = `Version ${h.version}`; $("welcome").hidden = h.welcomed;
    if (!h.projects.length) $("list").append(el("li", "none", "Your reels will be listed here."));
    $("health").textContent = `${h.memory} MB of memory, ${open} open. A reel nobody is using closes after ${h.projectRest} minutes, and Reel Factory quits after ${h.appRest}. Your edits are always saved.`;
  } catch { say("Reel Factory is closed. Open it from your Applications folder, or type reel, and this page comes back."); }
}

$("new").onsubmit = async (e) => {
  e.preventDefault();
  try { location.href = (await api("/api/projects", JSON.stringify({ title: $("name").value }))).path; } catch (err) { say(err.message); }
};
$("change").onclick = async () => {
  try {
    const h = await api("/api/home"), dir = h.picker ? "" : prompt("The folder for new reels", h.folder);
    if (dir === null) return;
    say(h.picker ? "Choose a folder in the window that opened." : ""); $("change").disabled = true;
    const r = await api("/api/folder", JSON.stringify({ dir })); $("reels-folder").textContent = r.folder; say(`New reels will go in ${r.folder}. The ones you have stay where they are.`);
  } catch (err) { say(err.message); } finally { $("change").disabled = false; }
};
$("later").onclick = async () => { await api("/api/welcomed", "").catch(() => {}); $("welcome").hidden = true; $("name").focus(); };
$("quit").onclick = async () => { await api("/api/quit", "").catch(() => {}); gone = true; $("list").replaceChildren(); $("health").textContent = ""; $("quit").hidden = true; say("Reel Factory has quit. Nothing is left running. Open it again from your Applications folder, or type reel."); };
draw();
// Only while this page is being looked at, so a forgotten tab does not keep the app awake.
setInterval(() => { if (!document.hidden) draw(); }, 4000);
