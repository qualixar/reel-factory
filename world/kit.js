// Motion helpers. Everything is a pure function of film time, so preview and render match.
import * as THREE from "three";

export const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
export const mix = (a, b, k) => a + (b - a) * k;
/** Slow start, slow end, no corner in speed or acceleration. */
export const ease = (k) => { const x = clamp(k); return x * x * x * (x * (x * 6 - 15) + 10); };
export const out = (k) => 1 - (1 - clamp(k)) ** 4;
/** 0 before a, 1 after b. */
export const step = (t, a, b) => ease((t - a) / (b - a));
/** 0, up to 1, hold, back to 0. */
export const pulse = (t, a, b, rise = 0.25, fall = rise) => step(t, a, a + rise) * (1 - step(t, b - fall, b));
export const rand = (i, k = 0) => { const s = Math.sin(i * 127.1 + k * 311.7 + 17.3) * 43758.5453; return s - Math.floor(s); };

/** Values at times, each move easing in and out: for hands, which stop at their work. */
export function keyed(list, t) {
  let i = list.findIndex((k) => k[0] > t);
  if (i === 0) return list[0][1];
  if (i < 0) return list[list.length - 1][1];
  const [a, b] = [list[i - 1], list[i]], k = step(t, a[0], b[0]);
  return a[1].map((v, n) => mix(v, b[1][n], k));
}

/** Values at times along one smooth curve that never stops: for the camera. */
export function flow(list, t) {
  const n = list.length, x = clamp(t, list[0][0], list[n - 1][0]);
  let i = 0;
  while (i < n - 2 && list[i + 1][0] < x) i += 1;
  const slope = (j, c) => {
    if (j === 0 || j === n - 1) return 0;
    const l = (list[j][1][c] - list[j - 1][1][c]) / (list[j][0] - list[j - 1][0]), r = (list[j + 1][1][c] - list[j][1][c]) / (list[j + 1][0] - list[j][0]);
    return l * r <= 0 ? (l + r) * 0.12 : (2 * l * r) / (l + r);
  };
  const [t0, a] = list[i], [t1, b] = list[i + 1], h = t1 - t0, s = (x - t0) / h;
  return a.map((v, c) => {
    const m0 = slope(i, c) * h, m1 = slope(i + 1, c) * h;
    return (2 * s ** 3 - 3 * s ** 2 + 1) * v + (s ** 3 - 2 * s ** 2 + s) * m0 + (-2 * s ** 3 + 3 * s ** 2) * b[c] + (s ** 3 - s ** 2) * m1;
  });
}

/** A picture drawn in code, as a texture. */
export function drawn(w, h, paint) {
  const canvas = Object.assign(document.createElement("canvas"), { width: w, height: h }), g = canvas.getContext("2d");
  paint(g, w, h);
  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.anisotropy = 8;
  tex.repaint = (again) => { g.clearRect(0, 0, w, h); again(g, w, h); tex.needsUpdate = true; };
  return tex;
}

export const font = (size, weight = 800, family = "Geist") => `${weight} ${size}px ${family}, sans-serif`;
