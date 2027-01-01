// The MacBook the factory stands on: keys as the floor, the screen as the wall.
import * as THREE from "three";
import { RoundedBoxGeometry } from "three/addons/geometries/RoundedBoxGeometry.js";
import { drawn, font } from "./kit.js";

export const SCREEN = { w: 36, h: 21.6, y: 1.2, z: -9.6, tilt: -0.17 };
const ROWS = ["1234567890-=", "QWERTYUIOP[]", "ASDFGHJKL;'↵", "ZXCVBNM,./⇧⌃"];
const PITCH = 2.72, KEY = 2.42, TOP = 0.34;

export function makeMac(screenMap) {
  const mac = new THREE.Group();
  const metal = new THREE.MeshStandardMaterial({ color: 0x2a2625, roughness: 0.55, metalness: 0.8 });
  const cap = new THREE.MeshStandardMaterial({ color: 0x0d0b0b, roughness: 0.48, metalness: 0.1 });
  const deck = new THREE.Mesh(new RoundedBoxGeometry(42, 1, 27, 6, 0.45), metal);
  deck.position.set(0, -0.62, 3.4); deck.receiveShadow = true; mac.add(deck);
  const well = new THREE.Mesh(new THREE.PlaneGeometry(33.4, 13.9), new THREE.MeshStandardMaterial({ color: 0x050404, roughness: 0.9 }));
  well.rotation.x = -Math.PI / 2; well.position.set(0, -0.1, -0.1); mac.add(well);

  const keys = new THREE.InstancedMesh(new RoundedBoxGeometry(KEY, 0.5, KEY, 4, 0.16), cap, 60);
  keys.castShadow = keys.receiveShadow = true;
  const place = (c, r) => [(c - 5.5) * PITCH, (r - 2) * PITCH];
  const m = new THREE.Matrix4();
  const legends = drawn(4096, 1706, (g, w, h) => {
    g.fillStyle = "#f6e9dc"; g.textAlign = "center"; g.textBaseline = "middle"; g.font = font(118, 500);
    ROWS.forEach((row, r) => [...row].forEach((ch, c) => { const [x, z] = place(c, r); g.fillText(ch, w / 2 + (x * w) / 33, h / 2 + (z * w) / 33); }));
  });
  const letters = new THREE.Mesh(new THREE.PlaneGeometry(33, 33 * (1706 / 4096)), new THREE.MeshBasicMaterial({ map: legends, transparent: true, opacity: 0.8, depthWrite: false, toneMapped: false }));
  letters.rotation.x = -Math.PI / 2; letters.position.y = TOP + 0.012; mac.add(keys, letters);
  /** Press one key down by 0 to 1. */
  function press(col, row, k) {
    let i = 0;
    for (let r = 0; r < 5; r += 1) for (let c = 0; c < 12; c += 1, i += 1) {
      const [x, z] = place(c, r);
      m.makeTranslation(x, TOP - 0.25 - (c === col && r === row ? 0.22 * k : 0), z); keys.setMatrixAt(i, m);
    }
    keys.instanceMatrix.needsUpdate = true;
  }
  press(-1, -1, 0);
  const pad = new THREE.Mesh(new RoundedBoxGeometry(13, 0.1, 7.6, 4, 0.04), new THREE.MeshStandardMaterial({ color: 0x332e2c, roughness: 0.3, metalness: 0.7 }));
  pad.position.set(0, -0.1, 12); pad.receiveShadow = true; mac.add(pad);

  const lid = new THREE.Group();
  const shell = new THREE.Mesh(new RoundedBoxGeometry(SCREEN.w + 2, SCREEN.h + 2, 0.5, 6, 0.24), metal);
  const glass = new THREE.Mesh(new RoundedBoxGeometry(SCREEN.w + 1.4, SCREEN.h + 1.4, 0.1, 6, 0.05), new THREE.MeshPhysicalMaterial({ color: 0x020202, roughness: 0.08, metalness: 0, clearcoat: 1 }));
  const face = new THREE.Mesh(new THREE.PlaneGeometry(SCREEN.w, SCREEN.h), new THREE.MeshBasicMaterial({ map: screenMap, toneMapped: false, color: 0x000000 }));
  shell.position.set(0, SCREEN.h / 2 + 0.8, -0.3); glass.position.set(0, SCREEN.h / 2 + 0.8, 0); face.position.set(0, SCREEN.h / 2 + 0.8, 0.07);
  lid.add(shell, glass, face); lid.position.set(0, -0.2, SCREEN.z); lid.rotation.x = SCREEN.tilt; mac.add(lid);

  const desk = new THREE.Mesh(new THREE.PlaneGeometry(400, 400), new THREE.MeshStandardMaterial({ color: 0x140c0a, roughness: 0.36, metalness: 0.3 }));
  desk.rotation.x = -Math.PI / 2; desk.position.y = -1.14; desk.receiveShadow = true; mac.add(desk);
  return { group: mac, face, press, lid };
}
