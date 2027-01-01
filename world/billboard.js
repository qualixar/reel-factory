// The city ad: the speaker's clip on a phone, then thirty storeys high, then on every window in town.
// Each beat clip on the timeline is one moment of the film, so any agent can direct it live.
import * as THREE from "three";
import { EffectComposer } from "three/addons/postprocessing/EffectComposer.js";
import { RenderPass } from "three/addons/postprocessing/RenderPass.js";
import { UnrealBloomPass } from "three/addons/postprocessing/UnrealBloomPass.js";
import { ShaderPass } from "three/addons/postprocessing/ShaderPass.js";
import { clamp, drawn, ease, flow, font, mix, out, pulse, rand, step } from "./kit.js";
import { faceAt, ready, videoMap } from "./shared.js";

const BW = 18, BH = 32, BY = 26, DEEP = 7, FOV = 32, TAN = Math.tan((FOV * Math.PI) / 360);
const unlit = (o) => new THREE.MeshBasicMaterial({ toneMapped: false, ...o });
const hot = (hex, k) => new THREE.Color(hex).multiplyScalar(k);
const NOISE = "float hash(vec2 p){ p=fract(p*vec2(123.34,456.21)); p+=dot(p,p+45.32); return fract(p.x*p.y); } vec3 lin(vec3 c){ return mix(c/12.92,pow((c+.055)/1.055,vec3(2.4)),step(.04045,c)); }";

/** Every building in one material: lit windows that can turn into the speaker's clips, or lose power. */
function cityMaterial(u) {
  return new THREE.ShaderMaterial({
    uniforms: u,
    vertexShader: `varying vec3 w; varying vec3 n; varying float id; void main(){ vec4 p=instanceMatrix*vec4(position,1.); w=(modelMatrix*p).xyz; n=normalize(mat3(instanceMatrix)*normal); id=fract(instanceMatrix[3][0]*.137+instanceMatrix[3][2]*.071); gl_Position=projectionMatrix*viewMatrix*vec4(w,1.); }`,
    fragmentShader: `uniform sampler2D stills,room; uniform vec4 shot; uniform float take,power,day,time; uniform vec3 sky; varying vec3 w,n; varying float id; ${NOISE}
      void main(){ bool side=abs(n.x)>.5; vec2 p=side?vec2(w.z,w.y):vec2(w.x,w.y); vec3 c=vec3(.012,.014,.026);
        if(abs(n.y)<.5){
          vec2 cell=floor(p/vec2(1.5,2.1)), f=fract(p/vec2(1.5,2.1)); float r=hash(cell+id*91.), on=step(.56,r); vec2 m=smoothstep(vec2(.1,.14),vec2(.16,.2),f)*smoothstep(vec2(.1,.14),vec2(.16,.2),1.-f); float pane=m.x*m.y;
          vec3 warm=mix(vec3(1.,.66,.32),vec3(.62,.78,1.),step(.78,hash(cell+7.3))); c+=warm*pane*on*(.16+.75*pow(hash(cell+3.1),3.))*power*(1.-.55*day); c+=vec3(.01,.014,.03)*pane;
          vec2 big=vec2(4.5,8.), bc=floor(p/big), bf=fract(p/big); float far=length(vec2(w.x,w.z*.55))+w.y*.35, show=smoothstep(0.,.10,take*1.9-far/150.-hash(bc+id)*.28);
          if(show>0.){ float q=hash(bc+id*13.); vec3 v; if(q<.5){ v=lin(texture2D(room,vec2((bf.x-shot.x)/shot.z,1.-((1.-bf.y)-shot.y)/shot.w)).rgb); } else { v=texture2D(stills,vec2((floor(hash(bc+2.7)*8.)+bf.x)/8.,bf.y)).rgb; }
            float fr=smoothstep(.02,.035,bf.x)*smoothstep(.02,.035,1.-bf.x)*smoothstep(.012,.02,bf.y)*smoothstep(.012,.02,1.-bf.y); float pop=1.+1.6*(1.-show); c=mix(c,v*fr*pop*1.5,show*power); } }
        else c+=vec3(.01);
        vec3 glow=vec3(1.,.55,.2)*day*clamp(dot(n,normalize(vec3(-w.x,BYY-w.y,-w.z))),0.,1.)*26./(14.+length(w-vec3(0.,BYY,0.))); c+=glow*.22;
        float fog=1.-exp(-pow(length(w-cameraPosition)*.0052,1.5)); c=mix(c,sky*(1.+.6*day),clamp(fog,0.,.94)); gl_FragColor=vec4(c,1.); }`.replaceAll("BYY", BY.toFixed(1)),
  });
}

