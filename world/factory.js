// The reel factory: three robot arms build the speaker's video on the keys of a Mac.
// The page passes in beats (clips on the timeline), so any agent can direct this set live.
import * as THREE from "three";
import { RoomEnvironment } from "three/addons/environments/RoomEnvironment.js";
import { RoundedBoxGeometry } from "three/addons/geometries/RoundedBoxGeometry.js";
import { clamp, drawn, ease, flow, font, keyed, mix, out, pulse, rand, step } from "./kit.js";
import { makeArm } from "./arm.js";
import { ready, videoMap } from "./shared.js";
import { makeMac, SCREEN } from "./mac.js";

const W = 4.5, H = 8, BASE = 0.55, MID = BASE + H / 2, FOV = 30, FILL = H / 2 / Math.tan((FOV * Math.PI) / 360);
const INK = "#fff4e6", RED = "#e8432f", GOLD = "#f6b93b";
const REST = { claude: [-6.4, 6.4, 5.4, 0.3, -1, 0, 0], codex: [1.2, 10.9, -3.2, 0, -0.6, 1, 0], antigravity: [6.4, 6.2, 5.2, -0.3, -1, 0, 0] };

const block = (w, h, d, mat, r = 0.06) => { const m = new THREE.Mesh(new RoundedBoxGeometry(w, h, d, 3, r), mat); m.castShadow = m.receiveShadow = true; return m; };
const flatMat = (o) => new THREE.MeshBasicMaterial({ toneMapped: false, ...o });

/** The speaker: unlit so skin stays true, with a thin light edge from the lamp, clipped to the panel's sides. */
function speakerMaterial() {
  return new THREE.ShaderMaterial({
    transparent: true, depthWrite: false, toneMapped: false,
    uniforms: { map: { value: null }, lamp: { value: 0 }, dim: { value: 1 }, texel: { value: new THREE.Vector2(1 / 1400, 1 / 1400) }, side: { value: 99 }, foot: { value: -99 }, edge: { value: new THREE.Color(GOLD) } },
    vertexShader: "varying vec2 vUv; varying vec3 vAt; void main(){ vUv=uv; vAt=(modelMatrix*vec4(position,1.)).xyz; gl_Position=projectionMatrix*viewMatrix*vec4(vAt,1.); }",
    fragmentShader: `uniform sampler2D map; uniform float lamp,dim,side,foot; uniform vec2 texel; uniform vec3 edge; varying vec2 vUv; varying vec3 vAt;
      void main(){ vec4 c=texture2D(map,vUv); float up=texture2D(map,vUv+texel*vec2(1.5,3.5)).a; float rim=clamp(c.a-up,0.,1.);
        vec3 col=c.rgb*dim+edge*rim*lamp*.75; float a=c.a*smoothstep(side,side-.05,abs(vAt.x))*smoothstep(foot,foot+.03,vAt.y);
        if(a<.004) discard; gl_FragColor=vec4(col,a);
      }`,
  });
}

function glowMap() {
  return drawn(256, 256, (g) => { const r = g.createRadialGradient(128, 128, 0, 128, 128, 128); r.addColorStop(0, "rgba(255,255,255,1)"); r.addColorStop(0.25, "rgba(255,255,255,.42)"); r.addColorStop(1, "rgba(255,255,255,0)"); g.fillStyle = r; g.fillRect(0, 0, 256, 256); });
}

function endCard(brand, line) {
  return drawn(1400, 1180, (g, w) => {
    g.save(); g.translate(w / 2 - 176, 40); g.scale(11, 11); g.lineCap = "round"; g.strokeStyle = "#00D4AA";
    g.lineWidth = 2.5; g.stroke(new Path2D("M11 4 L11 16 Q11 21 16 21 Q21 21 21 16 L21 4 M16 21 L16 29")); g.lineWidth = 2; g.stroke(new Path2D("M22 23 L27 29")); g.restore();
    g.textAlign = "center"; g.fillStyle = INK;
    const [first, ...rest] = brand.split(" ");
    g.font = font(120, 700); g.fillText(first, w / 2, 520);
    g.letterSpacing = "-8px"; g.font = font(232, 850); g.fillText(rest.join(" "), w / 2, 740);
    g.letterSpacing = "0px"; g.font = font(96, 560); g.fillStyle = GOLD; g.fillText(line, w / 2, 920);
  });
}

