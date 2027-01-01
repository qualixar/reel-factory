// The worlds: the speaker's own face, rebuilt in a new world on almost every phrase, with the agents' cursors as the hands.
// One beat clip is one world. Each lasts until the next one starts. Colours are screen colours all the way through.
import * as THREE from "three";
import { clamp, ease, flow, font, mix, out, pulse, rand, step } from "./kit.js";
import { ready, videoMap } from "./shared.js";
import { makeMac, SCREEN } from "./mac.js";

const W = 9, H = 16, FOV = 30, FAR = H / 2 / Math.tan((FOV * Math.PI) / 360), TAU = Math.PI * 2;
const INK = "#0b0c12", PAPER = "#f1eadb", RED = "#ff2f18", BLUE = "#2148ff", GOLD = "#ffc21a";
const HANDS = [["Claude", "#ff8a5c"], ["Codex", "#dcd8ff"], ["Antigravity", "#5b9dff"]];
const rgb = (hex) => { const n = parseInt(hex.slice(1), 16); return new THREE.Vector3(((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255); };
const glsl = (hex) => { const c = rgb(hex); return `vec3(${c.x.toFixed(4)},${c.y.toFixed(4)},${c.z.toFixed(4)})`; };

const GL = `precision highp float;
uniform sampler2D room, self, depth; uniform vec4 shot, person; uniform vec3 view; uniform float deep;
vec2 src(vec2 p){ return view.xy + (p - .5) * view.z; }
vec2 inMe(vec2 f){ return (f - person.xy) / person.zw; }
float inside(vec2 u){ vec2 s = step(vec2(.002), u) * step(u, vec2(.998)); return s.x * s.y; }
vec4 me(vec2 f){ vec2 u = inMe(f); return texture2D(self, vec2(u.x, 1. - u.y)) * inside(u); }
vec3 rm(vec2 f){ vec2 u = clamp((f - shot.xy) / shot.zw, .002, .998); return texture2D(room, vec2(u.x, 1. - u.y)).rgb; }
float lum(vec3 c){ return dot(c, vec3(.3, .59, .11)); }
float dep(vec2 f){ vec2 u = inMe(f); float d = texture2D(depth, vec2(u.x, 1. - u.y)).r * inside(u); vec4 m = me(f); return mix(m.a * (.45 + .5 * lum(m.rgb)), d, deep); }
float hash(vec2 p){ p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float vn(vec2 p){ vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f); return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y); }
vec3 punch(vec3 c){ return clamp((c - .5) * 1.14 + .52, 0., 1.); }
float dots(vec2 p, float n, float a, float v){ float s = sin(a), c = cos(a); vec2 q = mat2(c, -s, s, c) * (p * vec2(${W}., ${H}.)) * n; float r = length(fract(q) - .5); return smoothstep(.06, -.06, r - sqrt(1. - clamp(v, 0., 1.)) * .66); }
float bars(vec2 p, float n, float v){ float q = p.x * ${W}. * n + sin(p.y * 40.) * .35 + v * 1.6; return smoothstep(.12, -.12, abs(fract(q) - .5) - (1. - v) * .52); }
`;
/** The speaker as a print. Every world that needs a look picks one of these. */
const PRINT = `vec3 print(vec2 p, vec4 m, float kind, vec3 paper, vec3 ink, vec3 spot){ float v = clamp((lum(m.rgb) - .5) * 1.5 + .56, 0., 1.);
  if (kind < .5) return punch(m.rgb);
  if (kind < 1.5) return mix(paper, ink, dots(p, 7.5, .5, v));
  if (kind < 2.5) return mix(paper, ink, bars(p, 5.5, v));
  if (kind < 3.5) return mix(ink, paper, smoothstep(.12, .82, v));
  return v < .3 ? ink : v < .55 ? spot : v < .78 ? mix(spot, paper, .62) : paper; }
`;

const pane = new THREE.PlaneGeometry(2, 2);
function flat(fragment, uniforms) {
  const scene = new THREE.Scene(), mat = new THREE.ShaderMaterial({ depthTest: false, depthWrite: false, uniforms, vertexShader: "varying vec2 p; void main(){ p = vec2(uv.x, 1. - uv.y); gl_Position = vec4(position.xy, 0., 1.); }", fragmentShader: fragment });
  const mesh = new THREE.Mesh(pane, mat); mesh.frustumCulled = false; scene.add(mesh);
  return { scene, u: uniforms };
}
/** A picture drawn in code, kept in screen colours. Drawn again once the fonts are in. */
const drawings = [];
function art(w, h, paint) {
  const c = Object.assign(document.createElement("canvas"), { width: w, height: h }), g = c.getContext("2d"), t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.NoColorSpace; t.anisotropy = 8;
  const go = () => { g.reset(); paint(g, w, h); t.needsUpdate = true; };
  go(); drawings.push(go); return t;
}
/** One line of type, as large as its box. */
const type = (text, family, w = 1800, h = 620, weight = 400) => art(w, h, (g) => { g.font = font(h * 0.96, weight, family); const s = Math.min(1.25, (w * 0.97) / g.measureText(text).width); g.textAlign = "center"; g.textBaseline = "middle"; g.fillStyle = "#fff"; g.translate(w / 2, h * 0.53); g.scale(s, Math.min(1, s)); g.fillText(text, 0, 0); });

/** Cut a rectangle by lines. Each piece knows on which side of every line it lies. */
function cutUp(lines) {
  let pieces = [{ at: [[-W / 2, -H / 2], [W / 2, -H / 2], [W / 2, H / 2], [-W / 2, H / 2]], side: [] }];
  for (const [x, y, a] of lines) {
    const n = [Math.cos(a), Math.sin(a)], far = (p) => (p[0] - x) * n[0] + (p[1] - y) * n[1], next = [];
    for (const piece of pieces) for (const s of [1, -1]) {
      const poly = [];
      piece.at.forEach((p, i) => { const q = piece.at[(i + 1) % piece.at.length], d = far(p) * s, e = far(q) * s; if (d >= 0) poly.push(p); if (d * e < 0) { const k = d / (d - e); poly.push([mix(p[0], q[0], k), mix(p[1], q[1], k)]); } });
      if (poly.length > 2) next.push({ at: poly, side: [...piece.side, s] });
    }
    pieces = next;
  }
  return pieces.map((p) => { const c = [0, 1].map((i) => p.at.reduce((s, q) => s + q[i], 0) / p.at.length); return { ...p, c }; });
}

export function worlds({ canvas, beats, cuts, screens = [], dur, brand }) {
  THREE.ColorManagement.enabled = false;
  const PX = canvas.width, PY = canvas.height, best = window.top === window;
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: false, preserveDrawingBuffer: true, powerPreference: "high-performance" });
  renderer.setPixelRatio(1); renderer.setSize(PX, PY, false); renderer.toneMapping = THREE.NoToneMapping; renderer.outputColorSpace = THREE.LinearSRGBColorSpace; renderer.autoClear = true;
  const blank = art(4, 4, (g) => { g.fillStyle = "#10121a"; g.fillRect(0, 0, 4, 4); });

  // ---- the speaker ----
  const me = { room: { value: blank }, self: { value: blank }, depth: { value: blank }, shot: { value: new THREE.Vector4(0, 0, 1, 1) }, person: { value: new THREE.Vector4(0, 0, 1, 1) }, deep: { value: 0 } };
  for (const c of cuts) {
    c.map = videoMap(c.video); c.me = c.cut ? videoMap(c.cut) : null; c.far = c.deep ? videoMap(c.deep) : null;
    for (const m of [c.map, c.me, c.far]) if (m) m.colorSpace = THREE.NoColorSpace;
    const f = c.faces?.length ? c.faces : [[0, 0.45, 0.45, 0.1, 0.2]], mid = (i, j) => f.reduce((s, x) => s + x[i] + x[j] / 2, 0) / f.length;
    c.fx = c.shot.x + mid(1, 3) * c.shot.w; c.fy = c.shot.y + mid(2, 4) * c.shot.h;
  }
  const lastCut = cuts.length ? cuts.at(-1).at + cuts.at(-1).len : 0;
  let cut = cuts[0];
  function useCut(t) {
    cut = cuts.find((x) => t >= x.at && t < x.at + x.len) || (t < cuts[0].at ? cuts[0] : cuts.at(-1));
    for (const [el, map] of [[cut.video, cut.map], [cut.cut, cut.me], [cut.deep, cut.far]]) if (el && map && ready(el)) map.needsUpdate = true;
    me.room.value = cut.map; me.self.value = cut.me || cut.map; me.depth.value = cut.far || blank; me.deep.value = cut.far ? 1 : 0;
    me.shot.value.set(cut.shot.x, cut.shot.y, cut.shot.w, cut.shot.h); me.person.value.set(cut.person.x, cut.person.y, cut.person.w, cut.person.h);
  }
  /** How much of the shot fills the frame: 1 is as filmed, less is closer. Always on the face. */
  const look = (s, up = 0) => new THREE.Vector3(cut.fx, cut.fy + up * s, s);
  const own = (more = {}) => ({ ...me, view: { value: new THREE.Vector3(0.5, 0.5, 1) }, ...more });

  // ---- recordings ----
  const shows = new Map(screens.map((el) => { const m = videoMap(el); m.colorSpace = THREE.NoColorSpace; return [el.id, { el, map: m }]; }));
  const play = (b) => { const s = shows.get(`${b?.id}-screen`); if (s && ready(s.el)) s.map.needsUpdate = true; return s?.map || blank; };

  const eye = () => new THREE.PerspectiveCamera(FOV, PX / PY, 0.1, 900);
  const head3 = (cam, yaw, pitch, far, x = 0, y = 0, roll = 0) => { cam.position.set(x + Math.sin(yaw) * Math.cos(pitch) * far, y + Math.sin(pitch) * far, Math.cos(yaw) * Math.cos(pitch) * far); cam.up.set(Math.sin(roll), Math.cos(roll), 0); cam.lookAt(x, y, 0); };
  const paint = (hex) => { renderer.setClearColor(hex, 1); };

  // ---- 1. bricks: the face as a wall of clips, that turns over into the real thing ----
  const bricks = (() => {
    const scene = new THREE.Scene(), cam = eye(), rows = 104, u = own({ open: { value: 0 }, relief: { value: 5.2 }, t: { value: 0 } }), cell = [], seed = [];
    for (let r = 0; r < rows; r += 1) { let x = -0.06 - rand(r) * 0.04, i = 0; while (x < 1.06) { const w = (1 + Math.floor(rand(r, 3 + i) ** 1.7 * 3.2)) * 0.0135; cell.push(x, r / rows, w, 1 / rows); seed.push(rand(r * 61 + i, 7)); x += w; i += 1; } }
    const geo = new THREE.InstancedBufferGeometry().copy(new THREE.BoxGeometry(1, 1, 1)); geo.instanceCount = seed.length;
    geo.setAttribute("cell", new THREE.InstancedBufferAttribute(new Float32Array(cell), 4)); geo.setAttribute("seed", new THREE.InstancedBufferAttribute(new Float32Array(seed), 1));
    const mesh = new THREE.Mesh(geo, new THREE.ShaderMaterial({ uniforms: u, vertexShader: `${GL} attribute vec4 cell; attribute float seed; uniform float open, relief, t; varying vec3 n, ln, tone; varying vec2 p;
      vec3 pick(float v){ return v < .11 ? ${glsl("#18246e")} : v < .2 ? ${glsl(BLUE)} : v < .33 ? ${glsl("#8a1fd0")} : v < .46 ? ${glsl(RED)} : v < .575 ? ${glsl("#ff8a1a")} : v < .69 ? ${glsl(GOLD)} : ${glsl(PAPER)}; }
      void main(){ vec2 c = cell.xy + cell.zw * .5, f = src(c); vec4 m = me(f); float on = step(.45, m.a), d = dep(f), far = length((c - vec2(.5, .42)) * vec2(1., 1.78));
        float k = smoothstep(0., 1., (open * 1.5 - far * .8 - seed * .14) * 2.6), a = k * 3.14159265, s = sin(a), co = cos(a), gap = .055 * (1. - k);
        vec3 q = position * vec3(cell.z * ${W}. - gap, cell.w * ${H}. - gap, .5); q = vec3(q.x, q.y * co - q.z * s, q.y * s + q.z * co); ln = normal; n = vec3(normal.x, normal.y * co - normal.z * s, normal.y * s + normal.z * co);
        float v = clamp((lum(m.rgb) - .48) * 1.18 + .5, 0., 1.); vec2 e = vec2(.012, 0.) * view.z; vec3 sh = normalize(vec3((dep(f - e) - dep(f + e)) * 7., (dep(f + e.yx * .6) - dep(f - e.yx * .6)) * 7., 1.)); float lit = .55 + .62 * max(0., dot(sh, normalize(vec3(-.55, .5, .75)))); tone = on > .5 ? pick(v) * lit + .16 * pow(max(0., sh.x), 2.) * vec3(.4, .6, 1.) : mix(${glsl("#0d0f18")}, ${glsl("#1b2140")}, step(.8, seed) * .9);
        vec3 w = vec3((c.x - .5) * ${W}., (.5 - c.y) * ${H}., 0.) + q; w.z += (on * (d * relief + seed * .35) - (1. - on) * (.4 + seed * .8) + s * 1.6) * (1. - k * k) + .12 * sin(t * 5. + seed * 40.) * (1. - k) * on;
        p = vec2(.5 + w.x / ${W}., .5 - w.y / ${H}.); gl_Position = projectionMatrix * modelViewMatrix * vec4(w, 1.); }`,
      fragmentShader: `${GL} varying vec3 n, ln, tone; varying vec2 p; void main(){ if (ln.z < -.5) { gl_FragColor = vec4(punch(rm(src(p))), 1.); return; } float l = .5 + .5 * max(0., dot(normalize(n), normalize(vec3(-.45, .55, .8)))); gl_FragColor = vec4(tone * (abs(ln.z) > .5 ? l * 1.06 : l * .62), 1.); }` }));
    mesh.frustumCulled = false; scene.add(mesh);
    return { draw(t, b) {
      const back = b.name === "end", k = (t - b.at) / b.len, open = back ? 1 - step(k, 0, 0.3) : b.p?.stay ? 0 : step(k, 0.3, 0.86);
      u.open.value = open * 1.6; u.t.value = t; u.view.value.copy(back ? look(mix(0.66, 1.04, step(k, 0.05, 0.5)), mix(0.04, 0.215, step(k, 0.05, 0.5))) : look(0.66, 0.04));
      const turn = back ? step(k, 0.05, 1) : 1 - ease(clamp(k / 0.72)), push = back ? 0 : (1 - out(k / 0.3)) * 9;
      head3(cam, turn * 0.5 + Math.sin(t * 2.3) * 0.02, -0.08 * turn, FAR + turn * 4.2 - push * 0.45, turn * -2.0, turn * 0.3, turn * 0.05); paint("#0d1024"); return [scene, cam];
    } };
  })();

  // ---- 2. razor: three agents cut him, and the pieces turn over ----
  const slabs = (() => {
    const LINES = [[0, 2.6, 1.32], [0.3, -1.9, 1.86], [-0.4, 0.5, 0.28]], scene = new THREE.Scene(), cam = eye(), group = new THREE.Group(), flash = [];
    scene.add(group);
    const back = flat(`${GL} varying vec2 p; uniform float t; void main(){ vec2 q = p * vec2(${W}., ${H}.); vec3 c = mix(${glsl(BLUE)}, ${glsl("#1531c4")}, p.y); vec2 g = abs(fract(q * .5 + vec2(t * .5, 0.)) - .5); c = mix(c, c * 1.35, smoothstep(.485, .5, max(g.x, g.y))); gl_FragColor = vec4(c + (hash(p * 900.) - .5) * .03, 1.); }`, own({ t: { value: 0 } }));
    const pieces = cutUp(LINES).map((p, i) => {
      const s = new THREE.Shape(p.at.map((q) => new THREE.Vector2(q[0] - p.c[0], q[1] - p.c[1]))), u = own({ c: { value: new THREE.Vector2(...p.c) }, kind: { value: (i % 4) + 1 }, side: { value: rgb(HANDS[i % 3][1]) }, paper: { value: rgb([PAPER, GOLD, PAPER, GOLD][i % 4]) }, ink: { value: rgb([INK, INK, RED, BLUE][i % 4]) } });
      const m = new THREE.Mesh(new THREE.ExtrudeGeometry(s, { depth: 0.9, bevelEnabled: false }).translate(0, 0, -0.45), new THREE.ShaderMaterial({ uniforms: u, vertexShader: "uniform vec2 c; varying vec2 p; varying vec3 ln, wn; void main(){ p = vec2(.5 + (position.x + c.x) / 9., .5 - (position.y + c.y) / 16.); ln = normal; wn = mat3(modelMatrix) * normal; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }",
        fragmentShader: `${GL}${PRINT} uniform float kind; uniform vec3 side, paper, ink; varying vec2 p; varying vec3 ln, wn; void main(){ vec3 c; float l = .62 + .42 * max(0., dot(normalize(wn), normalize(vec3(-.4, .5, .8)))); if (ln.z > .5) c = punch(rm(src(p))); else if (ln.z < -.5) { vec2 f = src(p); vec4 m = me(f); c = mix(paper, print(p, m, kind, paper, ink, ${glsl(RED)}), m.a); } else c = side * l * .95; gl_FragColor = vec4(c * (abs(ln.z) > .5 ? min(1.04, l + .02) : 1.), 1.); }` }));
      group.add(m); return { ...p, m, u, i };
    });
    for (let i = 0; i < 3; i += 1) { const m = new THREE.Mesh(new THREE.PlaneGeometry(26, 0.16), new THREE.MeshBasicMaterial({ color: HANDS[i][1], transparent: true, depthTest: false })); m.renderOrder = 9; scene.add(m); flash.push(m); }
    return { LINES, draw(t, b) {
      const k = (t - b.at) / b.len, when = [0.03, 0.2, 0.37], shut = step(k, 0.8, 0.98);
      back.u.t.value = t;
      for (const p of pieces) {
        p.u.view.value.copy(look(0.66, 0.04)); let x = p.c[0], y = p.c[1], z = 0;
        LINES.forEach(([, , a], i) => { const g = out((k - when[i] - 0.03) / 0.16) * 0.62 * (1 - shut); x += Math.cos(a) * p.side[i] * g; y += Math.sin(a) * p.side[i] * g; z += p.side[i] * (i - 1) * 0.5 * g; });
        const spin = ease((k - 0.44 - (p.i % 4) * 0.035) / 0.24) * 0.5 + ease((k - 0.68 - (p.i % 3) * 0.02) / 0.2) * 0.5;
        p.m.position.set(x, y, z + Math.sin(spin * Math.PI) * 2.2); p.m.rotation.set((1 - shut) * 0.1 * p.side[0] * out((k - 0.1) / 0.3), spin * TAU, (1 - shut) * 0.05 * p.side[1] * out((k - 0.2) / 0.3));
      }
      flash.forEach((m, i) => { const [x, y, a] = LINES[i], q = (k - when[i]) / 0.11, h = clamp(q), fade = 1 - clamp((q - 1) / 0.9); m.visible = q > 0 && fade > 0; m.rotation.z = a + Math.PI / 2; m.position.set(x, y, 2); m.scale.set(h, 1 + 2 * fade, 1); m.material.opacity = fade; });
      head3(cam, mix(0.0, -0.34, step(k, 0.12, 0.5)) + 0.5 * step(k, 0.5, 0.92) - 0.16 * step(k, 0.9, 1), 0.06 * pulse(k, 0.1, 0.95, 0.3), FAR + 3.4 * step(k, 0.05, 0.42) * (1 - step(k, 0.76, 1)));
      paint(BLUE); return [scene, cam, back.scene];
    } };
  })();

  // ---- 3. sun: a wall of posters, one print after another ----
  const sun = (() => {
    const words = new Map(), LOOKS = [[PAPER, RED, INK, 1, 0], [GOLD, PAPER, BLUE, 3, 1], [INK, GOLD, PAPER, 2, 0], [RED, INK, PAPER, 1, 1], [BLUE, GOLD, PAPER, 4, 0], [PAPER, GOLD, INK, 2, 1]];
    const u = own({ t: { value: 0 }, rise: { value: 0 }, kind: { value: 1 }, paper: { value: rgb(PAPER) }, spot: { value: rgb(RED) }, ink: { value: rgb(INK) }, top: { value: blank }, low: { value: blank }, hitA: { value: 0 }, hitB: { value: 0 }, grow: { value: 1 } });
    const f = flat(`${GL}${PRINT} varying vec2 p; uniform float t, rise, kind, hitA, hitB, grow; uniform vec3 paper, spot, ink; uniform sampler2D top, low;
      float word(sampler2D s, vec2 q, vec2 c, vec2 size){ vec2 u = (q - c) / size + .5; return texture2D(s, vec2(u.x, 1. - u.y)).a * inside(u); }
      void main(){ vec2 q = (p - .5) / grow + .5, a = (q - vec2(.5, .44)) * vec2(1., ${(H / W).toFixed(4)}); float ang = atan(a.y, a.x), r = length(a), ray = smoothstep(.47, .5, abs(fract(ang / ${TAU.toFixed(5)} * 18. + t * .22) - .5) * 2.);
        ray = step(.5, fract(ang / ${TAU.toFixed(5)} * 18. + t * .5)); vec3 c = mix(paper, mix(paper, spot, .3), ray * step(.0, r) * rise);
        float disc = smoothstep(.004, -.004, r - .40 * rise); c = mix(c, spot, disc);
        float w = word(top, q + vec2(0., (1. - hitA) * .3), vec2(.5, .165), vec2(.86, .235)); float ws = word(top, q + vec2(-.012, -.007), vec2(.5, .165), vec2(.86, .235)); c = mix(c, mix(ink, spot, .55), ws * hitA * .8); c = mix(c, ink, w * hitA);
        vec2 s = src(q); vec4 m = me(s); float s1 = me(s + vec2(-.020, -.004) * view.z).a, s2 = me(s + vec2(-.040, -.008) * view.z).a; c = mix(c, ink, s2 * rise); c = mix(c, spot, s1 * rise * .999 * step(.5, rise)); float edge = smoothstep(.1, .6, max(max(me(s + vec2(.006, 0.) * view.z).a, me(s - vec2(.006, 0.) * view.z).a), max(me(s + vec2(0., .0035) * view.z).a, me(s - vec2(0., .0035) * view.z).a))); c = mix(c, ${glsl("#fffaf0")}, edge * rise);
        vec3 pr = print(q, m, kind, mix(paper, vec3(1.), .5), ink, spot); pr = mix(punch(m.rgb) * vec3(.16, .2, .42), pr, rise); c = mix(c, pr, smoothstep(.35, .65, m.a));
        float z = word(low, q - vec2(0., (1. - hitB) * .3), vec2(.5, .835), vec2(.84, .2)); float zs = word(low, q + vec2(-.014, -.009), vec2(.5, .835), vec2(.84, .2)); c = mix(c, ink, zs * hitB); c = mix(c, mix(${glsl("#fffaf0")}, spot, step(.5, lum(paper))), z * hitB);
        float fibre = vn(p * vec2(420., 760.)) * .5 + hash(p * 1400.) * .5; c *= .93 + .11 * fibre; gl_FragColor = vec4(c, 1.); }`, u);
    return { draw(t, b) {
      const text = (b.text || "DAYLIGHT").trim().replace(/\s+/g, " ").toUpperCase(), half = text.includes(" ") ? text.indexOf(" ") : Math.ceil(text.length / 2) - (text === "DAYLIGHT" ? 1 : 0), k = (t - b.at) / b.len, swap = Math.max(0, Math.floor((t - b.at - b.len * 0.52) / 0.095)), look0 = LOOKS[(swap + Math.round(b.at * 2)) % LOOKS.length];
      for (const fam of ["Anton", "Instrument Serif"]) if (!words.has(fam + text)) words.set(fam + text, [type(text.slice(0, half).trim(), fam), type(text.slice(half).trim(), fam)]);
      const [a, c] = words.get((look0[4] ? "Instrument Serif" : "Anton") + text);
      u.t.value = t; u.rise.value = out((k - 0.24) / 0.1); u.top.value = a; u.low.value = c; u.hitA.value = out((k - 0.27) / 0.08); u.hitB.value = out((k - 0.37) / 0.08); u.kind.value = look0[3]; u.paper.value.copy(k < 0.24 ? rgb("#101a5c") : rgb(look0[0])); u.spot.value.copy(rgb(look0[1])); u.ink.value.copy(rgb(look0[2]));
      u.grow.value = 1 + 0.1 * k + 0.05 * pulse(k, 0.24, 0.42, 0.02, 0.12) + 1.6 * ease((k - 0.93) / 0.1); u.view.value.copy(look(0.74, -0.085)); return [f.scene, null];
    } };
  })();

  // ---- 4. dots: the real shape of his head, as light ----
  const dust = (() => {
    const scene = new THREE.Scene(), cam = eye(), COL = best ? 250 : 170, ROW = Math.round(COL * 1.5), at = new Float32Array(COL * ROW * 3), u = own({ burst: { value: 1 }, t: { value: 0 }, px: { value: PY }, real: { value: 0 }, sink: { value: 0 } });
    for (let i = 0; i < COL * ROW; i += 1) { at[i * 3] = ((i % COL) + rand(i, 1) * 0.8) / COL; at[i * 3 + 1] = (Math.floor(i / COL) + rand(i, 2) * 0.8) / ROW; at[i * 3 + 2] = rand(i, 5); }
    const geo = new THREE.BufferGeometry(); geo.setAttribute("position", new THREE.BufferAttribute(at, 3));
    const pts = new THREE.Points(geo, new THREE.ShaderMaterial({ transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, uniforms: u, vertexShader: `${GL} uniform float burst, t, px, real, sink; varying vec4 c; void main(){ vec2 p = vec2(mix(-.25, 1.25, position.x), mix(-.1, 1.1, position.y)), f = src(p); vec4 m = me(f); float on = step(.5, m.a), s = position.z, v = lum(m.rgb);
        vec3 w = vec3((p.x - .5) * ${W}., (.5 - p.y) * ${H}., (dep(f) - .55) * 9.); vec3 fly = (vec3(hash(vec2(s, p.x)), hash(vec2(p.y, s)), hash(vec2(p.x, p.y))) - .5) * vec3(26., 34., 46.); float b = burst * (.35 + .65 * s); w = mix(w, w * (1. + b) + fly, b); float an = b * 3. + t * .0; w.xz = mat2(cos(an), -sin(an), sin(an), cos(an)) * w.xz;
        w = mix(w, vec3(w.x * .06, w.y * .03 - 2., 0.), sink);
        vec4 e = modelViewMatrix * vec4(w, 1.); gl_Position = projectionMatrix * e; float heat = smoothstep(.55, .8, vn(p * 7. + t * .6)); vec3 cold = mix(vec3(.28, .46, 1.), vec3(.86, .93, 1.), v), hot = vec3(1., .42, .16); c = vec4(mix(mix(cold, hot, heat) * (.18 + 1.25 * v * v), m.rgb * .9, real), on * (.85 - .5 * b)); gl_PointSize = on * px * (.0022 + .0026 * v + .0012 * real) * ${FAR.toFixed(2)} / -e.z; }`,
      fragmentShader: "varying vec4 c; void main(){ float d = length(gl_PointCoord - .5); gl_FragColor = vec4(c.rgb * smoothstep(.5, .1, d) * c.a, 1.); }" }));
    pts.frustumCulled = false; scene.add(pts);
    const tails = HANDS.map(([, hex]) => { const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(60 * 3), 3)); g.setAttribute("color", new THREE.BufferAttribute(new Float32Array(60 * 3), 3)); const c = rgb(hex); for (let i = 0; i < 60; i += 1) { const k = (1 - i / 60) ** 2; g.attributes.color.setXYZ(i, c.x * k, c.y * k, c.z * k); } const l = new THREE.Points(g, new THREE.PointsMaterial({ size: 0.34, vertexColors: true, blending: THREE.AdditiveBlending, transparent: true, depthWrite: false })); l.frustumCulled = false; scene.add(l); return l; });
    return { draw(t, b) {
      const k = (t - b.at) / b.len; u.burst.value = (1 - out(k / 0.3)) + 0; u.t.value = t; u.real.value = step(k, 0.4, 0.55); u.sink.value = 0; u.view.value.copy(look(0.62, 0.03));
      tails.forEach((l, j) => { for (let i = 0; i < 60; i += 1) { const a = t * (3.1 + j * 0.5) + j * 2.1 - i * 0.022, r = 5.6 + j * 0.7; l.geometry.attributes.position.setXYZ(i, Math.cos(a) * r, Math.sin(a * 0.9 + j) * 3.6 + 1, Math.sin(a) * r); } l.geometry.attributes.position.needsUpdate = true; });
      head3(cam, mix(-0.95, 0.85, ease(k * 0.92 + 0.04)), 0.1 - 0.16 * k, FAR - 5.5 * pulse(k, 0.1, 0.9, 0.4), 0, 0.6); paint("#03040a"); return [scene, cam];
    } };
  })();

  // ---- 5. the Mac: where it all really happens. Also shows every recording. ----
  const desk = (() => {
    const scene = new THREE.Scene(), cam = eye(), mac = makeMac(blank), su = own({ map: { value: blank }, lit: { value: 1 }, mine: { value: 0 }, crop: { value: new THREE.Vector4(0, 0, 1, 1) } });
    mac.face.material = new THREE.ShaderMaterial({ uniforms: su, vertexShader: "varying vec2 p; void main(){ p = vec2(uv.x, 1. - uv.y); gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }", fragmentShader: `${GL} varying vec2 p; uniform sampler2D map; uniform float lit, mine; void main(){ vec3 c = texture2D(map, vec2(p.x, 1. - p.y)).rgb; c = pow(c, vec3(.88)) * 1.08; gl_FragColor = vec4(c * lit, 1.); }` });
    const floor = mac.group.children.find((m) => m.geometry?.parameters?.width === 400); floor.material = new THREE.ShaderMaterial({ uniforms: { c: { value: rgb(GOLD) } }, vertexShader: "varying vec3 w; void main(){ w = (modelMatrix * vec4(position, 1.)).xyz; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }", fragmentShader: "varying vec3 w; uniform vec3 c; void main(){ vec2 q = abs(w.xz - vec2(0., 2.5)) - vec2(20., 12.5); float d = length(max(q, 0.)) + min(max(q.x, q.y), 0.); gl_FragColor = vec4(c * (1. - .62 * exp(-max(d, 0.) * .22)), 1.); }" });
    scene.add(mac.group, new THREE.HemisphereLight(0xffffff, 0x9a7a50, 2.6)); mac.group.traverse((m) => { if (m.material?.roughness < 0.5 && m.material.clearcoat === undefined) m.material.roughness = 0.72; }); const key = new THREE.DirectionalLight(0xffd2a8, 2.2); key.position.set(-18, 30, 20); scene.add(key); const glow = new THREE.PointLight(0x6f8cff, 420, 60, 1.7); glow.position.set(0, 9, -2); scene.add(glow);
    const SY = 11.5, on = (x, y) => { const v = new THREE.Vector3((x - 0.5) * SCREEN.w, (0.5 - y) * SCREEN.h, 0.1); return mac.face.localToWorld(v); }, a = new THREE.Vector3(), up = new THREE.Vector3(), nrm = new THREE.Vector3();
    /** Look at a point of the screen from `far`, turned by yaw and pitch from straight on. */
    function aim(x, y, far, yaw, pitch, roll = 0) { scene.updateMatrixWorld(); a.copy(on(x, y)); nrm.set(Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)).applyAxisAngle(up.set(1, 0, 0), SCREEN.tilt); cam.position.copy(a).addScaledVector(nrm, far); cam.up.set(Math.sin(roll), Math.cos(roll), 0); cam.lookAt(a); }
    return { on, cam, draw(t, b, list) {
      const k = clamp((t - b.at) / b.len), num = (n, d) => (Number.isFinite(b.p?.[n]) ? b.p[n] : d); su.map.value = play(b); su.lit.value = 1; const set = b.name === "mac" ? GOLD : RED; floor.material.uniforms.c.value.copy(rgb(set)); paint(set);
      if (b.name === "mac") { const e = ease(k * 0.96); aim(mix(num("x", 0.39), 0.5, e), mix(num("y", 0.37), 0.74, e), mix(26, 128, ease(Math.min(1, k * 1.25)) ** 0.8), mix(0.12, -0.5, e), mix(0, 0.42, e), mix(0.2, -0.02, e)); }
      else if (b.name === "screen") { const e = out(k / 0.6); aim(mix(0.5, num("x", 0.5), e), mix(0.5, num("y", 0.5), e), mix(150, num("far", 34), e) - 16 * k, mix(0.95, 0.34, e) - 0.62 * k, mix(0.5, 0.1, e), mix(0.5, -0.05, e) + 0.05 * k); }
      return [scene, cam];
    } };
  })();

  // ---- a recording on a bright panel, thrown in, with a word as big as the frame ----
  const panel = (() => {
    const scene = new THREE.Scene(), cam = eye(), SETS = [[GOLD, INK], [BLUE, GOLD], [RED, INK], [PAPER, RED], [INK, GOLD]], PW = 8.3, PH = 8.9, u = { map: { value: blank }, crop: { value: new THREE.Vector4() }, edge: { value: rgb(INK) }, ph: { value: PH } };
    const big = new Map(), back = flat(`${GL}${PRINT} varying vec2 p; uniform vec3 c, d, ink, wc; uniform float t, who, kind, hit, rise; uniform sampler2D word; void main(){ vec2 a = (p - vec2(.5, .36)) * vec2(1., 1.7778); float r = step(.5, fract(atan(a.y, a.x) / ${TAU.toFixed(5)} * 16. + t * .35)); vec3 o = mix(c, mix(c, d, .16), r);
      if (who > .5) { vec2 q = (p - .5) / (1. + .05 * hit) + .5; float disc = smoothstep(.004, -.004, length((q - vec2(.5, .36)) * vec2(1., 1.7778)) - .40 * rise); o = mix(o, d, disc); vec2 w = (q - vec2(.5, .195 + (1. - rise) * .2)) / vec2(.94, .215) + .5; float g = texture2D(word, vec2(w.x, 1. - w.y)).a * inside(w); vec2 w2 = w + vec2(-.012, -.03); o = mix(o, mix(${glsl(INK)}, d, .35), texture2D(word, vec2(w2.x, 1. - w2.y)).a * inside(w2) * rise); o = mix(o, wc, g * rise);
        vec2 f = src(q + vec2(0., (1. - rise) * -.35)); vec4 m = me(f); float s1 = me(f + vec2(-.022, -.004) * view.z).a; o = mix(o, ink, s1); float e = max(max(me(f + vec2(.006, 0.) * view.z).a, me(f - vec2(.006, 0.) * view.z).a), me(f - vec2(0., .0035) * view.z).a); o = mix(o, ${glsl("#fffaf0")}, smoothstep(.1, .6, e)); o = mix(o, print(q, m, kind, mix(c, vec3(1.), .5), ink, d), smoothstep(.35, .65, m.a)); }
      gl_FragColor = vec4(o, 1.); }`, own({ c: { value: rgb(GOLD) }, d: { value: rgb(INK) }, ink: { value: rgb(INK) }, wc: { value: rgb(INK) }, t: { value: 0 }, who: { value: 0 }, kind: { value: 1 }, hit: { value: 0 }, rise: { value: 1 }, word: { value: blank } }));
    const box = new THREE.Mesh(new THREE.BoxGeometry(PW, PH, 0.55), new THREE.ShaderMaterial({ uniforms: u, vertexShader: "varying vec2 p; varying vec3 n; void main(){ p = vec2(uv.x, 1. - uv.y); n = normal; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }", fragmentShader: `precision highp float; varying vec2 p; varying vec3 n; uniform sampler2D map; uniform vec4 crop; uniform vec3 edge; uniform float ph; void main(){ vec2 e = min(p, 1. - p) * vec2(${PW}, ph); if (abs(n.z) < .5) { gl_FragColor = vec4(edge, 1.); return; } vec2 q = crop.xy + (p - .5) * crop.zw; vec3 c = texture2D(map, vec2(q.x, 1. - q.y)).rgb; c = pow(c, vec3(.78)) * 1.12; if (q.x < 0. || q.x > 1. || q.y < 0. || q.y > 1.) c = vec3(.03, .035, .05); if (ph > 7. && ph < 9.) c *= 1. - .78 * smoothstep(.55, .72, p.y); c = mix(edge, c, step(.09, min(e.x, e.y))); gl_FragColor = vec4(c, 1.); }` }));
    const shade = new THREE.Mesh(new THREE.PlaneGeometry(PW, PH), new THREE.MeshBasicMaterial({ color: "#000000", transparent: true, opacity: 0.3, depthWrite: false })); scene.add(shade, box);
    return { draw(t, b, all) {
      const s = t - b.at, k = s / b.len, i = all.filter((x) => x.name === "show").indexOf(b), num = (n, d) => (Number.isFinite(b.p?.[n]) ? b.p[n] : d), [bg, hot] = SETS[i % SETS.length], dir = i % 2 ? -1 : 1, e = out(s / 0.34), el = shows.get(`${b.id}-screen`)?.el, ratio = el ? (el.videoWidth || el.width) / (el.videoHeight || el.height) : 1.7;
      u.map.value = play(b); u.edge.value.copy(rgb(bg === INK ? PAPER : INK)); back.u.c.value.copy(rgb(bg)); back.u.d.value.copy(rgb(hot)); back.u.t.value = t;
      const snap = out((s - num("at", b.len * 0.42)) / 0.22), word = b.p?.word, high = b.p?.tall ? 11.6 : word ? 6.1 : PH; let x = num("x", 0.5) + num("dx", 0) * snap, y = num("y", 0.5) + num("dy", 0) * snap, wide = num("w", 0.42) * mix(1.18, 1, e) * mix(1, num("in2", 0.8), snap), hit = 0, still = snap;
      // Stops: crash into one place, stay on it, crash into the next.
      for (const [at, sx, sy, sw] of Array.isArray(b.p?.stops) ? b.p.stops : []) { const g = out((s - at) / 0.26); x = mix(x, sx, g); y = mix(y, sy, g); wide = mix(wide, sw, g); still = Math.max(still, g); if (s > at) hit = Math.exp(-(s - at) * 9) * (1 - Math.exp(-(s - at) * 60)); }
      u.ph.value = high; u.crop.value.set(x, y, wide, (wide * ratio * high) / PW);
      const B = back.u; B.who.value = word ? 1 : 0; if (word) { const key = `${i % 2 ? "Anton" : "Anton"}${word}`; if (!big.has(key)) big.set(key, type(String(word).toUpperCase(), "Anton", 1800, 760)); B.word.value = big.get(key); B.kind.value = [1, 3, 2, 4][i % 4]; B.hit.value = hit * 2.2 + pulse(s, 0, 0.3, 0.05, 0.2); B.rise.value = out(s / 0.24); B.view.value.copy(look(1.0, 0.075)); B.ink.value.copy(rgb(bg === INK ? PAPER : INK)); B.wc.value.copy(rgb(hot === INK ? "#fffaf0" : bg === INK ? PAPER : INK)); }
      const calm = 1 - 0.8 * still; box.position.set(dir * mix(11, 0, e), mix(-5, b.p?.tall ? -2.75 : word ? -3.0 : -1.55, e), mix(6, 0, e) + hit * 2.2); box.rotation.set(mix(0.5, 0.06, e) * calm - 0.02 * k, dir * (mix(1.5, 0.3, e) * calm - 0.06 * k + hit * 0.16), dir * (mix(0.5, 0.045, e) * calm - 0.02 * k - hit * 0.05)); box.scale.set(1 + 0.04 * still, ((1 + 0.04 * still) * high) / PH, 1); shade.position.set(box.position.x + 0.55, box.position.y - 0.6, box.position.z - 1.4); shade.rotation.copy(box.rotation); shade.scale.copy(box.scale);
      head3(cam, 0, 0, FAR - 1.6 * k); paint(bg); return [scene, cam, back.scene];
    } };
  })();

  // ---- 6. prompt: him, written in the words that made the film ----
  const letters = (() => {
    const scene = new THREE.Scene(), cam = eye(), COL = 66, ROW = 104, N = COL * ROW, CH = " ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,'!?:-/", atlas = art(2048, 1024, (g) => { g.font = font(168, 500, "Geist Mono"); g.strokeStyle = "#fff"; g.lineWidth = 7; g.textAlign = "center"; g.textBaseline = "middle"; g.fillStyle = "#fff"; [...CH].forEach((c, i) => (g.fillText(c, (i % 12) * 170 + 85, Math.floor(i / 12) * 250 + 125), g.strokeText(c, (i % 12) * 170 + 85, Math.floor(i / 12) * 250 + 125))); });
    const u = own({ atlas: { value: atlas }, t: { value: 0 }, near: { value: 0 } }), at = new Float32Array(N * 4), geo = new THREE.InstancedBufferGeometry().copy(new THREE.PlaneGeometry(1, 1)), ids = new THREE.InstancedBufferAttribute(new Float32Array(N), 1);
    for (let i = 0; i < N; i += 1) at.set([((i % COL) + 0.5) / COL, (Math.floor(i / COL) + 0.5) / ROW, rand(i, 2), rand(i, 9)], i * 4);
    geo.setAttribute("at", new THREE.InstancedBufferAttribute(at, 4)); geo.setAttribute("ch", ids); geo.instanceCount = N;
    const mesh = new THREE.Mesh(geo, new THREE.ShaderMaterial({ transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, uniforms: u, vertexShader: `${GL} attribute vec4 at; attribute float ch; uniform float t, near; varying vec2 q; varying vec3 c; void main(){ vec2 p = vec2(mix(-.08, 1.08, at.x), mix(-.04, 1.04, at.y)), f = src(p); vec4 m = me(f); float v = lum(m.rgb), land = smoothstep(0., .2, t - at.z * .12 + .05); float z = mix(-.6, dep(f) * 8., m.a);
        vec3 w = vec3((p.x - .5) * ${W}., (.5 - p.y) * ${H}., mix(-60. * (.4 + at.w), z, land)); w.xy *= mix(3., 1., land); float s = mix(.13, .17 + .10 * v, m.a); q = vec2((mod(ch, 12.) + .5 + position.x * .96) * 170. / 2048., 1. - ((floor(ch / 12.) + .5 - position.y * .66) * 250. / 1024.)); w.xy += position.xy * vec2(s * 1.05, s * 1.5); c = mix(vec3(.13, .28, 1.) * (.35 + .5 * at.w), pow(m.rgb, vec3(.62)) * 1.75 + vec3(.05, .09, .3), m.a); gl_Position = projectionMatrix * modelViewMatrix * vec4(w, 1.); }`,
      fragmentShader: "precision highp float; uniform sampler2D atlas; varying vec2 q; varying vec3 c; void main(){ gl_FragColor = vec4(c * texture2D(atlas, q).a, 1.); }" }));
    mesh.frustumCulled = false; scene.add(mesh); let said = "";
    return { draw(t, b) {
      if (said !== b.text) { said = b.text || "MAKE IT MOVE "; const s = `${said.toUpperCase()}   `; for (let i = 0; i < N; i += 1) ids.setX(i, Math.max(0, CH.indexOf(s[i % s.length]))); ids.needsUpdate = true; }
      const k = (t - b.at) / b.len; u.t.value = t - b.at; u.view.value.copy(look(0.56, 0.03)); head3(cam, mix(-0.3, 0.26, ease(k)), 0.06, mix(FAR, FAR - 17 * ease((k - 0.55) / 0.5), clamp(k * 1.2)), 0, 0.5); paint("#02030a"); return [scene, cam];
    } };
  })();

  // ---- 7. mistake: the picture breaks, then falls to pieces ----
  const broken = (() => {
    const scene = new THREE.Scene(), cam = eye(), lines = Array.from({ length: 8 }, (_, i) => [(rand(i, 1) - 0.5) * 5, (rand(i, 2) - 0.5) * 10 + 0.5, (i / 8) * Math.PI + rand(i, 3) * 0.5]), all = [];
    const shared = { bad: { value: 0 }, t: { value: 0 }, view: { value: new THREE.Vector3() } };
    for (const [i, p] of cutUp(lines).entries()) {
      const s = new THREE.Shape(p.at.map((q) => new THREE.Vector2(q[0] - p.c[0], q[1] - p.c[1]))), m = new THREE.Mesh(new THREE.ExtrudeGeometry(s, { depth: 0.16, bevelEnabled: false }), new THREE.ShaderMaterial({ side: THREE.DoubleSide, uniforms: { ...me, ...shared, c: { value: new THREE.Vector2(...p.c) } }, vertexShader: "uniform vec2 c; varying vec2 p; varying vec3 ln, wn; void main(){ p = vec2(.5 + (position.x + c.x) / 9., .5 - (position.y + c.y) / 16.); ln = normal; wn = mat3(modelMatrix) * normal; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }",
        fragmentShader: `${GL} uniform float bad, t; varying vec2 p; varying vec3 ln, wn; void main(){ float s = floor(t * 24.), row = floor(p.y * 30.), big = floor(p.y * 7. + hash(vec2(s, 2.)) * 3.); vec2 f = p; f.x += (hash(vec2(row, s)) - .5) * .34 * bad * step(.45, hash(vec2(big, s + 3.))); vec2 blk = floor(p * vec2(9., 18.)); if (hash(blk + s) < bad * .22) f += (vec2(hash(blk + s + 1.), hash(blk + s + 2.)) - .5) * .5; float r = .035 * bad * (.4 + hash(vec2(big, s)));
          vec3 c = vec3(rm(src(f + vec2(r, 0.))).r, rm(src(f)).g, rm(src(f - vec2(r, 0.))).b); c = punch(c); c = mix(c, floor(c * 4.) / 4. * vec3(1.25, .55, .5), bad * step(.62, hash(vec2(big, s + 9.)))); c *= 1. - .25 * bad * step(.5, fract(p.y * 220.)); if (abs(ln.z) < .5) c = vec3(1.); float l = .8 + .5 * pow(max(0., dot(normalize(wn), normalize(vec3(-.3, .5, .8)))), 6.); gl_FragColor = vec4(c * l, 1.); }` }));
      scene.add(m); all.push({ ...p, m, i });
    }
    return { draw(t, b) {
      const k = (t - b.at) / b.len, go = Math.max(0, t - b.at - b.len * 0.56); shared.t.value = t; shared.bad.value = clamp(0.25 + k * 1.6) * (go > 0 ? 0.35 : 1); shared.view.value.copy(look(0.66, 0.04));
      for (const p of all) { const r = Math.hypot(...p.c) + 0.4, v = 9 + rand(p.i, 4) * 12; p.m.position.set(p.c[0] * (1 + go * 3.4), p.c[1] * (1 + go * 2.6) - 15 * go * go, go * v + go * go * 30); p.m.rotation.set(go * (rand(p.i, 5) - 0.5) * 16, go * (rand(p.i, 6) - 0.5) * 16, go * (rand(p.i, 7) - 0.5) * 8); void r; }
      const s = Math.floor(t * 24); head3(cam, (rand(s, 1) - 0.5) * 0.05, 0, FAR - 1.5 * k, (rand(s, 2) - 0.5) * 0.5 * (go > 0 ? 0 : 1), (rand(s, 3) - 0.5) * 0.5 * (go > 0 ? 0 : 1)); paint(RED); return [scene, cam];
    } };
  })();

  // ---- 8. tunnel: every clip at once ----
  const tunnel = (() => {
    const scene = new THREE.Scene(), cam = eye(), RING = 9, DEEP = 26, N = RING * DEEP, GAP = 5.2, R = 5.4, geo = new THREE.InstancedBufferGeometry().copy(new THREE.PlaneGeometry(3.5, 4.1)), a = new Float32Array(N * 4); geo.instanceCount = N;
    for (let i = 0; i < N; i += 1) a.set([(i % RING) / RING, Math.floor(i / RING), Math.floor(rand(i, 3) * 5), rand(i, 8)], i * 4); geo.setAttribute("at", new THREE.InstancedBufferAttribute(a, 4));
    const u = own({ go: { value: 0 }, twist: { value: 0 } }), mesh = new THREE.Mesh(geo, new THREE.ShaderMaterial({ side: THREE.DoubleSide, uniforms: u, vertexShader: `attribute vec4 at; uniform float go, twist; varying vec2 q; varying vec3 k; varying float fog; void main(){ float z = mod(at.y * ${GAP.toFixed(2)} - go, ${(GAP * DEEP).toFixed(2)}) ; float an = (at.x + mod(at.y, 2.) * .5 / ${RING}.) * ${TAU.toFixed(5)} + twist * z * .02; vec3 w = vec3(0., ${R.toFixed(2)}, -z + 14.); vec3 l = position; l = vec3(l.x, l.y * .97, l.y * .2); w += l; float s = sin(an), c = cos(an); w.xy = mat2(c, -s, s, c) * w.xy; q = vec2(uv.x, 1. - uv.y); k = vec3(at.z, at.w, at.x); vec4 e = modelViewMatrix * vec4(w, 1.); fog = exp(-max(0., -e.z - 24.) * .012); gl_Position = projectionMatrix * e; }`,
      fragmentShader: `${GL}${PRINT} varying vec2 q; varying vec3 k; varying float fog; void main(){ vec3 P = k.x < 1. ? ${glsl(RED)} : k.x < 2. ? ${glsl(GOLD)} : k.x < 3. ? ${glsl(BLUE)} : ${glsl(PAPER)}; vec3 I = k.x > 1.5 && k.x < 2.5 ? ${glsl(PAPER)} : ${glsl(INK)}; vec2 f = view.xy + (q - .5) * vec2(1., .659) * view.z; vec4 m = me(f); float disc = length((q - vec2(.5, .48)) * vec2(1., 1.08)); if (disc > .5) discard; vec3 c = mix(P, k.x > 2.9 ? punch(m.rgb) * 1.12 : print(q * .42, m, k.x > 1.9 ? 3. : 1., mix(P, vec3(1.), .55), I, P), smoothstep(.35, .65, m.a)); c = mix(c, vec3(1.), step(.478, disc)); gl_FragColor = vec4(c * fog, 1.); }` }));
    mesh.frustumCulled = false; scene.add(mesh);
    return { draw(t, b) { const k = (t - b.at) / b.len, s = t - b.at; u.go.value = s * 17 + 30 * ease((k - 0.55) / 0.5); u.twist.value = 1.5 * Math.sin(t * 0.9); u.view.value.copy(look(0.56, -0.02)); cam.position.set(Math.sin(s * 1.7) * 1.1, Math.cos(s * 1.3) * 0.9, 30); cam.up.set(Math.sin(s * 0.8), Math.cos(s * 0.8), 0); cam.lookAt(0, 0, -60); paint("#0a0d22"); return [scene, cam]; } };
  })();

  // ---- 9. feed: a wall of phones, every one playing him in another look ----
  const feed = (() => {
    const scene = new THREE.Scene(), cam = eye(), COL = 7, ROW = 9, N = COL * ROW, CW = 4.2, CH = (CW * 16) / 9, geo = new THREE.InstancedBufferGeometry().copy(new THREE.PlaneGeometry(CW, CH, 6, 1)), a = new Float32Array(N * 4); geo.instanceCount = N;
    for (let i = 0; i < N; i += 1) { const mid = i === Math.floor(ROW / 2) * COL + Math.floor(COL / 2); a.set([(i % COL) - (COL - 1) / 2, Math.floor(i / COL), mid ? 5 : Math.floor(rand(i, 3) * 6), rand(i, 8)], i * 4); }
    geo.setAttribute("at", new THREE.InstancedBufferAttribute(a, 4));
    const u = own({ go: { value: 0 }, t: { value: 0 } }), mesh = new THREE.Mesh(geo, new THREE.ShaderMaterial({ uniforms: u, vertexShader: `attribute vec4 at; uniform float go; varying vec2 q; varying vec3 k; varying float fog; void main(){ float way = mod(at.x + 9., 2.) < .5 ? 1. : -1., span = ${((CH + 0.7) * ROW).toFixed(3)}, y = mod(at.y * ${(CH + 0.7).toFixed(3)} + go * way * (1. + .16 * abs(at.x)) + span * .5 - ${((ROW - 1) / 2 * (CH + 0.7)).toFixed(3)}, span) - span * .5; float an = (at.x * ${(CW + 0.7).toFixed(2)} + position.x) / 19.; vec3 w = vec3(sin(an) * 19., y + position.y, 19. - cos(an) * 19.); q = vec2(uv.x, 1. - uv.y); k = vec3(at.z, at.w, at.x); vec4 e = modelViewMatrix * vec4(w, 1.); fog = exp(-max(0., -e.z - 38.) * .018); gl_Position = projectionMatrix * e; }`,
      fragmentShader: `${GL}${PRINT} varying vec2 q; varying vec3 k; varying float fog; uniform float t; float box(vec2 v, vec2 b, float r){ vec2 d = abs(v) - b + r; return length(max(d, 0.)) - r; } void main(){ vec2 v = (q - .5) * vec2(9., 16.); float d = box(v, vec2(4.5, 8.), .8); if (d > 0.) discard; vec3 P = k.x < 1. ? ${glsl(RED)} : k.x < 2. ? ${glsl(GOLD)} : k.x < 3. ? ${glsl(BLUE)} : k.x < 4. ? ${glsl(PAPER)} : ${glsl(INK)}, I = k.x > 1.5 && k.x < 2.5 || k.x > 3.5 ? ${glsl(PAPER)} : ${glsl(INK)}, S = k.x < 1. ? ${glsl(GOLD)} : ${glsl(RED)}; vec2 f = src(q); vec4 m = me(f); vec2 r = q - vec2(.5, .44); float ray = step(.5, fract(atan(r.y * 1.78, r.x) / ${TAU.toFixed(5)} * 14. + t * .3 + k.y));
        vec3 c = mix(P, mix(P, S, .3), ray), g = k.x > 4.9 ? vec3(0.) : print(q * .5, m, k.x < 1. ? 1. : k.x < 2. ? 3. : k.x < 3. ? 2. : k.x < 4. ? 4. : 0., mix(P, vec3(1.), .55), I, S); if (k.x > 4.9) { c = ${glsl("#0d1024")}; float h = clamp((lum(m.rgb) - .48) * 1.18 + .5, 0., 1.); vec2 cell = fract(q * vec2(30., 90.)); g = (h < .2 ? ${glsl(BLUE)} : h < .36 ? ${glsl("#8a1fd0")} : h < .5 ? ${glsl(RED)} : h < .66 ? ${glsl(GOLD)} : ${glsl(PAPER)}) * (.7 + .3 * step(.12, cell.y) * step(.06, cell.x)); }
        c = mix(c, g, smoothstep(.35, .65, m.a)); for (int i = 0; i < 3; i++) c = mix(c, vec3(1.), .92 * smoothstep(.02, -.02, length(v - vec2(3.55, 1.6 + float(i) * 1.35)) - .36)); c = mix(c, vec3(1.), .9 * smoothstep(.02, -.02, box(v - vec2(-1.5, 6.3), vec2(2.2, .17), .17))); c = mix(c, vec3(1.), .6 * smoothstep(.02, -.02, box(v - vec2(-2.1, 6.95), vec2(1.6, .13), .13))); c = mix(c, vec3(1.), smoothstep(-.14, -.1, d)); gl_FragColor = vec4(c * fog, 1.); }` }));
    mesh.frustumCulled = false; scene.add(mesh);
    return { draw(t, b) { const k = clamp((t - b.at) / b.len), s = t - b.at, e = out(s / 0.7); u.t.value = t; u.go.value = 46 * ease((s - 0.18) / (b.len * 0.8)) ; u.view.value.copy(look(0.66, 0.02)); head3(cam, mix(0, 0.5, ease(k)), mix(0, 0.16, e), mix(FAR * 0.47, 47, e) - 7 * k, 0, 0, mix(0, -0.16, ease(k))); paint("#080a16"); return [scene, cam]; } };
  })();

  // ---- 10. repos: the tools it stands on, slammed in one by one ----
  const repos = (() => {
    const scene = new THREE.Scene(), cam = eye(), INKS = [[PAPER, INK, RED], [GOLD, INK, RED], [RED, PAPER, INK], [PAPER, INK, BLUE], ["#11131c", PAPER, GOLD], [GOLD, INK, BLUE]], CW = 8.35, slabs = []; let made = "";
    const back = flat(`${GL} varying vec2 p; uniform float t; void main(){ vec2 a = (p - vec2(.5, .6)) * vec2(1., 1.7778); float r = step(.5, fract(atan(a.y, a.x) / ${TAU.toFixed(5)} * 16. + t * .3)); gl_FragColor = vec4(mix(${glsl(BLUE)}, ${glsl("#1838d8")}, r), 1.); }`, own({ t: { value: 0 } }));
    function make(text) {
      made = text; slabs.splice(0).forEach((x) => scene.remove(x.m)); const list = text.split(",").map((x) => x.trim()).filter(Boolean).slice(0, 7), h = Math.min(1.75, 9.3 / list.length - 0.18);
      list.forEach((name, i) => { const [bg, ink, hot] = INKS[i % INKS.length], [who, what = ""] = name.split("/"); const tex = art(1670, Math.round(h * 200), (g, w, hh) => { g.fillStyle = bg; g.fillRect(0, 0, w, hh); g.fillStyle = hot; g.fillRect(0, 0, 34, hh); g.textBaseline = "middle"; g.fillStyle = ink; g.globalAlpha = 0.72; g.font = font(hh * 0.2, 560); g.fillText(`github.com/${who}/`, 84, hh * 0.24); g.globalAlpha = 1; let size = hh * 0.52; g.font = font(size, 760); size *= Math.min(1, (w - 150) / g.measureText(what).width); g.font = font(size, 760); g.fillText(what, 80, hh * 0.64); });
        const side = new THREE.MeshBasicMaterial({ color: hot }), m = new THREE.Mesh(new THREE.BoxGeometry(CW, h, 0.5), [side, side, side, side, new THREE.MeshBasicMaterial({ map: tex }), side]); scene.add(m); slabs.push({ m, y: 2.75 - i * (h + 0.18) - h / 2, i }); });
    }
    return { draw(t, b) { if (made !== (b.text || "")) make(b.text || "qualixar/reel-factory"); const s = t - b.at, k = s / b.len, each = Math.min(0.17, (b.len * 0.5) / slabs.length); back.u.t.value = t; let hit = 0;
      for (const { m, y, i } of slabs) { const q = s - 0.04 - i * each, e = out(q / 0.26), d = i % 2 ? -1 : 1; if (q > 0.1) hit = Math.exp(-(q - 0.1) * 16); m.visible = q > 0; m.position.set(d * mix(7, 0, e), mix(y - 3, y, e), mix(20, 0, e)); m.rotation.set(mix(-1.2, 0, e), d * mix(1.1, 0.05, e), d * mix(0.7, 0.012, e)); }
      head3(cam, mix(0.2, -0.16, ease(k)), 0.03, FAR - 1.1 * k + hit * 0.35, hit * 0.08, hit * 0.1); paint(BLUE); return [scene, cam, back.scene]; } };
  })();

  // ---- 11. card: the words to copy, held long enough to read ----
  const card = (() => {
    const scene = new THREE.Scene(), cam = eye(), TW = 1660, TH = 1900, CW = 8.3, CH = (CW * TH) / TW; let made = null, face = [];
    const back = flat(`${GL} varying vec2 p; uniform float t; void main(){ vec2 a = (p - vec2(.5, .56)) * vec2(1., 1.7778); float r = step(.5, fract(atan(a.y, a.x) / ${TAU.toFixed(5)} * 16. - t * .3)); gl_FragColor = vec4(mix(${glsl(GOLD)}, ${glsl("#f5ae00")}, r), 1.); }`, own({ t: { value: 0 } }));
    const box = new THREE.Mesh(new THREE.BoxGeometry(CW, CH, 0.55), [0, 1, 2, 3, 4, 5].map(() => new THREE.MeshBasicMaterial({ color: INK }))), shade = new THREE.Mesh(new THREE.PlaneGeometry(CW, CH), new THREE.MeshBasicMaterial({ color: "#000000", transparent: true, opacity: 0.28, depthWrite: false })); scene.add(shade, box);
    const drawCard = (text, done) => art(TW, TH, (g) => { g.fillStyle = "#0e1017"; g.fillRect(0, 0, TW, TH); ["#ff5f57", "#febc2e", "#28c840"].forEach((c, i) => { g.fillStyle = c; g.beginPath(); g.arc(100 + i * 62, 100, 21, 0, TAU); g.fill(); }); g.fillStyle = done ? "#fff" : RED; g.beginPath(); g.roundRect(TW - 470, 40, 400, 122, 61); g.fill(); g.fillStyle = done ? INK : "#fff"; g.font = font(62, 720); g.textAlign = "center"; g.textBaseline = "middle"; g.fillText(done ? "Copied" : "Copy", TW - 270, 103); g.textAlign = "left";
      let size = 131, rows; const bits = text.split(" ").flatMap((w) => (w.length > 22 ? w.split(/(?<=\/)(?=[^/])/) : [w]).map((x, i, l) => [x, i === l.length - 1])); const wrap = () => { g.font = font(size, 560, "Geist Mono"); const all = []; let row = [], x = 0; for (const [w, space] of bits) { const l = g.measureText(w).width; if (row.length && x + l > TW - 180) { all.push(row); row = []; x = 0; } row.push([w, x]); x += l + (space ? g.measureText(" ").width : 0); } all.push(row); return all; }; do { size -= 3; rows = wrap(); } while (size > 40 && (rows.length * size * 1.4 > TH - 330 || rows.some((r) => r.at(-1)[1] + g.measureText(r.at(-1)[0]).width > TW - 180)));
      rows.forEach((r, i) => r.forEach(([w, x]) => { g.fillStyle = /github|qualixar\/|reel-factory/.test(w) ? GOLD : "#f4f1ea"; g.fillText(w, 90 + x, 290 + size * 0.5 + i * size * 1.4); })); });
    return { draw(t, b) { const text = b.text || "", s = t - b.at, k = s / b.len, press = Number.isFinite(b.p?.at) ? b.p.at : 0.55; if (made !== text) { made = text; face = [drawCard(text, false), drawCard(text, true)]; }
      const e = out(s / 0.32), hit = s > press ? Math.exp(-(s - press) * 10) : 0, mat = box.material[4]; mat.color.set("#ffffff"); mat.map = face[s > press ? 1 : 0]; back.u.t.value = t; box.position.set(0, mix(-16, -1.9, e), mix(5, 0, e) - hit * 1.1); box.rotation.set(mix(-1.1, 0.02, e), mix(-0.7, 0.07, e) - 0.14 * k, mix(0.3, -0.02, e) + 0.02 * k); shade.position.set(0.5, box.position.y - 0.6, box.position.z - 1.3); shade.rotation.copy(box.rotation); head3(cam, 0, 0, FAR - 0.9 * k); paint(GOLD); return [scene, cam, back.scene]; } };
  })();

  // ---- 12. layers: one plain clip, pulled apart in depth into every look, then shut again ----
  const layers = (() => {
    const scene = new THREE.Scene(), cam = eye(), group = new THREE.Group(), N = 7, P = [[PAPER, INK, RED, 0], [RED, INK, GOLD, 1], [GOLD, INK, RED, 3], [BLUE, PAPER, GOLD, 2], [PAPER, BLUE, RED, 4], [INK, GOLD, RED, 1], ["#2a0a5e", PAPER, GOLD, 3]], all = []; scene.add(group);
    const back = flat(`${GL} varying vec2 p; uniform float t; void main(){ vec2 a = (p - vec2(.5, .5)) * vec2(1., 1.7778); float r = step(.5, fract(atan(a.y, a.x) / ${TAU.toFixed(5)} * 16. + t * .4)); gl_FragColor = vec4(mix(${glsl(RED)}, ${glsl("#e0230f")}, r), 1.); }`, own({ t: { value: 0 } }));
    for (let i = 0; i < N; i += 1) { const [bg, ink, hot, kind] = P[i], u = own({ kind: { value: kind }, bg: { value: rgb(bg) }, ink: { value: rgb(ink) }, hot: { value: rgb(hot) }, first: { value: i ? 0 : 1 }, t: { value: 0 } }); const m = new THREE.Mesh(new THREE.BoxGeometry(6.9, 12.27, 0.16), new THREE.ShaderMaterial({ uniforms: u, vertexShader: "varying vec2 p; varying vec3 n; void main(){ p = vec2(uv.x, 1. - uv.y); n = normal; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }", fragmentShader: `${GL}${PRINT} varying vec2 p; varying vec3 n; uniform float kind, first, t; uniform vec3 bg, ink, hot; void main(){ if (abs(n.z) < .5) { gl_FragColor = vec4(1., .98, .94, 1.); return; } vec2 f = src(p); vec4 m = me(f); vec2 a = (p - vec2(.5, .42)) * vec2(1., 1.7778); float r = step(.5, fract(atan(a.y, a.x) / ${TAU.toFixed(5)} * 14. - t * .3)); vec3 c = mix(bg, mix(bg, hot, .25), r); if (first > .5) c = punch(rm(f)); else { c = mix(c, ${glsl("#fffaf0")}, smoothstep(.1, .6, max(me(f + vec2(.008, 0.) * view.z).a, me(f - vec2(.008, 0.) * view.z).a))); c = mix(c, print(p * .72, m, kind, mix(bg, vec3(1.), .5), ink, hot), smoothstep(.35, .65, m.a)); } vec2 e = min(p, 1. - p) * vec2(6.9, 12.27); c = mix(${glsl("#fffaf0")}, c, step(.13, min(e.x, e.y))); gl_FragColor = vec4(c, 1.); }` })); group.add(m); all.push({ m, u }); }
    return { draw(t, b) {
      const s = t - b.at, k = s / b.len, go = Number.isFinite(b.p?.at) ? b.p.at : b.len * 0.18, shut = Number.isFinite(b.p?.shut) ? b.p.shut : b.len * 0.68, open = out((s - go) / 0.5) * (1 - ease((s - shut) / 0.3)), e = out(s / 0.3); back.u.t.value = t;
      all.forEach(({ m, u }, i) => { u.view.value.copy(look(0.7, 0.02)); u.t.value = t; const z = -i * (0.2 + 3.1 * open), w = Math.sin(t * 3 + i * 0.9) * 0.22 * open; m.position.set(i * 0.5 * open - 0.9 * open, w - 0.35 + i * 0.28 * open, z); m.rotation.z = (i - 2) * 0.035 * open; });
      const hit = s > shut + 0.24 ? Math.exp(-(s - shut - 0.24) * 9) : 0; group.scale.setScalar(mix(1.5, 1, e) + 0.05 * hit); group.position.z = 7.5 * open * 0.6;
      head3(cam, mix(0, 0.98, open) - 0.3 * open * k + 0.04 * (k - 0.5), 0.1 * open, FAR + 5.5 * open - 1.4 * hit - 1.2 * k, 0, -0.4, -0.07 * open); paint(RED); return [scene, cam, back.scene];
    } };
  })();

  // ---- 13. lanes: the timeline as a road. Every edit drops out of the sky and lands on its track ----
  const lanes = (() => {
    const scene = new THREE.Scene(), cam = eye(), ROW = 4, CNT = 84, boxes = [], HUE = ["#ffffff", HANDS[0][1], GOLD, "#37d67a"];
    const back = flat(`${GL} varying vec2 p; uniform float t; void main(){ float y = smoothstep(.0, .6, p.y); vec3 c = mix(${glsl("#1b0b52")}, ${glsl("#ff3d1f")}, pow(1. - abs(p.y - .40) * 2.2, 3.) * step(abs(p.y - .40), .45)); c = mix(c, ${glsl("#090b18")}, smoothstep(.42, .6, p.y)); gl_FragColor = vec4(c + (hash(p * 900. + t) - .5) * .02, 1.); }`, own({ t: { value: 0 } }));
    const road = new THREE.Mesh(new THREE.PlaneGeometry(11.6, 220), new THREE.ShaderMaterial({ uniforms: { t: { value: 0 } }, vertexShader: "varying vec2 q; varying float d; void main(){ q = position.xy; vec4 e = modelViewMatrix * vec4(position, 1.); d = -e.z; gl_Position = projectionMatrix * e; }", fragmentShader: "precision highp float; varying vec2 q; varying float d; uniform float t; void main(){ float l = smoothstep(.06, .0, abs(fract((q.x + 5.8) / 2.9) - .5) - .47) ; l = 1. - l; float tick = step(.965, fract((q.y + t) / 3.2)); vec3 c = vec3(.055, .065, .12) + vec3(.16, .2, .42) * (l * .9 + tick * .55); gl_FragColor = vec4(mix(c, vec3(.5, .12, .16), smoothstep(40., 130., d)), 1.); }" })); road.rotation.x = -Math.PI / 2; scene.add(road);
    const headline = new THREE.Mesh(new THREE.BoxGeometry(12, 0.14, 0.22), new THREE.MeshBasicMaterial({ color: "#ffffff" })); scene.add(headline);
    for (let i = 0; i < CNT; i += 1) { const row = i % ROW, len = 2.2 + rand(i, 2) * 5.2, u = own({ hue: { value: rgb(HUE[row]) }, film: { value: row ? 0 : 1 }, kind: { value: (i >> 2) % 5 }, size: { value: new THREE.Vector2(2.5, len) }, pop: { value: 0 } }); const m = new THREE.Mesh(new THREE.BoxGeometry(2.5, row === 0 ? 1.0 : 0.7, len), new THREE.ShaderMaterial({ uniforms: u, vertexShader: "varying vec3 o, n; varying float d; void main(){ o = position; n = normal; vec4 e = modelViewMatrix * vec4(position, 1.); d = -e.z; gl_Position = projectionMatrix * e; }", fragmentShader: `${GL}${PRINT} varying vec3 o, n; varying float d; uniform vec3 hue; uniform float film, kind, pop; uniform vec2 size; void main(){ vec3 c = hue * (n.y > .5 ? 1. : n.z > .5 ? .74 : .5); if (film > .5 && n.y > .5) { vec2 q = vec2(o.x / size.x + .5, fract((o.z + size.y * .5) / 2.5)); vec2 f = view.xy + (q - .5) * vec2(1., .5625) * view.z; vec4 m = me(f); vec3 b = kind < 1. ? ${glsl(RED)} : kind < 2. ? ${glsl(GOLD)} : kind < 3. ? ${glsl(BLUE)} : kind < 4. ? ${glsl(PAPER)} : ${glsl("#8a1fd0")}; c = mix(b, print(q * .4, m, 1. + mod(kind, 3.), mix(b, vec3(1.), .6), ${glsl(INK)}, b), smoothstep(.35, .65, m.a)); } float edge = min(size.x * .5 - abs(o.x), size.y * .5 - abs(o.z)); if (n.y > .5) c = mix(c * .45, c, smoothstep(.05, .1, edge)); c += pop * .7; gl_FragColor = vec4(mix(c, vec3(.62, .16, .18), smoothstep(45., 150., d) * .85), 1.); }` })); scene.add(m); boxes.push({ m, u, row, len, z: 0 }); }
    { const at = [0, 1.4, 0.6, 2.1]; boxes.forEach((x) => { x.z = at[x.row] + x.len / 2; at[x.row] += x.len + 0.35; }); }
    return { draw(t, b) {
      const s = t - b.at, k = s / b.len, run = 15 * s + 12 * ease((k - 0.55) / 0.45) * b.len * 0.35; back.u.t.value = t; road.material.uniforms.t.value = run; let shake = 0;
      for (const [i, x] of boxes.entries()) { const ahead = x.z - run, drop = (34 + rand(i, 7) * 10 - ahead) / 15, q = clamp(drop / 0.34), y = (1 - q * q) * 15, age = drop - 0.34; x.m.visible = drop > 0 && ahead > -16; x.u.view.value.copy(look(0.6, 0)); x.u.pop.value = age > 0 ? Math.exp(-age * 9) * 0.8 : 0; if (age > 0) shake += Math.exp(-age * 16) * 0.05; x.m.position.set((x.row - 1.5) * 2.9, y + (x.row === 0 ? 0.5 : 0.35), 8 - ahead); x.m.rotation.set((1 - q) * (rand(i, 3) - 0.5) * 2, (1 - q) * (rand(i, 4) - 0.5) * 2.4, (1 - q) * (rand(i, 5) - 0.5) * 2); x.m.scale.y = age > 0 ? 1 - 0.35 * Math.exp(-age * 14) : 1; }
      headline.position.set(0, 1.25, 7); const sway = Math.sin(t * 1.3); cam.position.set(mix(-7, 4.6, ease(k)) + sway * 0.3 + (rand(Math.floor(t * 30), 1) - 0.5) * shake, mix(5.2, 9.4, ease(k)) + (rand(Math.floor(t * 30), 2) - 0.5) * shake, 24); cam.up.set(mix(0.2, -0.1, ease(k)), 1, 0); cam.lookAt(mix(1.5, -0.6, ease(k)), 2.6, -8); paint("#090b18"); return [scene, cam, back.scene];
    } };
  })();

  const DRAW = { layers, lanes, feed, repos, card, bricks, razor: slabs, sun, dots: dust, mac: desk, prompt: letters, mistake: broken, tunnel, screen: desk, show: panel, end: bricks };
  const list = beats.map((b) => ({ ...b, name: b.fx.replace("worlds-", "") })).filter((b) => DRAW[b.name]).sort((a, b) => a.at - b.at);
  if (!list.length) list.push({ name: "bricks", at: 0, len: 1.3, text: "", p: {} });
  list.forEach((b, i) => { b.len = Math.max(0.2, (list[i + 1]?.at ?? dur) - b.at); });

  // ---- type and cursors, over everything ----
  const over = new THREE.Scene(), flatCam = new THREE.OrthographicCamera(0, 1080, 0, 1920, -10, 10);
  const sprite = (tex, w, h) => { const m = new THREE.Mesh(new THREE.PlaneGeometry(w, h).scale(1, -1, 1), new THREE.MeshBasicMaterial({ map: tex, transparent: true, depthTest: false, side: THREE.DoubleSide })); m.visible = false; over.add(m); return m; };
  const hands = HANDS.map(([name, hex]) => sprite(art(620, 300, (g) => { g.save(); g.shadowColor = "rgba(0,0,0,.45)"; g.shadowBlur = 24; g.shadowOffsetY = 10; g.fillStyle = hex; g.strokeStyle = "#07080d"; g.lineWidth = 9; g.lineJoin = "round"; g.beginPath(); g.moveTo(40, 24); g.lineTo(40, 178); g.lineTo(80, 142); g.lineTo(108, 204); g.lineTo(137, 191); g.lineTo(109, 130); g.lineTo(163, 126); g.closePath(); g.fill(); g.stroke(); g.restore(); g.font = font(66, 680); const w = g.measureText(name).width + 58; g.fillStyle = hex; g.beginPath(); g.roundRect(150, 168, w, 98, [12, 46, 46, 46]); g.fill(); g.fillStyle = "#0a0b10"; g.textBaseline = "middle"; g.fillText(name, 179, 220); }), 434, 210));
  /** Words with one of them in colour: the one between stars. */
  const line = (text, size, width = 980) => { const parts = text.split("*"), rows = []; const probe = document.createElement("canvas").getContext("2d"); probe.font = font(size, 400, "Anton"); let row = [], x = 0; parts.forEach((p, i) => p.split(/\s+/).filter(Boolean).forEach((w) => { const l = probe.measureText(w.toUpperCase()).width; if (x + l > width && row.length) { rows.push([row, x]); row = []; x = 0; } row.push([w.toUpperCase(), x, i % 2]); x += l + size * 0.24; })); if (row.length) rows.push([row, x]); const h = size * 1.16;
    return [art(1080, Math.ceil(h * rows.length + 60), (g) => { g.font = font(size, 400, "Anton"); g.textBaseline = "middle"; g.lineJoin = "round"; rows.forEach(([r, l], i) => r.forEach(([w, px, hot]) => { const X = 540 - (l - size * 0.24) / 2 + px, Y = 30 + h * (i + 0.5); g.strokeStyle = "rgba(4,5,10,.92)"; g.lineWidth = size * 0.16; g.strokeText(w, X, Y); g.fillStyle = hot ? GOLD : "#fff"; g.fillText(w, X, Y); })); }), 1080, Math.ceil(h * rows.length + 60)]; };
  let titles = [], logo = null;
  const dress = () => { titles = list.filter((b) => b.p?.label).map((b) => ({ b, m: sprite(...line(b.p.label, b.name === "bricks" ? 132 : Math.min(210, 1980 / b.p.label.replaceAll("*", "").length))) }));
  if (ending) logo = sprite(art(1080, 800, (g) => { const put = (t0, y, size, w, fam, c) => { g.font = font(size, w, fam); const fit = Math.min(1, 930 / g.measureText(t0).width); g.font = font(size * fit, w, fam); g.strokeStyle = "rgba(4,5,10,.94)"; g.lineWidth = size * fit * 0.16; g.strokeText(t0, 540, y); g.fillStyle = c; g.fillText(t0, 540, y); }, [say0, more = ""] = (ending.text || "").split("|").map((x) => x.trim());
    // The mark is centred on what the eye sees, its box, not on its stem.
    g.save(); g.translate(540 - 19 * 5.4, 0); g.scale(5.4, 5.4); g.lineCap = "round"; const fork = new Path2D("M11 4 L11 16 Q11 21 16 21 Q21 21 21 16 L21 4 M16 21 L16 29 M22 23 L27 29"); g.strokeStyle = "rgba(4,5,10,.94)"; g.lineWidth = 6.5; g.stroke(fork); g.strokeStyle = "#00D4AA"; g.lineWidth = 2.6; g.stroke(fork); g.restore();
    g.textAlign = "center"; g.textBaseline = "alphabetic"; g.lineJoin = "round"; put(rest.length ? first : "", 268, 80, 560, "Geist", "#fff"); put((rest.length ? rest : [first]).join(" ").toUpperCase(), 490, 200, 400, "Anton", "#fff"); put(say0, 610, 76, 680, "Geist", GOLD); put(more, 704, 50, 560, "Geist", "#fff"); }), 1080, 800); };
  const ending = list.find((b) => b.name === "end"), [first, ...rest] = brand.split(" ");

  function marks(t, b) {
    const k = (t - b.at) / b.len;
    // Where each cursor is, in the 1080 by 1920 frame. It works: it holds, cuts, drags, then leaves.
    const P = { bricks: [[[0, [712, 600]], [0.3, [700, 660]], [0.62, [704, 640]], [1, [640, 760]]], [[0, [70, 1215]], [0.34, [90, 1120]], [0.64, [76, 1140]], [1, [84, 1040]]], [[0, [480, 1230]], [0.38, [440, 1170]], [0.66, [456, 1185]], [1, [420, 1090]]]] };
    hands.forEach((m, i) => {
      let x = -999, y = 0, s = 1;
      if (P[b.name]) [x, y] = flow(P[b.name][i], k);
      if (b.name === "razor") { const [lx, ly, a] = slabs.LINES[i], q = (k - [0.03, 0.2, 0.37][i]) / 0.11, g = mix(-11, 11, clamp(q)), dx = -Math.sin(a) * g, dy = Math.cos(a) * g; x = 540 + (lx + dx) * 120; y = 960 - (ly + dy) * 120; s = 1.15; if (q > 1.7 || q < -0.15) x = -999; }
      if (b.name === "mac" || b.name === "screen" || b.name === "show") { const e = out((t - b.at - 0.1 - i * 0.07) / 0.5), a = t * 1.6 + i * 2.1; x = mix([1300, -300, 1300][i], [690, 90, 470][i] + Math.cos(a) * 46, e); y = mix([500, 1500, 1900][i], [700, 1010, 1190][i] + Math.sin(a * 1.3) * 60, e); if (b.name === "show" && !b.p?.hands) x = -999; }
      m.visible = x > -700; m.position.set(x + 190, y + 90, 1); m.scale.setScalar(s);
    });
    titles.forEach(({ b: own0, m }) => { const s = t - own0.at, on = s >= 0 && s < own0.len, e = out(s / 0.16), bye = own0.name === "bricks" ? 1 : 1 - ease((s - own0.len + 0.07) / 0.07); m.visible = on; m.material.opacity = bye; m.position.set(540, own0.name === "bricks" ? 408 : 392, 2); m.scale.setScalar(mix(own0.name === "bricks" ? 1.06 : 1.16, 1, e)); });
    if (logo) { const s = t - ending.at - ending.len * 0.34, e = out(s / 0.2); logo.visible = s > 0; logo.material.opacity = clamp(s / 0.06); logo.position.set(540, 1120, 3); logo.scale.setScalar(mix(1.5, 1, e) * 0.9); }
  }

  // ---- joining the worlds ----
  const SUB = best ? 6 : 1, kind = { type: THREE.HalfFloatType, samples: best ? 4 : 2 }, rt = () => new THREE.WebGLRenderTarget(PX, PY, kind), one = rt(), a = rt(), b = rt(), c = rt();
  const sum = flat("precision highp float; varying vec2 p; uniform sampler2D map; uniform float w; void main(){ gl_FragColor = vec4(texture2D(map, vec2(p.x, 1. - p.y)).rgb * w, 1.); }", { map: { value: null }, w: { value: 1 } });
  sum.scene.children[0].material.blending = THREE.CustomBlending; Object.assign(sum.scene.children[0].material, { blendSrc: THREE.OneFactor, blendDst: THREE.OneFactor, transparent: true });
  const end = flat(`precision highp float; varying vec2 p; uniform sampler2D A, B; uniform float k, kind, fold, t, punchIn; float hash(vec2 q){ q = fract(q * vec2(123.34, 456.21)); q += dot(q, q + 45.32); return fract(q.x * q.y); }
    vec3 get(sampler2D s, vec2 q){ return texture2D(s, vec2(q.x, 1. - q.y)).rgb; }
    vec3 rush(sampler2D s, vec2 q, float z, float blur){ vec3 o = vec3(0.); float j = hash(p * 931. + t); for (int i = 0; i < 12; i++) { float f = z * (1. + blur * (float(i) + j) / 12.); vec2 u = (q - .5) / f + .5; u = abs(mod(u + 1., 2.) - 1.); o += get(s, u); } return o / 12.; }
    void main(){ vec2 q = p; if (fold > .5) { vec2 v = (q - .5) * vec2(1., 1.7778); float r = length(v), an = atan(v.y, v.x) + t * .9, w = 6.28318 / fold; an = abs(mod(an, w) - w * .5); v = vec2(cos(an), sin(an)) * r * .95; q = v / vec2(1., 1.7778) + .5; q = abs(mod(q + 1., 2.) - 1.); }
      vec3 o; if (k >= 1.) o = punchIn > .001 ? rush(B, q, 1. + punchIn, punchIn * .6) : get(B, q);
      else if (kind < .5) { float e = k * k * (3. - 2. * k); o = mix(rush(A, q, 1. + e * 2.2, .25 + e * .7), rush(B, q, mix(.55, 1., e), (1. - e) * .5), smoothstep(.38, .62, k)); }
      else if (kind < 1.5) { o = mix(get(A, q), get(B, q), step(.34, k)); o = mix(o, vec3(1., .97, .92), pow(1. - abs(k - .34) / .66, 3.) * step(.12, k)); }
      else { vec2 m = vec2(k * k * (3. - 2. * k), 0.); vec3 s1 = vec3(0.); for (int i = 0; i < 10; i++) { float j = (float(i) + hash(p * 77. + t)) / 10. * .16 * sin(k * 3.14159); vec2 u = q + m + vec2(j, 0.); s1 += u.x < 1. ? get(A, u) : get(B, u - vec2(1., 0.)); } o = s1 / 10.; }
      o += (hash(p * vec2(1080., 1920.) + fract(t)) - .5) * .022; gl_FragColor = vec4(o, 1.); }`, { A: { value: a.texture }, B: { value: b.texture }, k: { value: 1 }, kind: { value: 0 }, fold: { value: 0 }, t: { value: 0 }, punchIn: { value: 0 } });
  const JOIN = { layers: [0, 0.16], lanes: [0, 0.18], feed: [0, 0.16], repos: [1, 0.08], card: [2, 0.14], bricks: [0, 0.2], razor: [1, 0.1], sun: [1, 0.12], dots: [0, 0.2], mac: [0, 0.22], prompt: [0, 0.18], mistake: [1, 0.06], tunnel: [0, 0.16], screen: [0, 0.26], show: [2, 0.01], end: [0, 0.24] };

  function world(beat, t, target) {
    const put = (at, to) => { const [scene, cam, behind] = DRAW[beat.name].draw(at, beat, list); renderer.setRenderTarget(to); renderer.autoClear = false; renderer.clear(); if (behind) { renderer.render(behind, flatCam); renderer.clearDepth(); } renderer.render(scene, cam || flatCam); renderer.autoClear = true; };
    if (SUB === 1 || beat.name === "sun") { put(t, target); return; }
    // A real shutter: several moments of one frame, added up.
    renderer.setRenderTarget(target); renderer.setClearColor("#000000", 1); renderer.clear();
    for (let i = 0; i < SUB; i += 1) { put(t + ((i + 0.5) / SUB - 0.5) * 0.0125, one); sum.u.map.value = one.texture; sum.u.w.value = 1 / SUB; renderer.setRenderTarget(target); renderer.autoClear = false; renderer.render(sum.scene, flatCam); renderer.autoClear = true; }
  }

  function draw(time) {
    const t = clamp(time, 0, dur); useCut(Math.min(t, lastCut - 0.001));
    const i = Math.max(0, list.findLastIndex((x) => t >= x.at)), now = list[i], [how, long] = i ? JOIN[now.name] || [0, 0.16] : [0, 0], k = i ? clamp((t - now.at) / long) : 1;
    world(now, t, b); if (k < 1) world(list[i - 1], t, a);
    const q = (t - now.at) / now.len; end.u.k.value = k; end.u.kind.value = how; end.u.t.value = t; end.u.fold.value = now.name === "tunnel" && q > 0.5 && q < 0.86 ? (q < 0.68 ? 6 : 8) : 0; end.u.punchIn.value = now.name === "bricks" && !now.p?.stay ? 0.12 * pulse(q, 0.82, 1.2, 0.05, 0.1) : 0;
    renderer.setRenderTarget(c); renderer.render(end.scene, flatCam); marks(t, now); renderer.setRenderTarget(null);
    renderer.render(end.scene, flatCam); renderer.autoClear = false; renderer.clearDepth(); renderer.render(over, flatCam); renderer.autoClear = true;
  }
  const fonts = () => Promise.all([font(99, 400, "Anton"), font(99, 400, "'Instrument Serif'"), font(99, 680), font(99, 500, "'Geist Mono'")].map((f) => document.fonts.load(f, "AZaz09"))).then(() => { drawings.forEach((go) => go()); dress(); });
  return { draw, compile: () => fonts().then(() => Promise.all(list.map((x) => { const r = DRAW[x.name].draw(x.at + x.len / 2, x, list); return renderer.compileAsync(r[0], r[1] || flatCam); }))), renderer };
}
