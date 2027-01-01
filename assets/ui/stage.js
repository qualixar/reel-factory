// The film itself, in HyperFrames' own player. A new version loads behind the old one, then they swap.
import { store, on, emit, film, color, label, settled } from "/ui/store.js";

const screen = document.getElementById("screen"), tag = document.getElementById("tag");
const playButton = document.getElementById("play"), clock = document.getElementById("clock");
const $ = (id) => document.getElementById(id);
const sound = (() => { try { return { volume: 1, muted: false, ...JSON.parse(localStorage.getItem("sound")) }; } catch { return { volume: 1, muted: false }; } })();
let loop = false, speed = 1;
let front = null, loading = null, again = false, timer = 0, tagTimer = 0;

const fmt = (t) => `${Math.floor(t / 60)}:${(t % 60).toFixed(1).padStart(4, "0")}`;
function setTime(t) { store.time = t; clock.textContent = `${fmt(t)} / ${fmt(store.duration)}`; emit("time", t); }

export function seek(t) {
  const at = Math.max(0, Math.min(t, Math.max(0, store.duration - 0.04)));
  front?.seek(at);
  setTime(at);
}
export function play(yes = !store.playing) {
  if (!front) return;
  if (yes && store.time >= store.duration - 0.1) seek(0);
  store.playing = yes;
  yes ? front.play() : front.pause();
  playButton.textContent = yes ? "Pause" : "Play";
  playButton.setAttribute("aria-label", playButton.textContent);
}

function hear(p) { if (p) { p.volume = sound.volume; p.muted = sound.muted; p.playbackRate = speed; } }
function drawSound() {
  $("volume").value = sound.muted ? 0 : sound.volume;
  $("mute").setAttribute("aria-pressed", sound.muted);
  $("mute").setAttribute("aria-label", sound.muted ? "Turn sound on" : "Mute");
  hear(front);
  try { localStorage.setItem("sound", JSON.stringify(sound)); } catch { /* private window */ }
}
export function mute() { sound.muted = !sound.muted; if (!sound.muted && sound.volume === 0) sound.volume = 0.6; drawSound(); }

function swap(next) {
  const old = front, { time, playing } = store;
  front = next;
  hear(next);
  const place = () => { if (front === next && !store.playing) next.seek(Math.min(store.time, Math.max(0, store.duration - 0.04))); };
  next.seek(Math.min(time, Math.max(0, store.duration - 0.04)));
  next.addEventListener("timeupdate", () => { if (front === next && store.playing) setTime(next.currentTime); });
  next.addEventListener("ended", () => { if (front !== next) return; if (loop) { seek(0); next.play(); } else play(false); });
  // The old picture stays until the new one has drawn: two frames, or longer for a 3D set, which ignores a seek while it gets ready.
  const big = Object.values(store.clips).some((c) => ["factory", "billboard", "worlds"].includes(c.fx));
  const drawn = big ? new Promise((r) => { setTimeout(place, 350); setTimeout(() => { place(); setTimeout(r, 120); }, 900); setTimeout(place, 1600); }) : new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
  drawn.then(() => {
    next.classList.add("on");
    document.getElementById("empty").hidden = true;
    if (playing) { old?.pause(); next.play(); }
    setTimeout(() => old?.remove(), 60);
    emit("shown");
  });
}

function refresh() {
  if (loading) { again = true; return; }
  if (!Object.keys(store.clips).length) return;
  again = false;
  const p = document.createElement("hyperframes-player");
  loading = p;
  p.setAttribute("width", store.project.width);
  p.setAttribute("height", store.project.height);
  p.setAttribute("assets-loading-ui", "none");
  p.setAttribute("disable-click-to-play", "");
  p.setAttribute("sandbox-origin", "opaque");
  let settled = false;
  const done = (ok) => {
    if (settled) return;
    settled = true;
    loading = null;
    ok ? swap(p) : p.remove();
    if (again) refresh();
  };
  p.addEventListener("ready", () => done(true));
  p.addEventListener("error", () => done(false));
  setTimeout(() => done(false), 12000);
  p.setAttribute("src", film(`index.html?v=${store.events.length}-${Date.now()}`));
  screen.append(p);
}

function follow(e) {
  const clip = store.clips[e.op.id];
  if (!clip || (e.op.do === "set" && clip.dur > store.duration / 2)) return;
  tag.textContent = `${label(e.agent)}: ${/^(?:factory|billboard|worlds)-(.+)/.exec(clip.fx || "")?.[1] || (clip.text || "").replaceAll("|", " ") || (clip.fx === "custom" ? clip.id : clip.fx) || clip.src}`;
  tag.style.setProperty("--c", color(e.agent));
  tag.classList.add("on");
  clearTimeout(tagTimer);
  tagTimer = setTimeout(() => tag.classList.remove("on"), 1600);
  if (!store.playing && clip.track !== "sound") seek(clip.start + Math.min(0.9, clip.dur * 0.6));
}

/** The agents are done: play the reel from the start. */
async function premiere() {
  await settled();
  for (let i = 0; i < 40 && loading; i += 1) await new Promise((r) => setTimeout(r, 150));
  await new Promise((r) => setTimeout(r, 1200));
  if (!store.playing && Object.keys(store.clips).length) { seek(0); play(true); }
}

export async function start() {
  const s = document.createElement("script");
  s.src = film("_hf/hyperframes-player.global.js");
  const ready = new Promise((ok, no) => { s.onload = ok; s.onerror = () => no(new Error("the HyperFrames player did not load")); });
  document.head.append(s);
  await ready;
  on("film", () => { clearTimeout(timer); timer = setTimeout(refresh, 90); });
  on("edit", follow);
  on("finished", premiere);
  on("synced", () => setTime(store.time));
  on("loaded", () => { if (!store.replaying) refresh(); setTime(Math.min(store.time, store.duration)); });
  playButton.onclick = () => play();
  $("to-start").onclick = () => seek(0);
  $("mute").onclick = mute;
  $("volume").oninput = () => { sound.volume = Number($("volume").value); sound.muted = sound.volume === 0; drawSound(); };
  $("loop").onclick = () => { loop = !loop; $("loop").setAttribute("aria-pressed", loop); };
  $("speed").onchange = () => { speed = Number($("speed").value); hear(front); };
  $("full").onclick = () => (document.fullscreenElement ? document.exitFullscreen() : document.getElementById("stage").requestFullscreen());
  drawSound();
}