export function factory({ canvas, beats, cuts, bricks, stills, screen, dur, brand }) {
  const best = window.top === window;
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: true, powerPreference: "high-performance" });
  renderer.setPixelRatio(1); renderer.setSize(canvas.width, canvas.height, false);
  renderer.shadowMap.enabled = true; renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  renderer.toneMapping = THREE.ACESFilmicToneMapping; renderer.toneMappingExposure = 1.05;
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(FOV, canvas.width / canvas.height, 0.5, 300);
  scene.background = new THREE.Color(0x0a0504); scene.fog = new THREE.Fog(0x0a0504, 46, 120);
  scene.environment = new THREE.PMREMGenerator(renderer).fromScene(new RoomEnvironment(), 0.04).texture;
  scene.environmentIntensity = 0.34;

  const dome = new THREE.Mesh(new THREE.SphereGeometry(140, 48, 32), new THREE.ShaderMaterial({ side: THREE.BackSide, depthWrite: false, fog: false, toneMapped: false,
    vertexShader: "varying vec3 d; void main(){ d=normalize(position); gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.); }",
    fragmentShader: `varying vec3 d; void main(){ float h=clamp(d.y*1.5+.12,0.,1.); vec3 c=mix(vec3(.115,.03,.016),vec3(.012,.006,.006),pow(h,.55)); c+=vec3(.20,.05,.018)*pow(max(0.,1.-length(d.xy-vec2(-.5,.1))*1.3),2.); c+=vec3(.16,.085,.02)*pow(max(0.,1.-length(d.xy-vec2(.55,.16))*1.4),2.); gl_FragColor=vec4(c,1.);
      #include <colorspace_fragment>
      }` })); scene.add(dome);
  const spot = (color, x, y, z, power, angle, shadow) => {
    const l = new THREE.SpotLight(color, power, 0, angle, 0.7, 1.2); l.position.set(x, y, z); l.target.position.set(0, 4, 0);
    if (shadow) { l.castShadow = true; l.shadow.mapSize.set(best ? 4096 : 2048, best ? 4096 : 2048); l.shadow.bias = -0.0004; l.shadow.normalBias = 0.03; l.shadow.radius = 5; l.shadow.camera.near = 5; l.shadow.camera.far = 70; }
    scene.add(l, l.target); return l;
  };
  const glow = glowMap();
  Array.from({ length: 46 }).forEach((_, i) => { const a = (rand(i) - 0.5) * 2.6, r = 62 + rand(i, 1) * 40, s = new THREE.Sprite(new THREE.SpriteMaterial({ map: glow, color: [0xff7a3a, 0xffc46a, 0xe8432f, 0xfff0d8][i % 4], opacity: 0.1 + rand(i, 3) * 0.28, blending: THREE.AdditiveBlending, depthWrite: false, fog: false, toneMapped: false })); s.position.set(Math.sin(a) * r, 1 + rand(i, 2) * 34, -Math.cos(a) * r); s.scale.setScalar(2.5 + rand(i, 4) * 7); scene.add(s); });
  const dust = Array.from({ length: 90 }, (_, i) => { const s = new THREE.Sprite(new THREE.SpriteMaterial({ map: glow, color: 0xffd9a0, opacity: 0.5, blending: THREE.AdditiveBlending, depthWrite: false, toneMapped: false })); s.userData = [(rand(i, 5) - 0.5) * 30, rand(i, 6) * 18, (rand(i, 7) - 0.3) * 20]; s.scale.setScalar(0.04 + rand(i, 8) * 0.07); scene.add(s); return s; });
  const key = spot(0xffe2bd, 13, 25, 20, 210, 0.62, true);
  spot(0xff4a2a, -20, 12, -3, 170, 0.7); spot(0xffb24a, 20, 9, -5, 130, 0.7);
  const wall = new THREE.PointLight(0xffe9d2, 0, 60, 1.1); wall.position.set(0, 12, -5); scene.add(wall);
  const alarm = new THREE.PointLight(0xff1f0c, 0, 40, 1.2); alarm.position.set(4, 5, 6); scene.add(alarm);

  const find = (name) => beats.find((b) => b.fx === name);
  const at = (name, k, other) => { const b = find(name); return b ? b.at + b.len * k : other; };
  const NEVER = dur + 100;
  const T = {
    light: at("factory-light", 0, NEVER), lightEnd: at("factory-light", 1, NEVER + 1), build: at("factory-build", 0, NEVER), built: at("factory-build", 1, NEVER + 1),
    mac: at("factory-mac", 0, NEVER), macEnd: at("factory-mac", 1, NEVER + 1), prompt: at("factory-prompt", 0, NEVER), promptEnd: at("factory-prompt", 1, NEVER + 1),
    bad: at("factory-mistake", 0, NEVER), badEnd: at("factory-mistake", 1, NEVER + 1), clips: at("factory-clips", 0, NEVER), clipsEnd: at("factory-clips", 1, NEVER + 1),
    screen: at("factory-screen", 0, NEVER), screenEnd: at("factory-screen", 1, NEVER + 1), end: at("factory-end", 0, NEVER),
  };

  const screenMap = screen ? videoMap(screen) : drawn(64, 36, (g, w, h) => { g.fillStyle = "#1b0f0b"; g.fillRect(0, 0, w, h); });
  const mac = makeMac(screenMap); scene.add(mac.group);
  const arms = { claude: makeArm("CLAUDE", 0xd9653b, [-6.3, 0.34, 1.7]), codex: makeArm("CODEX", 0xf3efe8, [0, 0.34, -5]), antigravity: makeArm("ANTIGRAVITY", 0x2f74f2, [6.3, 0.34, 1.7]) };
  Object.values(arms).forEach((a) => scene.add(a.group));

  // The panel the speaker lives in.
  const panel = new THREE.Group(); panel.position.set(0, MID, 0); scene.add(panel);
  const shell = block(W + 0.34, H + 0.34, 0.34, new THREE.MeshPhysicalMaterial({ color: 0x1a1413, roughness: 0.25, metalness: 0.7, clearcoat: 1 }), 0.15);
  shell.position.z = -0.2; panel.add(shell);
  const sky = drawn(512, 910, (g, w, h) => { const s = g.createLinearGradient(0, 0, 0, h); s.addColorStop(0, "#ffd88a"); s.addColorStop(0.42, "#f2913c"); s.addColorStop(1, "#8e2415"); g.fillStyle = s; g.fillRect(0, 0, w, h); const r = g.createRadialGradient(w / 2, 150, 10, w / 2, 150, 430); r.addColorStop(0, "rgba(255,250,232,1)"); r.addColorStop(0.25, "rgba(255,236,186,.7)"); r.addColorStop(1, "rgba(255,210,120,0)"); g.fillStyle = r; g.fillRect(0, 0, w, h); });
  const back = new THREE.Mesh(new THREE.PlaneGeometry(W, H), flatMat({ map: sky })); back.position.z = -0.02; panel.add(back);
  const trim = new THREE.Mesh(new THREE.TorusGeometry(1, 0.02, 8, 4), flatMat({ color: GOLD })); trim.visible = false; panel.add(trim);

  // The raw footage, as tiles the arms take away.
  const COLS = 4, LINES = 7, roomMat = flatMat({ side: THREE.DoubleSide });
  const tiles = Array.from({ length: COLS * LINES }, (_, i) => {
    const c = i % COLS, r = Math.floor(i / COLS), geo = new THREE.PlaneGeometry(W / COLS, H / LINES), m = new THREE.Mesh(geo, roomMat);
    m.userData = { c, r, home: [(c + 0.5) * (W / COLS) - W / 2, H / 2 - (r + 0.5) * (H / LINES)], uv: geo.attributes.uv.array.slice() }; panel.add(m);
    return m;
  });
  const person = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), speakerMaterial()); person.renderOrder = 4; scene.add(person);

  cuts.forEach((c) => { c.room = videoMap(c.video); c.self = c.cut ? videoMap(c.cut) : null; });
  let shown = null;
  function useCut(t) {
    const c = cuts.find((x) => t >= x.at && t < x.at + x.len) || (t < cuts[0]?.at ? cuts[0] : cuts[cuts.length - 1]);
    if (!c) return null;
    if (ready(c.video)) c.room.needsUpdate = true;
    if (c.self && ready(c.cut)) c.self.needsUpdate = true;
    if (c !== shown) {
      shown = c; roomMat.map = c.room; roomMat.needsUpdate = true; person.material.uniforms.map.value = c.self; person.visible = Boolean(c.self);
      tiles.forEach((m) => {
        const uv = m.geometry.attributes.uv;
        for (let i = 0; i < uv.count; i += 1) {
          const fx = (m.userData.c + m.userData.uv[i * 2]) / COLS, fy = (m.userData.r + 1 - m.userData.uv[i * 2 + 1]) / LINES;
          uv.setXY(i, (fx - c.shot.x) / c.shot.w, 1 - (fy - c.shot.y) / c.shot.h);
        }
        uv.needsUpdate = true;
      });
    }
    return c;
  }

  // The lamp Codex brings in: daylight.
  const lamp = new THREE.Group(); scene.add(lamp);
  lamp.add(block(0.9, 0.5, 0.5, new THREE.MeshStandardMaterial({ color: 0x1b1715, roughness: 0.4, metalness: 0.6 })));
  const bulb = new THREE.Mesh(new THREE.SphereGeometry(0.72, 48, 32), flatMat({ color: 0xfff3d2 })); bulb.position.y = -0.75; lamp.add(bulb);
  const halo = new THREE.Sprite(new THREE.SpriteMaterial({ map: glow, color: 0xffcf7a, blending: THREE.AdditiveBlending, depthWrite: false, toneMapped: false })); halo.position.y = -0.75; lamp.add(halo);
  const sun = new THREE.PointLight(0xffd79a, 0, 50, 1.1); sun.position.y = -0.8; lamp.add(sun);

  // The timeline wall: the real clips of this film, as glass bricks.
  const shade = { video: 0x1248c8, graphics: 0xc43616, captions: 0xd98a08, sound: 0xcfc2b0, music: 0xa31d14 }, rows = { video: [0.95, 0.5], graphics: [1.52, 0.42], captions: [2, 0.34], sound: [2.4, 0.26], music: [2.4, 0.26] };
  const wallZ = 3, wide = 6.6, brickX = (s) => -wide / 2 + (s / dur) * wide;
  const tag = (text, shape, track) => drawn(Math.round(128 * Math.max(1, shape)), 128, (g, w, h) => { g.fillStyle = track === "sound" || track === "captions" ? "#1b0f0b" : INK; g.font = font(72, 750); g.textBaseline = "middle"; if (g.measureText(text).width <= w - 24) g.fillText(text, 16, h / 2 + 4); });
  const strip = (b) => { const map = new THREE.TextureLoader().load(b.strip); map.colorSpace = THREE.SRGBColorSpace; map.repeat.set(b.part[1], 1); map.offset.set(b.part[0], 0); return map; };
  const wallBricks = bricks.slice(0, 60).map((b, i) => {
    const [y, h] = rows[b.track], w = Math.max(0.09, (b.len / dur) * wide - 0.05);
    const m = block(w, h, 0.42, new THREE.MeshPhysicalMaterial({ color: shade[b.track], roughness: 0.2, metalness: 0.2, clearcoat: 1, clearcoatRoughness: 0.08, emissive: shade[b.track], emissiveIntensity: 0.1 }), 0.07);
    m.userData = { home: [brickX(b.at + b.len / 2), y, wallZ], from: [(brickX(b.at + b.len / 2) < 0 ? -1 : 1) * (8 + rand(i) * 8), 0.6 + rand(i, 1) * 2.4, 4 + rand(i, 2) * 5], k: i / Math.max(1, bricks.length) }; scene.add(m);
    if (w > 0.2) {
      const face = new THREE.Mesh(new THREE.PlaneGeometry(w - 0.08, h - 0.08), flatMat({ transparent: true, map: b.strip ? strip(b) : tag(b.track === "music" ? "Music" : b.name, w / h, b.track) })); face.position.z = 0.218; m.add(face);
    }
    return m;
  });
  const rail = block(wide + 0.5, 0.2, 1, new THREE.MeshStandardMaterial({ color: 0x2b2321, roughness: 0.3, metalness: 0.9 }), 0.08); scene.add(rail);
  const needle = new THREE.Mesh(new THREE.BoxGeometry(0.035, 2.2, 0.05), flatMat({ color: 0xffffff })); scene.add(needle);

  // The prompt, typed onto glass.
  const said = find("factory-prompt")?.text || "", promptMap = drawn(1600, 400, () => {});
  let typed = -1;
  const slab = new THREE.Group(); scene.add(slab);
  slab.add(block(6, 1.5, 0.14, new THREE.MeshStandardMaterial({ color: 0x100907, roughness: 0.85, metalness: 0, envMapIntensity: 0.3 }), 0.07));
  const words = new THREE.Mesh(new THREE.PlaneGeometry(5.9, 1.475), flatMat({ map: promptMap, transparent: true })); words.position.z = 0.08; slab.add(words);
  function type(count) {
    if (count === typed) return;
    typed = count;
    promptMap.repaint((g, w, h) => {
      g.font = font(104, 700); g.textBaseline = "middle"; g.fillStyle = GOLD; g.fillText("›", 60, 132); g.fillStyle = INK;
      const lines = [""]; for (const word of said.split(" ")) { if (g.measureText(`${lines.at(-1)} ${word}`).width > w - 230) lines.push(""); lines[lines.length - 1] += `${lines.at(-1) ? " " : ""}${word}`; }
      let left = count; lines.slice(0, 2).forEach((l, i) => { const part = l.slice(0, Math.max(0, left)); left -= l.length + 1; g.fillText(part, 150, 132 + i * 140); if (left < 0 || i === lines.length - 1) { if (part || i === 0) { g.fillStyle = RED; g.fillRect(162 + g.measureText(part).width, 84 + i * 140, 16, 96); g.fillStyle = INK; } left = -999; } });
    });
  }

  // Cards made of real pictures from the take.
  const sheet = stills ? new THREE.TextureLoader().load(stills) : null;
  if (sheet) { sheet.colorSpace = THREE.SRGBColorSpace; sheet.anisotropy = 8; }
  const card = (i, h) => {
    const g = new THREE.Group(), w = (h * 9) / 16; g.add(block(w + 0.16, h + 0.16, 0.14, new THREE.MeshPhysicalMaterial({ color: 0xf4ece0, roughness: 0.3, clearcoat: 0.6 }), 0.07));
    for (const s of [1, -1]) { const geo = new THREE.PlaneGeometry(w, h), uv = geo.attributes.uv; for (let k = 0; k < uv.count; k += 1) uv.setX(k, (i + uv.getX(k)) / 8); const p = new THREE.Mesh(geo, flatMat({ map: sheet, color: 0xf2f2f2 })); p.position.z = s * 0.075; p.rotation.y = s < 0 ? Math.PI : 0; g.add(p); }
    scene.add(g); return g;
  };
  const ring = Array.from({ length: 8 }, (_, i) => card(i, 2.7)), wrong = card(5, 2.9);
  const ember = new THREE.Sprite(new THREE.SpriteMaterial({ map: glow, color: 0xff3a1e, blending: THREE.AdditiveBlending, depthWrite: false, toneMapped: false })); scene.add(ember);

  const paper = drawn(1280, 768, (g, w, h) => {
    const base = g.createLinearGradient(0, h, w, 0); base.addColorStop(0, "#2a0710"); base.addColorStop(0.5, "#5b1418"); base.addColorStop(1, "#1a0a1c"); g.fillStyle = base; g.fillRect(0, 0, w, h);
    g.filter = "blur(46px)"; [["#e8432f", 0.28, 0.62, 0.34], ["#f6a23b", 0.56, 0.44, 0.24], ["#ff7a45", 0.76, 0.7, 0.26], ["#7a1f5c", 0.14, 0.24, 0.3], ["#ffd28a", 0.62, 0.3, 0.1]].forEach(([c, x, y, q]) => { g.globalAlpha = 0.75; g.fillStyle = c; g.beginPath(); g.ellipse(x * w, y * h, q * w, q * h * 0.55, -0.6, 0, 7); g.fill(); });
  });
  const desktop = new THREE.Mesh(new THREE.PlaneGeometry(SCREEN.w, SCREEN.h), flatMat({ map: paper, transparent: true })); desktop.position.set(0, SCREEN.h / 2 + 0.8, 0.1); mac.lid.add(desktop);
  const line = find("factory-end")?.text || "Watch it build.";
  const title = new THREE.Mesh(new THREE.PlaneGeometry(11.4, 9.61), flatMat({ transparent: true, map: endCard(brand, line) })); title.position.set(0, 13.9, 0.14); mac.lid.add(title);

  // Hands: [seconds, [x, y, z, way x, way y, way z, grip]].
  const tip = (n, t) => keyed(hands[n], t), side = W / 2 + 0.1;
  const brickAt = (i) => wallBricks[Math.min(wallBricks.length - 1, i)]?.userData.home || [0, 1, wallZ];
  const nearest = (x) => wallBricks.reduce((a, m, i) => (Math.abs(m.userData.home[0] - x) < Math.abs(wallBricks[a].userData.home[0] - x) ? i : a), 0);
  const lay = (when, x) => { const h = brickAt(nearest(x)), s = Math.sign(x); return [[when - 0.5, [h[0] + s * 2.6, 4.6, 5.4, 0, -1, 0, 1]], [when, [h[0], h[1] + 0.34, wallZ, 0, -1, 0, 1]], [when + 0.14, [h[0], h[1] + 0.34, wallZ, 0, -1, 0, 0.2]], [when + 0.5, [h[0] + s * 2.8, 4.8, 5.2, 0, -1, 0, 0]]]; };
  const span = T.built - T.build;
  const order = (list) => list.filter((k) => k[0] < NEVER).sort((a, b) => a[0] - b[0]);
  const drop = T.bad + (T.badEnd - T.bad) * 0.16, hit = T.bad + (T.badEnd - T.bad) * 0.5, undo = hit + 0.2, fixed = T.badEnd;
  const shelf = [3.55, 4.4, 1.3];
  const hands = {
    claude: order([[-1, [-5.2, 7.6, 3.4, 1, -0.2, -0.2, 0]], [0, [-3.1, 6.5, 1.3, 1, -0.1, -0.1, 0]], [0.24, [-side + 0.42, 6.3, 0.12, 1, 0, 0, 0.35]], [0.36, [-side + 0.4, 6.3, 0.1, 1, 0, 0, 0.8]], [1.3, [-side + 0.4, 6.3, 0.1, 1, 0, 0, 0.8]], [1.7, [-3.6, 6.6, 0.9, 1, 0, 0, 0]], [T.light - 0.1, REST.claude], ...lay(T.build + span * 0.3, -2.6), ...lay(T.build + span * 0.8, -1.9), [T.prompt - 0.95, REST.claude], [T.prompt - 0.5, [-5.6, 11, 2.6, 1, 0.3, 0, 0.9]], [T.prompt + 0.02, [-2.35, 10.05, 1.5, 1, 0.12, 0, 0.9]], [T.promptEnd, [-2.35, 10.05, 1.5, 1, 0.12, 0, 0.9]], [T.promptEnd + 0.45, [-6.2, 8.6, 4, 0.6, -1, 0, 0]], [T.screen, REST.claude], [T.end + 0.6, [-4.2, 5.2, 4.2, 0.5, 0.9, 0.1, 0.1]]]),
    antigravity: order([[-1, [5.4, 4.2, 3.6, -1, 0.2, -0.2, 0]], [0.14, [3.2, 3.2, 1.3, -1, 0.1, 0, 0]], [0.42, [side - 0.4, 3, 0.1, -1, 0, 0, 0.8]], [1.55, [side - 0.4, 3, 0.1, -1, 0, 0, 0.8]], [1.85, [3.8, 3.4, 1, -1, 0, 0, 0]], [T.light, REST.antigravity], ...lay(T.build + span * 0.45, 1.9), ...lay(T.build + span * 0.95, 2.7), [T.bad - 0.85, [7.4, 4.4, 5.4, 0, -1, 0, 1]], [T.bad - 0.1, [2.9, 8.9, 2.9, 0, -1, 0, 1]], [drop, [2.8, 9, 2.8, 0, -1, 0, 1]], [drop + 0.1, [2.8, 9.2, 2.8, 0, -1, 0, 0]], [undo, [4.6, 9.4, 3, -0.2, -1, 0, 0]], [fixed, [shelf[0], shelf[1] + 1.62, shelf[2], 0, -1, 0, 0.9]], [fixed + 0.5, [6.6, 8.2, 3.4, -0.3, -1, 0, 0]], [T.screen, REST.antigravity], [T.end + 0.6, [4.2, 5.2, 4.2, -0.5, 0.9, 0.1, 0.1]]]),
    codex: order([[-1, REST.codex], [T.light - 0.9, [2.6, 11.6, -3, 0, -0.7, 0.8, 0.9]], [T.light + 0.35, [0, 11.25, 0.1, 0, -1, 0.15, 0.9]], [T.mac - 0.4, [0, 11.25, 0.1, 0, -1, 0.15, 0.9]], [T.prompt - 0.5, [3.6, 11.9, -1.4, 0.3, -1, 0.1, 0.9]], [T.clips + 0.2, [3.6, 11.9, -1.4, 0.3, -1, 0.1, 0.9]], [T.clipsEnd + 0.2, [-3.9, 11.4, -2, -0.3, -1, 0.1, 0.9]], [T.screenEnd, [-3.9, 11.4, -2, -0.3, -1, 0.1, 0.9]], [T.end + 0.7, [-4.5, 9.5, -1.6, -0.3, -1, 0.1, 0.9]]]),
  };

  // The one camera: [seconds, [position, where it looks]]. It never stops and never cuts.
  const shots = order([
    [0, [0, MID, FILL * 0.985, 0, MID, 0]], [0.3, [-0.1, MID, FILL * 0.96, 0, MID, 0]], [1.2, [-6.4, 6.9, 22, 0, 5, 0]],
    [T.light - 0.5, [-9.5, 5.2, 19.5, 0, 5, 0]], [T.light + 0.5, [-4.4, 3.6, 18.6, 0, 5.9, 0]],
    [T.build + span * 0.35, [3.6, 3.9, 16.2, 0, 4.7, 0.6]], [T.build + span * 0.85, [8.6, 7, 17.4, 0, 4.9, 0.6]],
    [T.macEnd - 0.15, [6, 22, 37, 0, 6.6, -2]], [T.prompt + (T.promptEnd - T.prompt) * 0.55, [-2.6, 7.9, 20.8, 0, 6.45, 0]],
    [hit, [3.2, 5.4, 20.6, 0.6, 4.7, 0.6]], [T.clips + (T.clipsEnd - T.clips) * 0.35, [9.4, 6.4, 20.4, 0, 5.2, 0]], [T.clipsEnd, [4.8, 9.6, 21.5, -1.4, 8, -4]],
    [T.screen + (T.screenEnd - T.screen) * 0.45, [-1.5, 12.2, 15.5, -3.4, 11.5, -10]], [T.screenEnd - 0.1, [12.3, 11.7, 14, 13.25, 10.45, -11.1]],
    [T.end + 0.95, [0.9, 10.7, 42.5, 0, 10.2, 0]], [dur, [-0.8, 10.4, 40.5, 0, 10.2, 0]],
  ]);

  const put = (m, p, r, s = 1) => { m.position.set(...p); if (r) m.rotation.set(...r); m.scale.setScalar(Math.max(0.0001, s)); m.visible = s > 0.001; };

  function draw(time) {
    const t = clamp(time, 0, dur), cut = useCut(t), last = cuts.length ? cuts[cuts.length - 1].at + cuts[cuts.length - 1].len : dur, off = last < dur ? step(t, last - 0.16, last - 0.02) : 0, lit = step(t, T.light - 0.1, T.light + 0.45) * (1 - off), on = step(t, T.mac - 0.1, T.mac + 0.45), ended = step(t, T.end - 0.05, T.end + 0.5);
    if (screen && ready(screen)) screenMap.needsUpdate = true;
    const v = flow(shots, t), shake = pulse(t, hit - 0.02, hit + 0.34, 0.03, 0.3);
    camera.position.set(v[0] + Math.sin(t * 61) * 0.09 * shake, v[1] + Math.cos(t * 73) * 0.13 * shake, v[2]); camera.lookAt(v[3], v[4], v[5]);

    dust.forEach((s, i) => { const [x, y, z] = s.userData; s.position.set(x + Math.sin(t * 0.35 + i) * 1.2, (y + t * 0.35) % 18, z + Math.cos(t * 0.3 + i * 2) * 1.2); s.material.opacity = 0.16 + 0.34 * lit; });

    // Footage tiles leave one by one, then he stands free and grows past the frame.
    const leave = T.light - 0.75;
    tiles.forEach((m, i) => {
      const { c, r, home } = m.userData, k = ease((t - leave - (r * 0.045 + Math.abs(c - 1.5) * 0.05 + rand(i) * 0.12)) / 0.85), s = c < 2 ? -1 : 1;
      m.visible = k < 0.999; m.position.set(home[0] + s * k * (5 + rand(i, 1) * 7), home[1] + k * (2 + rand(i, 2) * 7), 0.012 + k * (4 - rand(i, 3) * 12)); m.rotation.set(k * (rand(i, 4) - 0.5) * 9, s * k * 4, k * (rand(i, 5) - 0.5) * 5); m.scale.setScalar(1 - k * 0.55);
    });
    if (cut?.self) {
      const k = step(t, leave + 0.1, T.light + 0.5), grow = mix(1, 1.36, k), p = cut.person, cx = (p.x + p.w / 2 - 0.5) * W, cy = (0.5 - p.y - p.h / 2) * H, face = (cut.face - 0.5) * W;
      person.scale.set(p.w * W * grow, p.h * H * grow, 1);
      person.position.set((cx - face * k) * grow, MID - H / 2 + (cy + H / 2) * grow, 0.03 + 0.75 * k);
      const u = person.material.uniforms; u.side.value = W / 2; u.foot.value = BASE; u.lamp.value = lit; u.dim.value = 1 - 0.95 * off;
    }
    back.material.color.setScalar(mix(0.03, 1, lit));

    for (const name of Object.keys(arms)) { const h = tip(name, t), sway = 0.05; arms[name].reach(h[0] + Math.sin(t * 1.3 + h[0]) * sway * (1 - h[6]), h[1] + Math.cos(t * 1.1 + h[2]) * sway * (1 - h[6]), h[2], h[3], h[4], h[5], h[6]); }
    const c = tip("codex", t); put(lamp, [c[0], c[1] - 0.2, c[2]], [0, 0, 0], step(t, T.light - 1, T.light - 0.7));
    bulb.material.color.setRGB(mix(0.12, 1.5, lit), mix(0.1, 1.35, lit), mix(0.08, 1.05, lit)); halo.scale.setScalar(5.2 * lit + 0.01); halo.material.opacity = 0.75 * lit; sun.intensity = 46 * lit;

    const raise = step(t, T.build - 0.25, T.build + 0.25); rail.position.set(0, mix(-1.4, 0.56, raise), wallZ); rail.visible = raise > 0.01;
    wallBricks.forEach((m) => { const { home, from, k } = m.userData, when = T.build + span * k, f = out((t - when + 0.55) / 0.7); put(m, [mix(from[0], home[0], f), mix(from[1], home[1], f), mix(from[2], home[2], f)], [(1 - f) * 5, (1 - f) * 4, 0], f <= 0 ? 0 : 1); m.material.emissiveIntensity = 0.12 + 0.7 * (1 - clamp((t - when - 0.1) / 0.5)) * (f > 0.9 ? 1 : 0); });
    needle.visible = t > T.build + 0.3; needle.position.set(brickX(t), 1.7, wallZ + 0.26);

    const a = tip("claude", t), hold = step(t, T.prompt - 0.45, T.prompt - 0.2) * (1 - step(t, T.promptEnd + 0.02, T.promptEnd + 0.4));
    put(slab, [a[0] + 2.5, a[1] + 0.02, a[2]], [-0.06, 0.08 * Math.sin(t * 1.4), 0.02], hold * 0.82); type(Math.floor(clamp((t - T.prompt) / ((T.promptEnd - T.prompt) * 0.72)) * said.length));
    mac.press(5, 3, pulse(t, T.prompt - 0.05, T.prompt + 0.4, 0.08, 0.2));

    // The mistake: dropped, it hits the keys, then time runs back and it lands right.
    const b = tip("antigravity", t), fall = (x) => { const k = clamp(x); return [[mix(2.8, 1.9, k), mix(7.3, 2, k * k), mix(2.8, 6.2, k)], [k * 2.6, k * 1.2, k * 3.4]]; };
    const show = step(t, T.bad - 0.8, T.bad - 0.5), held = [[b[0], b[1] - 1.65, b[2]], [0, 0, 0]];
    let pose = held;
    if (t >= drop) pose = fall((t - drop) / (hit - drop));
    if (t >= undo) { const k = ease((t - undo) / (fixed - undo)), f = fall(1 - k); pose = [f[0].map((x, i) => mix(x, shelf[i], ease(k * 1.5 - 0.5))), f[1].map((x) => x * (1 - k))]; }
    put(wrong, pose[0], pose[1], find("factory-mistake") ? show * (1 - step(t, T.screen, T.screen + 0.5)) : 0);
    const flash = pulse(t, hit - 0.03, hit + 0.42, 0.04, 0.34); alarm.intensity = 420 * flash; ember.position.set(1.9, 1.2, 6.4); ember.scale.setScalar(7 * flash + 0.01); ember.material.opacity = flash;

    ring.forEach((m, i) => {
      const q = (i / 8) * Math.PI * 2 + (t - T.clips) * 1.9, rise = out((t - T.clips + 0.25 - i * 0.05) / 0.7), go = ease((t - T.clipsEnd + 0.1 - i * 0.05) / 0.8);
      const p = [Math.sin(q) * 5.9, 5.6 - Math.cos(q) * 5, Math.cos(q) * 5.9 + 0.6];
      put(m, [mix(p[0], (i - 3.5) * 2.4, go), mix(mix(-2, p[1], rise), 12, go), mix(p[2], -9.6, go)], [-0.1, q * (1 - go), 0], rise * (1 - step(go, 0.86, 1)) * (find("factory-clips") ? 1 : 0));
    });

    desktop.material.opacity = 1 - on; desktop.visible = on < 0.999; desktop.material.color.setScalar(0.62); const wallOn = on * (1 - 0.975 * ended); mac.face.material.color.setScalar(wallOn); wall.intensity = mix(45, 110, on) * (1 - 0.4 * ended);
    title.material.opacity = ended; title.visible = ended > 0.001; key.intensity = mix(210, 170, on) * (1 - 0.8 * off); scene.environmentIntensity = 0.34 * (1 - 0.6 * off);
    renderer.render(scene, camera);
  }
  return { draw, compile: () => renderer.compileAsync(scene, camera), renderer };
}