function speakerMaterial() {
  return new THREE.ShaderMaterial({
    transparent: true, depthWrite: false, uniforms: { map: { value: null }, lamp: { value: 0 }, power: { value: 1 }, side: { value: BW / 2 }, top: { value: BY + BH / 2 }, foot: { value: BY - BH / 2 }, free: { value: 0 }, glitch: { value: 0 }, seed: { value: 0 } },
    vertexShader: "varying vec2 v; varying vec3 w; void main(){ v=uv; w=(modelMatrix*vec4(position,1.)).xyz; gl_Position=projectionMatrix*viewMatrix*vec4(w,1.); }",
    fragmentShader: `uniform sampler2D map; uniform float lamp,power,side,top,foot,free,glitch,seed; varying vec2 v; varying vec3 w; ${NOISE}
      void main(){ vec2 u=v; u.x+=(hash(vec2(floor(v.y*26.),seed))-.5)*glitch; vec4 c=texture2D(map,u); float e=clamp(c.a-texture2D(map,u+vec2(.0016,.003)).a,0.,1.);
        vec3 k=lin(c.rgb)*mix(1.,1.07,lamp)+vec3(1.,.62,.25)*e*lamp*1.1; float a=c.a*smoothstep(foot,foot+.15,w.y); a*=mix(smoothstep(side,side-.12,abs(w.x)),1.,free*smoothstep(foot+3.,foot+9.,w.y));
        if(a<.01) discard; gl_FragColor=vec4(k*power,a); }`,
  });
}

/** A wet street: the city upside down, broken up by ripples. */
function wetStreet(scene, size) {
  const rt = new THREE.WebGLRenderTarget(size, Math.round((size * 16) / 9), { type: THREE.HalfFloatType }), eye = new THREE.PerspectiveCamera(), clip = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0.02), M = new THREE.Matrix4();
  const mat = new THREE.ShaderMaterial({ uniforms: { map: { value: rt.texture }, m: { value: M }, day: { value: 0 }, sky: { value: new THREE.Color() } },
    vertexShader: "uniform mat4 m; varying vec4 q; varying vec3 w; void main(){ w=(modelMatrix*vec4(position,1.)).xyz; q=m*vec4(w,1.); gl_Position=projectionMatrix*viewMatrix*vec4(w,1.); }",
    fragmentShader: `uniform sampler2D map; uniform float day; uniform vec3 sky; varying vec4 q; varying vec3 w; ${NOISE}
      float vn(vec2 p){ vec2 i=floor(p),f=fract(p); f=f*f*(3.-2.*f); return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y); }
      void main(){ vec2 u=q.xy/q.w; float d=length(w-cameraPosition), n1=vn(w.xz*.9), n2=vn(w.xz*3.1+9.), wet=smoothstep(.28,.62,vn(w.xz*.16)*.7+n1*.3); vec3 r=vec3(0.); float s=0.; for(int i=0;i<7;i++){ float k=float(i)-3.; float a=1.-abs(k)*.2; r+=texture2D(map,u+vec2((n2-.5)*.012,(n1-.5)*.03+k*.0075*(1.4-wet))).rgb*a; s+=a; } r/=s;
        vec3 c=vec3(.012,.013,.02)*(.6+.8*n2)+r*mix(.16,.7,wet); float lane=step(abs(abs(w.x)-5.2),.12)*step(.5,fract(w.z/7.)); lane+=step(abs(w.x),.1)+step(abs(abs(w.x)-10.6),.14); c=mix(c,c+vec3(.16),clamp(lane,0.,1.)*.7); c+=vec3(1.,.5,.16)*day*.10*exp(-abs(w.z-14.)*.03);
        c=mix(c,sky,clamp(1.-exp(-pow(d*.0052,1.5)),0.,.94)); gl_FragColor=vec4(c,1.); }` });
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(700, 700), mat); mesh.rotation.x = -Math.PI / 2; scene.add(mesh);
  const at = new THREE.Vector3(), dir = new THREE.Vector3(), v = new THREE.Vector3();
  return { mesh, mat, draw(renderer, cam) {
    at.copy(cam.position); cam.getWorldDirection(dir); eye.fov = cam.fov; eye.aspect = cam.aspect; eye.near = cam.near; eye.far = cam.far; eye.position.set(at.x, -at.y, at.z); eye.up.set(0, 1, 0); eye.lookAt(v.set(at.x + dir.x, -(at.y + dir.y), at.z + dir.z)); eye.updateProjectionMatrix(); eye.updateMatrixWorld();
    M.set(0.5, 0, 0, 0.5, 0, 0.5, 0, 0.5, 0, 0, 0.5, 0.5, 0, 0, 0, 1).multiply(eye.projectionMatrix).multiply(eye.matrixWorldInverse);
    mesh.visible = false; renderer.clippingPlanes = [clip]; renderer.setRenderTarget(rt); renderer.clear(); renderer.render(scene, eye); renderer.clippingPlanes = []; mesh.visible = true; renderer.setRenderTarget(null);
  } };
}

/** Points that spell words: the drone show. */
function spell(lines, count) {
  const S = 900, c = document.createElement("canvas"); c.width = c.height = S; const g = c.getContext("2d", { willReadFrequently: true }); g.textAlign = "center"; g.textBaseline = "middle";
  const pts = [];
  for (const l of lines) { g.clearRect(0, 0, S, S); g.fillStyle = g.strokeStyle = "#fff"; l.paint(g, S); const d = g.getImageData(0, 0, S, S).data, own = []; for (let y = 0; y < S; y += 5) for (let x = 0; x < S; x += 5) if (d[(y * S + x) * 4 + 3] > 120) own.push([x / S - 0.5, 0.5 - y / S, l.color]); pts.push(...own); }
  const keep = Math.max(1, pts.length / count); return Array.from({ length: Math.min(count, pts.length) }, (_, i) => pts[Math.floor(i * keep)]);
}

