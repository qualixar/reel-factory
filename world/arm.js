// One robot arm: base, two links, wrist and a two-finger hand. `reach` bends it to a point.
import * as THREE from "three";
import { RoundedBoxGeometry } from "three/addons/geometries/RoundedBoxGeometry.js";
import { drawn, font } from "./kit.js";

const LOWER = 5.4, UPPER = 5.2, HAND = 1.15, SHOULDER = 1.5;
const box = (w, h, d, r = 0.12) => new RoundedBoxGeometry(w, h, d, 4, Math.min(r, w / 2.01, h / 2.01, d / 2.01));
const UP = new THREE.Vector3(0, 1, 0);

export function makeArm(name, paint, at) {
  const body = new THREE.MeshPhysicalMaterial({ color: paint, roughness: 0.28, metalness: 0.15, clearcoat: 1, clearcoatRoughness: 0.12 });
  const steel = new THREE.MeshStandardMaterial({ color: 0xb9bdc4, roughness: 0.24, metalness: 1 });
  const rubber = new THREE.MeshStandardMaterial({ color: 0x15130f, roughness: 0.62, metalness: 0.3 });
  const glow = new THREE.MeshBasicMaterial({ color: new THREE.Color(paint).multiplyScalar(2.2), toneMapped: false });
  const group = new THREE.Group(), turn = new THREE.Group(), lower = new THREE.Group(), upper = new THREE.Group(), hand = new THREE.Group();
  const mesh = (geo, mat, parent, x = 0, y = 0, z = 0) => { const m = new THREE.Mesh(geo, mat); m.position.set(x, y, z); m.castShadow = m.receiveShadow = true; parent.add(m); return m; };
  const drum = (r, l, mat, parent, y = 0) => { const m = mesh(new THREE.CylinderGeometry(r, r, l, 40), mat, parent, 0, y); m.rotation.z = Math.PI / 2; return m; };

  mesh(new THREE.CylinderGeometry(1.15, 1.3, 0.45, 48), rubber, group, 0, 0.22);
  mesh(new THREE.TorusGeometry(1.08, 0.05, 12, 64), glow, group, 0, 0.47).rotation.x = Math.PI / 2;
  mesh(new THREE.CylinderGeometry(0.85, 1, 0.5, 48), body, turn, 0, 0.72);
  mesh(box(0.28, 1.3, 1, 0.14), body, turn, -0.62, 1.35); mesh(box(0.28, 1.3, 1, 0.14), body, turn, 0.62, 1.35);

  const link = (parent, length, wide) => {
    mesh(box(wide, length - 0.7, wide * 0.92, 0.2), body, parent, 0, length / 2);
    mesh(box(wide * 0.34, length - 1.9, wide * 1.02, 0.08), rubber, parent, 0, length / 2);
    for (const s of [-1, 1]) mesh(new THREE.CylinderGeometry(0.06, 0.06, length - 1.3, 12), steel, parent, s * (wide / 2 + 0.07), length / 2);
  };
  drum(0.6, 1.1, steel, lower); drum(0.44, 1.56, rubber, lower);
  link(lower, LOWER, 0.78);
  drum(0.52, 1.12, body, upper); drum(0.36, 1.3, steel, upper);
  link(upper, UPPER, 0.6);
  drum(0.34, 0.8, steel, hand);
  mesh(new THREE.CylinderGeometry(0.3, 0.36, 0.42, 32), body, hand, 0, 0.3);
  mesh(box(1, 0.24, 0.46, 0.08), rubber, hand, 0, 0.6);
  const fingers = [-1, 1].map((s) => {
    const f = new THREE.Group();
    mesh(box(0.15, 0.62, 0.36, 0.05), steel, f, 0, 0.3);
    mesh(box(0.1, 0.34, 0.3, 0.04), rubber, f, -s * 0.07, 0.42);
    f.position.set(s * 0.3, 0.66, 0); f.userData.side = s; hand.add(f);
    return f;
  });
  const label = drawn(512, 128, (g, w, h) => { g.fillStyle = "#fff"; g.font = font(84, 800); g.textAlign = "center"; g.textBaseline = "middle"; g.fillText(name, w / 2, h / 2 + 4, w - 20); });
  for (const s of [-1, 1]) {
    const plate = new THREE.Mesh(new THREE.PlaneGeometry(2.6, 0.65), new THREE.MeshBasicMaterial({ map: label, transparent: true, toneMapped: false }));
    plate.position.set(0, LOWER / 2, s * 0.415); plate.rotation.set(0, s < 0 ? Math.PI : 0, Math.PI / 2); lower.add(plate);
  }
  turn.add(lower, upper, hand); group.add(turn); group.position.set(...at);
  turn.userData.lengths = [LOWER, UPPER];

  const tip = new THREE.Vector3(), wrist = new THREE.Vector3(), flat = new THREE.Vector3(), q = new THREE.Quaternion(), dir = new THREE.Vector3();
  /** Put the fingertips at a world point, the hand pointing along `way`, with a grip from 0 open to 1 shut. */
  function reach(x, y, z, wx, wy, wz, grip, roll = 0) {
    tip.set(x, y, z).sub(group.position); dir.set(wx, wy, wz).normalize();
    wrist.copy(tip).addScaledVector(dir, -HAND);
    const yaw = Math.atan2(wrist.x, wrist.z);
    turn.rotation.y = yaw;
    flat.set(0, wrist.y - SHOULDER, Math.hypot(wrist.x, wrist.z));
    const far = Math.min(flat.length(), LOWER + UPPER - 0.02), tilt = Math.atan2(flat.z, flat.y);
    const bend = Math.acos(THREE.MathUtils.clamp((LOWER ** 2 + far ** 2 - UPPER ** 2) / (2 * LOWER * far), -1, 1));
    const a = tilt - bend;
    lower.position.set(0, SHOULDER, 0); lower.rotation.x = a;
    const ey = SHOULDER + Math.cos(a) * LOWER, ez = Math.sin(a) * LOWER;
    upper.position.set(0, ey, ez);
    const wy2 = SHOULDER + Math.cos(tilt) * far, wz2 = Math.sin(tilt) * far;
    upper.rotation.x = Math.atan2(wz2 - ez, wy2 - ey);
    hand.position.set(0, wy2, wz2);
    dir.applyAxisAngle(UP, -yaw);
    q.setFromUnitVectors(UP, dir); hand.quaternion.copy(q); hand.rotateY(roll);
    fingers.forEach((f) => { f.position.x = f.userData.side * (0.34 - 0.2 * grip); });
  }
  return { group, reach, glow };
}
