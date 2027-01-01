// Live editor effects: one paused GSAP timeline, built from the clips on the page.
// Every move depends only on film time, so preview and render match.
(() => {
  const OUT = "expo.out", IN = "power3.in", INOUT = "power3.inOut";
  const $$ = (el, q) => Array.from(el.querySelectorAll(q));
  const leave = (tl, el, t, d, len = 0.22) => { if (d > 0.7) tl.to(el, { opacity: 0, duration: len, ease: IN }, t + d - len); };
  const color = (el, name) => getComputedStyle(el).getPropertyValue(name).trim();

  const spoken = (el, t, p, tl, on) => {
    const times = Array.isArray(p.words) ? p.words : [];
    $$(el, ".w").forEach((w, i) => {
      const at = times[i];
      if (!at) return;
      tl.set(w, on, t + at[1]);
      const next = times[i + 1];
      if (next) tl.set(w, { color: color(el, "--ink"), backgroundColor: on.backgroundColor ? color(el, "--dark") : "transparent" }, t + next[1]);
    });
  };

  const FX = {
    "title-rise": (el, t, d, p, tl) => {
      tl.fromTo($$(el, ".w"), { yPercent: 115 }, { yPercent: 0, duration: 0.75, ease: OUT, stagger: 0.07 }, t);
      leave(tl, el, t, d);
    },
    marker: (el, t, d, p, tl) => {
      tl.fromTo(el, { clipPath: "inset(-10% 102% -10% -2%)" }, { clipPath: "inset(-10% -4% -10% -2%)", duration: 0.45, ease: INOUT }, t);
      leave(tl, el, t, d);
    },
    pill: (el, t, d, p, tl) => {
      tl.fromTo(el, { scale: 0.5, opacity: 0, transformOrigin: "0 50%" }, { scale: 1, opacity: 1, duration: 0.45, ease: "back.out(1.9)" }, t);
      tl.fromTo($$(el, "i"), { scale: 0 }, { scale: 1, duration: 0.4, ease: "back.out(3)" }, t + 0.2);
      leave(tl, el, t, d);
    },
    terminal: (el, t, d, p, tl) => {
      tl.fromTo(el, { y: 90, opacity: 0 }, { y: 0, opacity: 1, duration: 0.45, ease: OUT }, t);
      const rows = $$(el, "p"), each = Math.min(0.7, Math.max(0.2, (d - 0.9) / Math.max(1, rows.length)));
      rows.forEach((row, i) => {
        const line = row.querySelector("span"), chars = Math.max(1, line.textContent.length), at = t + 0.35 + i * each;
        tl.fromTo(row, { opacity: 0 }, { opacity: 1, duration: 0.01 }, at);
        tl.fromTo(line, { clipPath: "inset(0 100% 0 0)" }, { clipPath: "inset(0 0% 0 0)", duration: each * 0.85, ease: `steps(${chars})` }, at);
      });
      leave(tl, el, t, d);
    },
    stamp: (el, t, d, p, tl) => {
      const r = Number(p.rotate ?? -8), s = $$(el, "span");
      tl.fromTo(s, { scale: 2.6, opacity: 0, rotate: r - 7 }, { scale: 1, opacity: 1, rotate: r, duration: 0.2, ease: "power4.in" }, t);
      [9, -7, 4, -2, 0].forEach((x, i) => tl.to(el, { x, duration: 0.035, ease: "none" }, t + 0.2 + i * 0.035));
      leave(tl, el, t, d);
    },
    "rec-frame": (el, t, d, p, tl) => {
      tl.fromTo(el, { scale: 1.12, opacity: 0 }, { scale: 1, opacity: 1, duration: 0.5, ease: OUT }, t);
      const dot = $$(el, "u"), blinks = Math.min(40, Math.floor(d));
      for (let i = 0; i < blinks; i++) { tl.set(dot, { opacity: 0.15 }, t + i + 0.5); tl.set(dot, { opacity: 1 }, t + i + 1); }
      leave(tl, el, t, d);
    },
    filmstrip: (el, t, d, p, tl) => {
      const row = el.querySelector(".row");
      tl.fromTo(el, { scaleY: 0 }, { scaleY: 1, duration: 0.35, ease: OUT }, t);
      tl.fromTo(row, { x: 0 }, { x: -Math.max(0, row.scrollWidth - 1040), duration: d, ease: "power1.inOut" }, t);
      if (d > 0.7) tl.to(el, { scaleY: 0, duration: 0.22, ease: IN }, t + d - 0.22);
    },
    picture: (el, t, d, p, tl) => {
      tl.fromTo($$(el, "img"), { rotateY: -62, x: -420, opacity: 0, transformOrigin: "0 50%" }, { rotateY: 0, x: 0, opacity: 1, duration: 0.7, ease: OUT }, t);
      tl.fromTo(el, { scale: 1 }, { scale: 1.05, duration: d, ease: "none" }, t);
      leave(tl, el, t, d);
    },
    plate: (el, t, d, p, tl) => {
      const s = Number(p.scale ?? 1), op = Number(p.opacity ?? 1);
      tl.fromTo(el, { scale: s * 0.94, opacity: 0 }, { scale: s, opacity: op, duration: Math.min(0.35, d * 0.25), ease: OUT }, t);
      leave(tl, el, t, d, 0.2);
    },
    counter: (el, t, d, p, tl) => {
      const out = el.querySelector(".n"), v = { n: Number(p.from ?? 0) }, to = Number(p.to ?? 100);
      tl.fromTo(el, { y: 70, opacity: 0 }, { y: 0, opacity: 1, duration: 0.45, ease: OUT }, t);
      tl.to(v, { n: to, duration: Math.min(1.6, d * 0.7), ease: "power3.out", onUpdate: () => { out.textContent = Math.round(v.n).toLocaleString("en-US"); } }, t + 0.1);
      leave(tl, el, t, d);
    },
    checklist: (el, t, d, p, tl) => {
      const rows = $$(el, "p"), gap = Math.min(0.5, (d - 0.6) / Math.max(1, rows.length));
      rows.forEach((row, i) => {
        tl.fromTo(row, { x: -120, opacity: 0 }, { x: 0, opacity: 1, duration: 0.4, ease: "back.out(1.6)" }, t + i * gap);
        tl.fromTo(row.querySelector("path"), { strokeDasharray: 50, strokeDashoffset: 50 }, { strokeDashoffset: 0, duration: 0.25, ease: OUT }, t + i * gap + 0.25);
      });
      leave(tl, el, t, d);
    },
    arrow: (el, t, d, p, tl) => {
      tl.fromTo($$(el, "span"), { scale: 0.6, opacity: 0 }, { scale: 1, opacity: 1, duration: 0.35, ease: "back.out(1.8)" }, t);
      $$(el, "path").forEach((path, i) => {
        const len = Math.ceil(path.getTotalLength());
        tl.fromTo(path, { strokeDasharray: len, strokeDashoffset: len }, { strokeDashoffset: 0, duration: i ? 0.2 : 0.45, ease: INOUT }, t + 0.25 + i * 0.4);
      });
      leave(tl, el, t, d);
    },
    wipe: (el, t, d, p, tl) => {
      const bars = $$(el, "i"), half = d / 2;
      tl.fromTo(bars, { xPercent: -101 }, { xPercent: 0, duration: half * 0.8, ease: INOUT, stagger: half * 0.05 }, t);
      tl.to(bars, { xPercent: 101, duration: half * 0.8, ease: INOUT, stagger: half * 0.05 }, t + half);
    },
    "end-card": (el, t, d, p, tl) => {
      tl.fromTo($$(el, ".bg"), { clipPath: "circle(0% at 50% 62%)" }, { clipPath: "circle(125% at 50% 62%)", duration: 0.7, ease: INOUT }, t);
      tl.fromTo($$(el, ".w"), { yPercent: 115 }, { yPercent: 0, duration: 0.8, ease: OUT, stagger: 0.08 }, t + 0.3);
      tl.fromTo($$(el, "p"), { opacity: 0, y: 30 }, { opacity: 1, y: 0, duration: 0.5, ease: OUT }, t + 0.75);
    },
    "caption-pop": (el, t, d, p, tl) => {
      tl.fromTo(el, { scale: 0.86, opacity: 0 }, { scale: 1, opacity: 1, duration: 0.14, ease: "back.out(2)" }, t);
      spoken(el, t, p, tl, { color: p.color || color(el, "--gold") });
    },
    "caption-box": (el, t, d, p, tl) => {
      tl.fromTo(el, { y: 26, opacity: 0 }, { y: 0, opacity: 1, duration: 0.16, ease: OUT }, t);
      spoken(el, t, p, tl, { color: color(el, "--ink"), backgroundColor: p.color || color(el, "--red") });
    },
    "caption-clean": (el, t, d, p, tl) => {
      tl.fromTo(el, { y: 22, opacity: 0 }, { y: 0, opacity: 1, duration: 0.2, ease: OUT }, t);
      spoken(el, t, p, tl, { color: p.color || color(el, "--gold") });
    },
    "caption-line": (el, t, d, p, tl) => {
      tl.fromTo(el, { opacity: 0 }, { opacity: 1, duration: 0.18, ease: "none" }, t);
    },
  };

  const params = (el) => { try { return JSON.parse(el.dataset.p || "{}"); } catch { return {}; } };

  // `x` is the middle of a label. It is moved back if any of it would leave the screen.
  const place = (inner, x, width, edge = 64) => {
    const w = inner.offsetWidth, want = x === undefined ? inner.offsetLeft : Number(x) - w / 2;
    inner.style.left = `${Math.max(edge, Math.min(want, width - edge - w))}px`;
  };

  // A 3D set draws the whole frame from film time.
  const openSet = (tl) => {
    const data = document.getElementById("set-data");
    if (!data) return;
    const d = JSON.parse(data.textContent), byId = (id) => (id ? document.getElementById(id) : null);
    const set = window.ReelWorld[d.set]({ ...d, canvas: byId("set"), screen: byId(d.screens[0]), screens: d.screens.map(byId), cuts: d.cuts.map((c) => ({ ...c, video: byId(c.video), cut: byId(c.cut), deep: byId(c.deep) })) });
    const clock = { now: 0, get t() { return this.now; }, set t(v) { this.now = v; set.draw(v); } };
    tl.fromTo(clock, { t: 0 }, { t: d.dur, duration: d.dur, ease: "none" }, 0);
    addEventListener("hf-seek", (e) => set.draw(e.detail.time));
    for (const v of document.querySelectorAll("video")) for (const e of ["loadeddata", "seeked"]) v.addEventListener(e, () => set.draw(clock.now));
    window.__hf = window.__hf || {};
    window.__hf.buildReady = window.__hf.buildReady || {};
    window.__hf.buildReady.set = Promise.all([document.fonts.ready, set.compile()]).then(() => set.draw(clock.now));
  };

  window.reelTimeline = (gsap) => {
    const tl = gsap.timeline({ paused: true });
    const width = Number(document.getElementById("root").dataset.width);
    document.querySelectorAll(".fx").forEach((clip) => {
      const inner = clip.firstElementChild, play = FX[clip.dataset.fx];
      if (inner && ["stamp", "pill", "arrow"].includes(clip.dataset.fx)) place(inner, params(clip).x, width);
      if (inner && play) play(inner, Number(clip.dataset.start), Number(clip.dataset.duration), params(clip), tl);
    });
    document.querySelectorAll(".vid").forEach((wrap) => {
      const v = wrap.querySelector("video"), from = Number(wrap.dataset.zoom), to = Number(wrap.dataset.zoomTo);
      if (from === 1 && to === 1) return;
      tl.fromTo(wrap, { scale: from }, { scale: to, duration: Number(v.dataset.duration), ease: "none", immediateRender: false }, Number(v.dataset.start));
    });
    openSet(tl);
    return tl;
  };
})();