export function billboard({ canvas, beats, cuts, bricks, stills, screens = [], dur, brand }) {
  const PX = canvas.width, PY = canvas.height, best = window.top === window;
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: false, preserveDrawingBuffer: true, powerPreference: "high-performance" });
  renderer.setPixelRatio(1); renderer.setSize(PX, PY, false); renderer.toneMapping = THREE.NoToneMapping; renderer.autoClear = true;
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(FOV, PX / PY, 0.2, 900), SKY = new THREE.Color(0.014, 0.018, 0.055);
  scene.background = SKY;
  const find = (n) => beats.find((b) => b.fx === `billboard-${n}`), NEVER = dur + 100;
  const at = (n, k) => { const b = find(n); return b ? b.at + b.len * k : NEVER + k; };
  const T = Object.fromEntries(["light", "lean", "layers", "mac", "ticker", "blackout", "city", "live", "end"].map((n) => [n, [at(n, 0), at(n, 1)]]));

  // sky
  const dome = new THREE.Mesh(new THREE.SphereGeometry(600, 48, 24), new THREE.ShaderMaterial({ side: THREE.BackSide, depthWrite: false, uniforms: { day: { value: 0 } }, vertexShader: "varying vec3 d; void main(){ d=normalize(position); gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.); }",
    fragmentShader: `uniform float day; varying vec3 d; ${NOISE} void main(){ float h=max(0.,d.y); vec3 c=mix(vec3(.30,.09,.10),vec3(.03,.03,.12),smoothstep(0.,.22,h)); c=mix(c,vec3(.006,.008,.03),smoothstep(.16,.75,h)); c*=.55+.5*day*(1.-h); float s=step(.9985,hash(floor(d.xy*340.)))*smoothstep(.25,.5,h); gl_FragColor=vec4(c+s*.5,1.); }` })); scene.add(dome);

  // the city
  const u = { stills: { value: null }, room: { value: null }, shot: { value: new THREE.Vector4(0, 0, 1, 1) }, take: { value: 0 }, power: { value: 1 }, day: { value: 0 }, time: { value: 0 }, sky: { value: SKY } };
  const sites = [];
  for (let side = -1; side <= 1; side += 2) for (let r = 0; r < 4; r += 1) for (let k = 0; k < 13; k += 1) { const i = sites.length, w = 15 + rand(i) * 9, d = 15 + rand(i, 1) * 8, h = (r ? 42 : 24) + rand(i, 2) * (r ? 62 : 34) + (k < 4 ? 10 : 0); sites.push([side * (29 + r * 27 + w * 0.1), h, 104 - k * 23, w, d]); }
  for (let k = 0; k < 12; k += 1) sites.push([(k - 5.5) * 27, 52 + rand(k, 9) * 64, -46 - (k % 3) * 24, 22, 20]);
  const city = new THREE.InstancedMesh(new THREE.BoxGeometry(1, 1, 1), cityMaterial(u), sites.length + 1), m4 = new THREE.Matrix4(), q0 = new THREE.Quaternion();
  sites.forEach(([x, h, z, w, d], i) => city.setMatrixAt(i, m4.compose(new THREE.Vector3(x, h / 2, z), q0, new THREE.Vector3(w, h, d))));
  city.setMatrixAt(sites.length, m4.compose(new THREE.Vector3(0, 27, -DEEP - 9.2), q0, new THREE.Vector3(30, 54, 18))); city.frustumCulled = false; scene.add(city);
  const street = wetStreet(scene, best ? 760 : 420);

  // the billboard: a lit room cut into the tower
  const sign = new THREE.Group(); sign.position.set(0, BY, 0); scene.add(sign);
  const slab = (w, h, d, mat, x, y, z) => { const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), mat); m.position.set(x, y, z); sign.add(m); return m; };
  const edge = unlit({ color: hot(0xffffff, 1.15) }), wallMat = unlit({ color: 0x888888 }), dark = unlit({ color: 0x0b0c12 });
  for (const s of [-1, 1]) { slab(0.5, BH + 1, 0.5, edge, s * (BW / 2 + 0.25), 0, 0.1); slab(BW + 1, 0.5, 0.5, edge, 0, s * (BH / 2 + 0.25), 0.1); slab(0.2, BH, DEEP, wallMat, s * (BW / 2 + 0.05), 0, -DEEP / 2); slab(BW, 0.2, DEEP, wallMat, 0, s * (BH / 2 + 0.05), -DEEP / 2); slab(6, BH + 6, 1, dark, s * (BW / 2 + 3.5), 0, -0.8); }
  slab(BW + 13, 3, 1, dark, 0, BH / 2 + 2, -0.8); slab(BW + 13, 3, 1, dark, 0, -BH / 2 - 2, -0.8);
  const skyMap = drawn(540, 960, (g, w, h) => { const s = g.createLinearGradient(0, 0, 0, h); s.addColorStop(0, "#ffe2a0"); s.addColorStop(0.45, "#ff9a3c"); s.addColorStop(1, "#c8321a"); g.fillStyle = s; g.fillRect(0, 0, w, h); const r = g.createRadialGradient(w * 0.55, 210, 8, w * 0.55, 210, 420); r.addColorStop(0, "#fffef4"); r.addColorStop(0.24, "rgba(255,240,190,.9)"); r.addColorStop(1, "rgba(255,200,110,0)"); g.fillStyle = r; g.fillRect(0, 0, w, h); });
  const roomGeo = new THREE.PlaneGeometry(BW, BH), roomMat = unlit({}), room = new THREE.Mesh(roomGeo, roomMat); room.position.z = 0.02; sign.add(room);
  const warmMat = unlit({ map: skyMap }), warm = new THREE.Mesh(new THREE.PlaneGeometry(BW, BH), warmMat); warm.position.z = -DEEP + 0.1; sign.add(warm);
  const blank = drawn(16, 9, (g) => { g.fillStyle = "#15171f"; g.fillRect(0, 0, 16, 9); }), shows = screens.map((el) => ({ el, map: videoMap(el) })), wideMap = shows[0]?.map || blank, liveMap = (shows[1] || shows[0])?.map || blank;
  const liveGeo = new THREE.PlaneGeometry(BW, BH);
  const liveMat = unlit({ map: liveMap, transparent: true }), onAir = new THREE.Mesh(liveGeo, liveMat); onAir.position.z = 0.05; sign.add(onAir);
  const me = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), speakerMaterial()); me.renderOrder = 20; scene.add(me);

  // the phone the film opens on
  const phone = new THREE.Group(), phoneGeo = new THREE.PlaneGeometry(0.9, 1.6), glassMat = unlit({}), body = new THREE.Mesh(new THREE.BoxGeometry(1.0, 1.72, 0.07), unlit({ color: 0x07070a })), face = new THREE.Mesh(phoneGeo, glassMat); body.position.z = -0.045; phone.add(body, face); scene.add(phone);

  // the second tower's wide screen: the editor itself
  const desk = new THREE.Group(), wide = new THREE.Mesh(new THREE.PlaneGeometry(34, 20.4), unlit({ map: wideMap })); const wideEdge = new THREE.Mesh(new THREE.PlaneGeometry(35, 21.4), unlit({ color: hot(0x3f87ff, 1.6) })); wideEdge.position.z = -0.1; desk.add(wideEdge, wide); desk.position.set(-19.5, 35, 17); desk.rotation.y = 1.12; scene.add(desk);

  // light that the screen throws into the wet air
  const shaft = new THREE.Group(); for (let i = 0; i < 9; i += 1) { const g = new THREE.PlaneGeometry(BW * (1 + i * 0.16), BH * (1 + i * 0.07)), m = new THREE.Mesh(g, unlit({ map: drawn(64, 64, (c) => { const r = c.createRadialGradient(32, 32, 2, 32, 32, 32); r.addColorStop(0, "rgba(255,190,110,.9)"); r.addColorStop(1, "rgba(255,150,70,0)"); c.fillStyle = r; c.fillRect(0, 0, 64, 64); }), transparent: true, opacity: 0.06, blending: THREE.AdditiveBlending, depthWrite: false })); m.position.set(0, -i * 1.5, 2 + i * 3.4); m.scale.setScalar(1.5); shaft.add(m); } shaft.position.set(0, BY, 0); scene.add(shaft);

  // glass layers that slide out over the street: the film's own timeline
  const tone = { video: 0x2d6bff, graphics: 0xff4a36, captions: 0xffc21a, sound: 0x4fd14e, music: 0x9a5cff }, rowY = { video: 0, graphics: 2.3, captions: 4.3, sound: 6, music: 7.6 };
  const bars = bricks.slice(0, 70).map((b, i) => { const w = Math.max(0.35, (b.len / dur) * 40 - 0.22), m = new THREE.Mesh(new THREE.BoxGeometry(w, b.track === "video" ? 1.9 : 1.4, 1.1), unlit({ color: hot(tone[b.track], 1.15) })); m.userData = { x: -20 + ((b.at + b.len / 2) / dur) * 40, y: 11.5 + rowY[b.track], i }; scene.add(m); return m; });
  const needle = new THREE.Mesh(new THREE.BoxGeometry(0.16, 11.5, 1.4), unlit({ color: hot(0xffffff, 2.2) })); scene.add(needle);

  // the prompt, running round the tower
  const said = (find("ticker")?.text || "").toUpperCase(), tape = Array.from({ length: 3 }, (_, i) => {
    const probe = document.createElement("canvas").getContext("2d"); probe.font = font(190, 400, "Anton"); const line = `${said}   ●   `, w = Math.min(4096, Math.ceil(probe.measureText(line).width)), bg = ["#ffce1f", "#08080c", "#ff3b25"][i], ink = ["#0a0a0d", "#ffffff", "#ffffff"][i];
    const map = drawn(w, 256, (g) => { g.fillStyle = bg; g.fillRect(0, 0, w, 256); g.font = font(190, 400, "Anton"); g.textBaseline = "middle"; g.fillStyle = ink; g.fillText(line, 0, 140, w); }); map.wrapS = THREE.RepeatWrapping;
    const r = 19 + i * 3.4, h = [4.6, 3.6, 4][i], g = new THREE.Group(), geo = new THREE.CylinderGeometry(r, r, h, 128, 1, true); map.repeat.x = Math.max(1, Math.round((Math.PI * 2 * r) / ((h * w) / 256)));
    g.add(new THREE.Mesh(geo, unlit({ map, side: THREE.FrontSide, color: 0xffffff })), new THREE.Mesh(geo, unlit({ map, side: THREE.BackSide, color: 0x555555 }))); g.position.set(0, [12.5, 44.5, 34][i], -4); g.rotation.z = [0.07, -0.09, 0.05][i]; g.visible = false; scene.add(g); return { g, map, dir: i % 2 ? -1 : 1 };
  });

  // traffic, people, rain
  const cars = Array.from({ length: 34 }, (_, i) => { const g = new THREE.Group(), lane = [-8, -2.7, 2.7, 8][i % 4], away = lane > 0, c = new THREE.Mesh(new THREE.BoxGeometry(2, 1.05, 4.6), unlit({ color: 0x0a0b11 })), roof = new THREE.Mesh(new THREE.BoxGeometry(1.7, 0.7, 2.5), unlit({ color: 0x10121b })); c.position.y = 0.8; roof.position.y = 1.55; g.add(c, roof); for (const s of [-1, 1]) for (const e of [-1, 1]) { const front = (e > 0) !== away, l = new THREE.Mesh(new THREE.BoxGeometry(0.46, 0.2, 0.1), unlit({ color: front ? hot(0xfff1d6, 3.2) : hot(0xff1a0a, 2.6) })); l.position.set(s * 0.72, 0.85, e * 2.33); g.add(l); } g.userData = { lane, v: (away ? -1 : 1) * (13 + rand(i) * 8), z: rand(i, 1) * 260 }; scene.add(g); return g; });
  const folkGeo = new THREE.CapsuleGeometry(0.28, 1.05, 4, 10), folk = new THREE.InstancedMesh(folkGeo, unlit({ color: 0x07070c }), 260), heads = new THREE.InstancedMesh(new THREE.SphereGeometry(0.17, 12, 10), unlit({ color: 0x07070c }), 260), lit = new THREE.InstancedMesh(new THREE.PlaneGeometry(0.17, 0.3), unlit({ color: hot(0xffd9a6, 1.5) }), 260);
  for (let i = 0; i < 260; i += 1) { const s = i % 2 ? 1 : -1, x = s * (11.6 + rand(i) * 4.4), z = 8 + rand(i, 1) * 74, tall = 0.92 + rand(i, 2) * 0.2; folk.setMatrixAt(i, m4.makeScale(1, tall, 1).setPosition(x, 0.82 * tall, z)); heads.setMatrixAt(i, m4.makeTranslation(x, 1.72 * tall, z)); lit.setMatrixAt(i, m4.makeTranslation(x + 0.16, (rand(i, 3) < 0.6 ? 1.98 : -5) * tall, z - 0.3)); } scene.add(folk, heads, lit);
  const RAIN = 1500, rain = new THREE.InstancedMesh(new THREE.PlaneGeometry(0.018, 1.1), unlit({ color: 0xaab8e8, transparent: true, opacity: 0.2, blending: THREE.AdditiveBlending, depthWrite: false }), RAIN); rain.frustumCulled = false; scene.add(rain);

  // drones
  const [first, ...rest] = brand.split(" "), big = rest.length ? rest : [first], rows = big.slice(0, 2);
  const word = (text, y, size, color, family = "Anton") => ({ color, paint: (g, S) => { g.font = font(size, 400, family); const w = g.measureText(text).width, k = Math.min(1, (S * 0.94) / w); g.save(); g.translate(S / 2, y * S); g.scale(k, k); g.fillText(text, 0, 0); g.restore(); } });
  const plan = [{ color: [0, 0.66, 0.4], paint: (g, S) => { g.save(); g.translate(S / 2 - 62, -8); g.scale(3.9, 3.9); g.lineCap = "round"; g.lineWidth = 2.6; g.stroke(new Path2D("M11 4 L11 16 Q11 21 16 21 Q21 21 21 16 L21 4 M16 21 L16 29 M22 23 L27 29")); g.restore(); } }, word(rest.length ? first : "", 0.205, 104, [1, 1, 1], "Geist"), ...rows.map((t, i) => word(t.toUpperCase(), 0.435 + i * 0.28, 270, i ? [1, 0.74, 0.08] : [1, 1, 1]))];
  const spots = spell(plan, 7000), N = spots.length, pos = new Float32Array(N * 3), colr = new Float32Array(N * 3), dgeo = new THREE.BufferGeometry(); dgeo.setAttribute("position", new THREE.BufferAttribute(pos, 3)); dgeo.setAttribute("color", new THREE.BufferAttribute(colr, 3));
  const drones = new THREE.Points(dgeo, new THREE.ShaderMaterial({ transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, uniforms: { k: { value: 0 }, px: { value: PY } }, vertexShader: "attribute vec3 color; varying vec3 c; uniform float px; void main(){ c=color; vec4 p=modelViewMatrix*vec4(position,1.); gl_Position=projectionMatrix*p; gl_PointSize=max(2.,px*.72/-p.z); }", fragmentShader: "varying vec3 c; uniform float k; void main(){ float d=length(gl_PointCoord-.5); float a=smoothstep(.5,.08,d); gl_FragColor=vec4(c*1.55*a*k,a*k); }" })); drones.frustumCulled = false; scene.add(drones);
  const SIZE = 46, SKYY = 86, line = find("end")?.text || "", tag = new THREE.Mesh(new THREE.PlaneGeometry(36, 4.5), unlit({ transparent: true, depthWrite: false, map: drawn(1600, 200, (g, w, h) => { g.font = font(118, 700); g.textAlign = "center"; g.textBaseline = "middle"; g.fillStyle = "#ffffff"; g.fillText(line, w / 2, h / 2); }), color: hot(0xffffff, 1.2) })); scene.add(tag);

  // textures
  cuts.forEach((c) => { c.room = videoMap(c.video); c.self = c.cut ? videoMap(c.cut) : null; });
  const sheet = new THREE.TextureLoader().load(stills || "", undefined, undefined, () => {}); sheet.colorSpace = THREE.SRGBColorSpace; u.stills.value = sheet;
  const fit = (geo, c) => { const uv = geo.attributes.uv, base = (geo.userData.uv ??= uv.array.slice()); for (let i = 0; i < uv.count; i += 1) uv.setXY(i, (base[i * 2] - c.shot.x) / c.shot.w, 1 - (1 - base[i * 2 + 1] - c.shot.y) / c.shot.h); uv.needsUpdate = true; };
  let shown = null;
  function useCut(t) {
    const c = cuts.find((x) => t >= x.at && t < x.at + x.len) || (t < cuts[0]?.at ? cuts[0] : cuts.at(-1));
    if (ready(c.video)) c.room.needsUpdate = true;
    if (c.self && ready(c.cut)) c.self.needsUpdate = true;
    if (c !== shown) { shown = c; roomMat.map = glassMat.map = u.room.value = c.room; roomMat.needsUpdate = glassMat.needsUpdate = true; me.material.uniforms.map.value = c.self; u.shot.value.set(c.shot.x, c.shot.y, c.shot.w, c.shot.h); fit(roomGeo, c); fit(phoneGeo, c); }
    return c;
  }

  // camera: one flight, no cuts
  const shots = [
    [0, [0, 3, 62 + 0.8 / TAN - 0.06, 0, 3, 62]], [0.26, [0, 3, 62 + 0.8 / TAN - 0.13, 0, 3, 62]], [1.25, [3, 2.5, 84, 0, 23, 0]],
    [T.light[0] - 0.5, [-5, 1.7, 76, 0, 24.5, 0]], [T.light[0] + 0.55, [-11, 3.2, 66, 0, 25.5, 0]],
    [T.lean[0] + 0.7, [-9, 9, 88, 0, 25, 4]], [T.lean[1], [8, 13, 84, 0, 25.5, 4]], [T.layers[0] + 0.5, [12, 27, 88, 0, 21, 4]],
    [T.mac[1] - 0.1, [14, 29, 92, -6, 25, 4]], [T.ticker[0] + 0.45, [-7, 13, 90, 0, 25, 0]], [(T.blackout[0] + T.blackout[1]) / 2, [1, 15, 78, 0, 25, 0]],
    [T.city[0] + 0.25, [2, 24, 86, 0, 27, 0]], [T.city[1] - 0.15, [10, 76, 158, 0, 36, 0]], [T.live[0] + (T.live[1] - T.live[0]) * 0.5, [-8, 42, 100, 0, 28, 0]],
    [T.live[1] - 0.1, [-1.5, 27, 66, 0, 26.5, 0]], [T.end[0] + 1.0, [0, 30, 160, 0, 65, 0]], [dur, [2.5, 33, 153, 0, 66, 0]],
  ].filter((k) => k[0] < NEVER).sort((a, b) => a[0] - b[0]);

  // finishing: glow, lens, grain
  const rt = new THREE.WebGLRenderTarget(PX, PY, { type: THREE.HalfFloatType, samples: best ? 4 : 2 }), composer = new EffectComposer(renderer, rt); composer.setPixelRatio(1); composer.setSize(PX, PY);
  composer.addPass(new RenderPass(scene, camera)); composer.addPass(new UnrealBloomPass(new THREE.Vector2(PX / 2, PY / 2), 0.34, 0.5, 1.02));
  const lens = new ShaderPass({ uniforms: { tDiffuse: { value: null }, t: { value: 0 }, rush: { value: 0 }, hit: { value: 0 }, c: { value: new THREE.Vector2(0.5, 0.5) } }, vertexShader: "varying vec2 v; void main(){ v=uv; gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.); }",
    fragmentShader: `uniform sampler2D tDiffuse; uniform float t,rush,hit; uniform vec2 c; varying vec2 v; ${NOISE} void main(){ vec2 d=v-c; float s=.0016+rush*.01+hit*.03; vec3 o=vec3(0.); float w=0., j=hash(v*977.+t); for(int i=0;i<14;i++){ float k=(float(i)+j)/14.; vec2 q=c+d*(1.-rush*k); o+=vec3(texture2D(tDiffuse,q+d*s).r,texture2D(tDiffuse,q).g,texture2D(tDiffuse,q-d*s).b); w+=1.; } o/=w;
      float e=length((v-.5)*vec2(.9,1.05)); o*=1.-.42*smoothstep(.42,.86,e); o=mix(o,1.-exp(-o*1.12),smoothstep(.72,1.6,max(o.r,max(o.g,o.b)))); o+=(hash(v*vec2(1080.,1920.)+t)-.5)*.014; gl_FragColor=vec4(max(o,0.),1.);
      #include <colorspace_fragment>
      }` }); composer.addPass(lens);

  const speedAt = (t) => { const a = flow(shots, t - 0.02), b = flow(shots, t + 0.02); return Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]) / 0.04; };
  const wp = new THREE.Vector3();

  function draw(time) {
    const t = clamp(time, 0, dur), lastCut = cuts.length ? cuts.at(-1).at + cuts.at(-1).len : dur, cut = useCut(Math.min(t, lastCut - 0.001));
    for (const s of shows) if (ready(s.el)) s.map.needsUpdate = true;
    const day = step(t, T.light[0] - 0.05, T.light[0] + 0.5), hit = T.blackout[0] + (T.blackout[1] - T.blackout[0]) * 0.42, downFor = 0.42;
    const flick = t < hit || t > hit + downFor + 0.3 ? 1 : t < hit + downFor ? 0 : Math.floor((t - hit) * 30) % 2 ? 1 : 0.25, glitch = pulse(t, T.blackout[0] - 0.02, hit + 0.02, 0.06, 0.04) + pulse(t, hit + downFor, hit + downFor + 0.34, 0.04, 0.2) * 0.7;
    const take = step(t, T.city[0] - 0.05, T.city[1] - 0.1), air = step(t, T.live[0] + 0.1, T.live[0] + 0.6), finale = step(t, T.end[0] + 0.05, T.end[0] + 0.6), close = lastCut < dur ? step(t, lastCut - 0.16, lastCut - 0.02) : 0;
    u.take.value = take; u.power.value = flick * (1 - 0.5 * finale); u.day.value = day * flick * (1 - close); u.time.value = t; dome.material.uniforms.day.value = day * flick; street.mat.uniforms.day.value = day * flick * (1 - close); street.mat.uniforms.sky.value = SKY;

    const v = flow(shots, t), shake = pulse(t, hit - 0.01, hit + 0.4, 0.02, 0.34); camera.position.set(v[0] + Math.sin(t * 67) * 0.28 * shake, v[1] + Math.cos(t * 81) * 0.34 * shake, v[2]); camera.lookAt(v[3], v[4], v[5]); camera.rotateZ(Math.sin(t * 0.9) * 0.018); camera.updateMatrixWorld();

    // opening phone: falls away as the camera leaves
    const gone = step(t, 0.3, 0.95); phone.visible = t < 1.1; phone.position.set(gone * 0.9, 3 - gone * 2.4, 62 + gone * 0.5); phone.rotation.set(-gone * 0.9, gone * 0.5, -gone * 0.35);

    // the room slides back into the tower; he stays at the front, then leans out over the street
    const open = step(t, T.light[0] - 0.55, T.light[0] + 0.3), lean = step(t, T.lean[0] - 0.05, T.lean[0] + 0.8) * (1 - 0.72 * step(t, T.mac[0] - 0.2, T.mac[1])) * (1 - step(t, T.live[0] - 0.2, T.live[0] + 0.5));
    room.position.z = mix(0.02, -DEEP + 0.4, open); roomMat.color.setScalar(flick * (1 - step(open, 0.55, 1))); roomMat.transparent = true; roomMat.opacity = 1 - step(open, 0.55, 1); room.visible = roomMat.opacity > 0.01; warm.visible = open > 0.01; warmMat.color.setScalar(flick * mix(0.12, 1.02, day) * (1 - 0.9 * close)); wallMat.color.setRGB(0.95, 0.55, 0.26).multiplyScalar(flick * mix(0.08, 0.72, day) * (1 - 0.9 * close)); edge.color.setScalar(1.12 * flick * (1 - 0.8 * close));
    const p = cut.person, f = faceAt(cut, t), s = mix(1, 1.26, open) * mix(1, 1.22, lean), cx = mix((p.x + p.w / 2 - 0.5) * BW, (p.x + p.w / 2 - f.x) * BW * s, open), sway = Math.sin(t * 1.3) * 0.5 * lean;
    me.scale.set(p.w * BW * s, p.h * BH * s, 1); me.position.set(cx + sway, BY - BH / 2 + (1 - p.y - p.h / 2) * BH * s - 0.2 * lean, mix(0.06, 1.2, open) + lean * 15); const mu = me.material.uniforms; mu.lamp.value = day; mu.power.value = flick * (1 - 0.94 * close); mu.free.value = lean; mu.glitch.value = glitch * 0.12; mu.seed.value = Math.floor(t * 24); me.visible = Boolean(cut.self) && open > 0.001 && air < 0.99;
    liveMat.opacity = air * (1 - step(t, T.end[0] + 0.1, T.end[0] + 0.5)); onAir.visible = liveMat.opacity > 0.01; liveMat.color.setScalar(flick); if (t > T.end[0] + 0.1) me.visible = Boolean(cut.self);

    const spill = day * flick * (1 - close) * (1 - 0.85 * air); shaft.visible = spill > 0.01; shaft.children.forEach((m, i) => { m.material.opacity = spill * (0.075 - i * 0.006) * (0.85 + 0.15 * Math.sin(t * 2 + i)); });
    const desktop = step(t, T.mac[0] - 0.05, T.mac[0] + 0.3); desk.visible = desktop > 0.01; desk.scale.setScalar(mix(0.9, 1, desktop)); wide.material.color.setScalar(flick * desktop * 1.05); wideEdge.material.color.copy(hot(0x3f87ff, 1.6 * flick * desktop));

    const spread = T.layers[1] - T.layers[0], off = Math.min(T.ticker[0] - 0.3, T.city[0] - 0.2), away = step(t, off, off + 0.5);
    bars.forEach((m) => { const { x, y, i } = m.userData, when = T.layers[0] - 0.1 + (spread * 0.7 * i) / bars.length, k = out((t - when) / 0.55), a = (x / 40) * 1.75, r = 23; m.visible = k > 0.005 && away < 0.99 && flick > 0.1; m.position.set(Math.sin(a) * r, mix(y - 18, y - 3, k) - away * 22, Math.cos(a) * r - 4 + (1 - k) * 18); m.rotation.y = a; m.scale.setScalar(Math.max(0.001, k)); });
    { const a = ((t / dur) * 40 - 20) / 40 * 1.75; needle.visible = t > T.layers[0] + 0.4 && away < 0.5 && flick > 0.1; needle.position.set(Math.sin(a) * 23.4, 12.2 - away * 22, Math.cos(a) * 23.4 - 4); needle.rotation.y = a; }
    tape.forEach(({ g, map, dir }, i) => { const k = out((t - T.ticker[0] + 0.25 - i * 0.07) / 0.45) * (1 - step(t, T.city[0] - 0.1, T.city[0] + 0.35)); g.visible = k > 0.01 && flick > 0.1; g.scale.set(mix(1.5, 1, k), k, mix(1.5, 1, k)); g.rotation.y = dir * (t - T.ticker[0]) * 0.9; map.offset.x = dir * t * 0.05; });

    cars.forEach((g) => { const { lane, v: speed, z } = g.userData; g.position.set(lane, 0, ((((z + speed * t) % 260) + 260) % 260) - 110); });
    for (let i = 0; i < RAIN; i += 1) { const y = ((rand(i, 3) * 46 - t * (34 + rand(i, 4) * 12)) % 46 + 46) % 46 - 20; m4.makeTranslation(camera.position.x + (rand(i) - 0.5) * 42, camera.position.y + y, camera.position.z - 3 - rand(i, 2) * 46); rain.setMatrixAt(i, m4); } rain.instanceMatrix.needsUpdate = true; rain.material.opacity = 0.17 * (1 - finale);

    // drones lift off from the screen and write the name
    const go = t - T.end[0] + 0.35; drones.visible = go > 0; drones.material.uniforms.k.value = clamp(go / 0.25);
    if (go > 0) { for (let i = 0; i < N; i += 1) { const [x, y, c] = spots[i], k = ease((go - rand(i, 1) * 0.42) / 0.95), sx = (rand(i, 2) - 0.5) * BW * 1.4, sy = BY + (rand(i, 3) - 0.5) * BH, swirl = (1 - k) * k * 30, a = rand(i, 4) * 6.28 + go * 3, tw = 0.05 * Math.sin(t * 5 + i); pos[i * 3] = mix(sx, x * SIZE, k) + Math.cos(a) * swirl + tw; pos[i * 3 + 1] = mix(sy, SKYY + y * SIZE, k) + Math.sin(a) * swirl * 0.5; pos[i * 3 + 2] = mix(3, 0, k) + Math.sin(a) * swirl; const f0 = 1 - k; colr[i * 3] = mix(c[0], 1, f0); colr[i * 3 + 1] = mix(c[1], 0.6, f0); colr[i * 3 + 2] = mix(c[2], 0.25, f0); } dgeo.attributes.position.needsUpdate = dgeo.attributes.color.needsUpdate = true; }
    const say = out((t - T.end[0] - 1.05) / 0.35); tag.visible = say > 0.01; tag.material.opacity = say; tag.position.set(0, SKYY - 21, 0); tag.scale.setScalar(mix(0.86, 1, say));

    const rush = clamp((speedAt(t) - 45) / 190, 0, 0.16) + (t < 1.25 ? 0.1 * pulse(t, 0.3, 1.15, 0.2, 0.5) : 0); lens.uniforms.t.value = Math.floor(t * 24); lens.uniforms.rush.value = rush; lens.uniforms.hit.value = glitch * 0.6; wp.set(0, v[4], 0).project(camera); lens.uniforms.c.value.set(clamp(wp.x * 0.5 + 0.5, 0.2, 0.8), clamp(wp.y * 0.5 + 0.5, 0.2, 0.8));
    street.draw(renderer, camera); composer.render();
  }
  return { draw, compile: () => renderer.compileAsync(scene, camera), renderer };
}
