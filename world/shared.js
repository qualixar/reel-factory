// What every 3D set needs: video textures, the speaker, and which cut is on now.
import * as THREE from "three";

/** A texture that takes whatever the video shows now. Its size can change: a render hands over still frames instead. */
export const videoMap = (el) => { const t = new THREE.Texture(el); t.colorSpace = THREE.SRGBColorSpace; t.generateMipmaps = false; t.minFilter = t.magFilter = THREE.LinearFilter; t.isVideoTexture = true; t.update = () => {}; return t; };
const still = (v) => { const f = v.nextElementSibling; return f?.classList.contains("__render_frame__") && f.complete && f.naturalWidth > 0; };
export const ready = (v) => v.readyState >= 2 || still(v);

/** Where the face is at a moment, as parts of the film frame: centre x, centre y, width, height. */
export function faceAt(cut, t) {
  const at = (cut.from || 0) + t - cut.at, f = cut.faces || [], s = cut.shot;
  let a = f[0] || [0, cut.person.x, cut.person.y + 0.1, 0.3, 0.2], b = a, k = 0;
  for (let i = 0; i < f.length - 1; i += 1) if (f[i][0] <= at) { a = f[i]; b = f[i + 1]; k = Math.min(1, Math.max(0, (at - a[0]) / (b[0] - a[0]))); }
  const v = a.map((x, i) => x + (b[i] - x) * k);
  return { x: s.x + (v[1] + v[3] / 2) * s.w, y: s.y + (v[2] + v[4] / 2) * s.h, w: v[3] * s.w, h: v[4] * s.h };
}
