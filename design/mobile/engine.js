'use strict';
/* Stand-in for the EffectCraft engine, so the design can be touched: a small document model with
   undo, keyframes and a 2D preview. The real app calls EffectCraft's own engine instead; nothing in
   this file is meant to be ported. */

const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const lerp = (a, b, t) => a + (b - a) * t;
const copy = (o) => JSON.parse(JSON.stringify(o));
let uid = 1;

// ------------------------------------------------------------------ properties and easing
const EASE = {
  linear: [0, 0, 1, 1], easy: [0.33, 0, 0.67, 1], in: [0.5, 0, 1, 1], out: [0, 0, 0.5, 1],
  soft: [0.16, 1, 0.3, 1], over: [0.34, 1.56, 0.64, 1], back: [0.6, -0.4, 0.4, 1.4], hold: 'hold',
};
const prop = (v, k = []) => ({ v, k });
const key = (t, v, e = EASE.easy) => ({ t, v, e: copy(e) });

function bez([x1, y1, x2, y2], x) {
  let lo = 0, hi = 1, s = x;
  for (let i = 0; i < 22; i++) {
    s = (lo + hi) / 2;
    const bx = 3 * (1 - s) * (1 - s) * s * x1 + 3 * (1 - s) * s * s * x2 + s * s * s;
    if (bx < x) lo = s; else hi = s;
  }
  return 3 * (1 - s) * (1 - s) * s * y1 + 3 * (1 - s) * s * s * y2 + s * s * s;
}
function val(p, f) {
  const k = p.k;
  if (!k.length) return p.v;
  if (f <= k[0].t) return k[0].v;
  if (f >= k[k.length - 1].t) return k[k.length - 1].v;
  let i = 0;
  while (k[i + 1].t <= f) i++;
  const a = k[i], b = k[i + 1];
  if (a.e === 'hold') return a.v;
  const u = bez(a.e, (f - a.t) / (b.t - a.t));
  return Array.isArray(a.v) ? a.v.map((x, j) => lerp(x, b.v[j], u)) : typeof a.v === 'number' ? lerp(a.v, b.v, u) : a.v;
}
function setVal(p, f, v) {
  if (!p.k.length) { p.v = v; return; }
  const hit = p.k.find((x) => x.t === f);
  if (hit) hit.v = v;
  else {
    const prev = [...p.k].reverse().find((x) => x.t < f);
    p.k.push(key(f, v, prev ? prev.e : EASE.easy));
    p.k.sort((a, b) => a.t - b.t);
  }
}
function toggleKey(p, f) {
  const i = p.k.findIndex((x) => x.t === f);
  if (i < 0) { const v = copy(val(p, f)); p.k.push(key(f, v)); p.k.sort((a, b) => a.t - b.t); return true; }
  p.v = copy(p.k[i].v);
  p.k.splice(i, 1);
  return false;
}

// ------------------------------------------------------------------ layers
const TYPES = {
  video: { label: 'Video', color: '#4d7ea8', icon: 'video' }, image: { label: 'Image', color: '#3f8f8a', icon: 'image' },
  audio: { label: 'Audio', color: '#5b8f56', icon: 'audio' }, text: { label: 'Text', color: '#b0607a', icon: 'text' },
  shape: { label: 'Shape', color: '#7d6bb3', icon: 'shape' }, solid: { label: 'Solid', color: '#8a7350', icon: 'solid' },
  adjust: { label: 'Adjustment', color: '#6f7480', icon: 'adjust' }, null: { label: 'Null', color: '#8c5a50', icon: 'nul' },
  camera: { label: 'Camera', color: '#4f6a9c', icon: 'camera' }, light: { label: 'Light', color: '#a08a3c', icon: 'light' },
  comp: { label: 'Pre-comp', color: '#8f7a4a', icon: 'comp' },
};
function layer(type, name, comp, o = {}) {
  const l = {
    id: uid++, type, name, in: 0, out: comp.dur, on: true, solo: false, lock: false, shy: false, d3: false, mb: false,
    blend: 'Normal', matte: null, parent: null, speed: 100, reverse: false, fx: [], masks: [], color: TYPES[type].color,
    pr: {
      anchor: prop([0, 0]), pos: prop([comp.w / 2, comp.h / 2]), scale: prop([100, 100]), rot: prop(0), op: prop(100),
      z: prop(0), rx: prop(0), ry: prop(0),
    },
  };
  if (type === 'text') Object.assign(l, { text: 'Your text', font: 'Inter', weight: 800, align: 'center', fill: '#ffffff', stroke: '#000000', pr: { ...l.pr, size: prop(140), track: prop(0), lead: prop(110), sw: prop(0), reveal: prop(100) } });
  if (type === 'shape') Object.assign(l, { shape: 'rect', fill: '#e8745a', stroke: '#ffffff', noFill: false, pr: { ...l.pr, sw_: prop(0), w: prop(420), h: prop(420), round: prop(0), points: prop(5), trim0: prop(0), trim1: prop(100) } });
  if (type === 'solid') Object.assign(l, { fill: '#2b3a4a' });
  if (type === 'audio' || type === 'video') l.pr.vol = prop(0);
  if (type === 'audio') Object.assign(l, { fadeIn: 0, fadeOut: 0 });
  if (type === 'camera') Object.assign(l, { pr: { ...l.pr, zoom: prop(100), focus: prop(1000) } });
  const { pr, ...rest } = o;
  Object.assign(l, rest);
  if (pr) Object.assign(l.pr, pr);
  return l;
}
const newComp = (name, w, h, fps, sec, bg = '#101113') => ({ id: uid++, name, w, h, fps, dur: Math.round(fps * sec), bg, layers: [], markers: [], mb: true });

// ------------------------------------------------------------------ sample footage (painted, no files)
function paintDunes(c, w, h, t) {
  const g = c.createLinearGradient(0, 0, 0, h);
  g.addColorStop(0, '#26456b'); g.addColorStop(0.42, '#d98a63'); g.addColorStop(0.62, '#f3c58b');
  c.fillStyle = g; c.fillRect(0, 0, w, h);
  c.fillStyle = '#fbe6b8'; c.beginPath(); c.arc(w * 0.66, h * (0.4 - 0.02 * t), w * 0.12, 0, 7); c.fill();
  [['#b9694f', 0.56, 0.05, 0.9], ['#8d4a45', 0.66, 0.06, 2.2], ['#5a2f3a', 0.78, 0.07, 3.9]].forEach(([col, y, a, ph], i) => {
    c.fillStyle = col; c.beginPath(); c.moveTo(0, h);
    for (let x = 0; x <= 40; x++) c.lineTo((w * x) / 40, h * (y + a * Math.sin(x / (6 + i * 2) + ph + t * 0.12 * (i + 1))));
    c.lineTo(w, h); c.fill();
  });
}
function paintOcean(c, w, h, t) {
  const g = c.createLinearGradient(0, 0, 0, h);
  g.addColorStop(0, '#0e3b4f'); g.addColorStop(0.45, '#2f8a93'); g.addColorStop(1, '#07283b');
  c.fillStyle = g; c.fillRect(0, 0, w, h);
  for (let i = 0; i < 13; i++) {
    const y = h * (0.3 + i * 0.056), a = h * 0.004 * (i + 2);
    c.strokeStyle = `rgba(225,246,240,${0.1 + i * 0.03})`; c.lineWidth = h * 0.0016 * (i + 1); c.beginPath();
    for (let x = 0; x <= 48; x++) c[x ? 'lineTo' : 'moveTo']((w * x) / 48, y + a * Math.sin(x / 3.1 + i * 1.7 + t * (1 + i * 0.13)));
    c.stroke();
  }
}
function paintStreet(c, w, h, t) {
  c.fillStyle = '#2a2138'; c.fillRect(0, 0, w, h);
  const vx = w * 0.5, vy = h * 0.46;
  c.fillStyle = '#3b2c4b'; c.beginPath(); c.moveTo(vx, vy); c.lineTo(-w * 0.4, h); c.lineTo(w * 1.4, h); c.fill();
  for (let i = 0; i < 9; i++) {
    const d = ((i / 9 + t * 0.09) % 1) ** 2.2, s = d * 1.25 + 0.03;
    for (const side of [-1, 1]) {
      const x = vx + side * w * s, bh = h * s * 0.95;
      c.fillStyle = `rgb(${54 + d * 40},${40 + d * 18},${70 + d * 36})`; c.fillRect(x - w * s * 0.28, vy - bh * 0.7, w * s * 0.56, bh);
      c.fillStyle = side < 0 ? '#f0a36a' : '#73b7c4';
      for (let r = 0; r < 4; r++) c.fillRect(x - side * w * s * 0.2 - w * s * 0.04, vy - bh * (0.58 - r * 0.15), w * s * 0.08, bh * 0.06);
    }
    c.fillStyle = '#e9d9c0'; c.fillRect(vx - w * s * 0.012, vy + (h - vy) * d, w * s * 0.024, h * s * 0.05);
  }
}
const ASSETS = [
  { id: 'a1', kind: 'video', name: 'Night street.mp4', dur: 12, w: 1080, h: 1920, paint: paintStreet },
  { id: 'a2', kind: 'video', name: 'Ocean loop.mp4', dur: 9, w: 1920, h: 1080, paint: paintOcean },
  { id: 'a3', kind: 'image', name: 'Dunes.jpg', w: 1600, h: 1200, paint: paintDunes },
  { id: 'a4', kind: 'audio', name: 'Beat 120.wav', dur: 8, beat: true },
];
const asset = (id) => ASSETS.find((a) => a.id === id);

/** A two-bar kick / hat / bass loop, synthesised so the demo has sound without shipping a file. */
function beatWav() {
  const sr = 22050, n = sr * 8, d = new Int16Array(n);
  for (let i = 0; i < n; i++) {
    const t = i / sr, b = t % 0.5, h = (t + 0.25) % 0.5, bar = Math.floor(t / 2) % 4;
    const kick = Math.sin(2 * Math.PI * (48 * b + 9 * (1 - Math.exp(-b * 28)))) * Math.exp(-b * 9);
    const hat = (Math.random() * 2 - 1) * Math.exp(-h * 60) * 0.22;
    const bass = Math.sin(2 * Math.PI * [55, 65.4, 49, 58.3][bar] * t) * 0.24 * (0.4 + 0.6 * Math.min(1, b * 5));
    d[i] = clamp((kick * 0.7 + hat + bass) * 26000, -32000, 32000);
  }
  const buf = new ArrayBuffer(44 + n * 2), v = new DataView(buf), s = (o, x) => [...x].forEach((ch, i) => v.setUint8(o + i, ch.charCodeAt(0)));
  s(0, 'RIFF'); v.setUint32(4, 36 + n * 2, true); s(8, 'WAVEfmt '); v.setUint32(16, 16, true); v.setUint16(20, 1, true); v.setUint16(22, 1, true);
  v.setUint32(24, sr, true); v.setUint32(28, sr * 2, true); v.setUint16(32, 2, true); v.setUint16(34, 16, true); s(36, 'data'); v.setUint32(40, n * 2, true);
  new Int16Array(buf, 44).set(d);
  return new Blob([buf], { type: 'audio/wav' });
}
const beatPeaks = Array.from({ length: 160 }, (_, i) => { const b = (i / 20) % 0.5; return 0.25 + 0.7 * Math.exp(-b * 6); });

// ------------------------------------------------------------------ the document
const P = { comps: [], active: 0 };
function sampleProject() {
  const c = newComp('Night Ride', 1080, 1920, 30, 6);
  const nul = layer('null', 'Title control', c, { pr: { pos: prop([540, 1130], [key(12, [540, 1290], EASE.soft), key(40, [540, 1130], EASE.easy)]) } });
  const video = layer('video', 'Night street', c, { asset: 'a1' });
  const title = layer('text', 'NIGHT RIDE', c, {
    text: 'NIGHT\nRIDE', parent: nul.id, in: 10, mb: true,
    pr: { pos: prop([0, 0]), size: prop(290), track: prop(-6), lead: prop(88), op: prop(100, [key(12, 0, EASE.out), key(30, 100)]), scale: prop([100, 100], [key(12, [72, 72], EASE.soft), key(44, [100, 100])]) },
    fx: [makeFx('Drop Shadow', { dist: 14, soft: 40, op: 55 })],
  });
  const line = layer('shape', 'Underline', c, { parent: nul.id, in: 26, fill: '#f0a36a', pr: { pos: prop([0, 300]), w: prop(620, [key(28, 0, EASE.soft), key(58, 620)]), h: prop(18), round: prop(100) } });
  const ring = layer('shape', 'Ring', c, {
    shape: 'ellipse', noFill: true, stroke: '#f4dcc0', d3: false,
    pr: { pos: prop([540, 700]), w: prop(560), h: prop(560), sw_: prop(16), trim1: prop(100, [key(0, 0, EASE.easy), key(48, 100)]), rot: prop(-90, [key(0, -90, EASE.easy), key(170, 120)]) },
  });
  const grade = layer('adjust', 'Colour grade', c, { fx: [makeFx('Vignette', { amount: 55 }), makeFx('Hue/Saturation', { sat: 18 })] });
  const beat = layer('audio', 'Beat 120', c, { asset: 'a4' });
  c.layers = [grade, title, line, ring, nul, video, beat];
  c.markers = [{ t: 30, name: 'Drop' }, { t: 90, name: 'Verse' }];
  const intro = newComp('Logo sting', 1920, 1080, 30, 3, '#d9d2c5');
  intro.layers = [layer('shape', 'Star', intro, { shape: 'star', fill: '#b8493a', pr: { rot: prop(0, [key(0, -120, EASE.over), key(45, 0)]), w: prop(460), h: prop(460) } })];
  P.comps = [c, intro]; P.active = c.id;
}
const comp = () => P.comps.find((c) => c.id === P.active) || P.comps[0];
const lay = (id) => comp().layers.find((l) => l.id === id);

const H = { undo: [], redo: [] };
let pending = null;
const snap = () => JSON.stringify({ comps: P.comps, active: P.active });
function begin(label) { if (!pending) pending = { label, was: snap() }; }
function commit() {
  if (pending && pending.was !== snap()) { H.undo.push(pending); if (H.undo.length > 200) H.undo.shift(); H.redo.length = 0; }
  pending = null;
}
function edit(label, fn) { begin(label); const r = fn(); commit(); return r; }
function travel(from, to) {
  const h = from.pop(); if (!h) return null;
  to.push({ label: h.label, was: snap() });
  const d = JSON.parse(h.was); P.comps = d.comps; P.active = d.active;
  return h.label;
}

// ------------------------------------------------------------------ effects this demo can draw
const FX = {
  'Gaussian Blur': [['amount', 'Blurriness', 20, 0, 250]],
  'Directional Blur': [['amount', 'Blur Length', 30, 0, 300], ['angle', 'Direction', 0, -360, 360, '°']],
  Glow: [['radius', 'Glow Radius', 60, 0, 300], ['amount', 'Glow Intensity', 90, 0, 300, '%']],
  'Drop Shadow': [['op', 'Opacity', 50, 0, 100, '%'], ['angle', 'Direction', 135, -360, 360, '°'], ['dist', 'Distance', 20, 0, 400], ['soft', 'Softness', 20, 0, 300]],
  'Brightness & Contrast': [['b', 'Brightness', 10, -100, 100], ['c', 'Contrast', 15, -100, 100]],
  'Hue/Saturation': [['hue', 'Master Hue', 0, -360, 360, '°'], ['sat', 'Saturation', 0, -100, 100], ['lum', 'Lightness', 0, -100, 100]],
  Tint: [['amount', 'Amount to Tint', 100, 0, 100, '%']],
  Invert: [['amount', 'Blend With Original', 0, 0, 100, '%']],
  Mosaic: [['x', 'Horizontal Blocks', 24, 1, 200], ['y', 'Vertical Blocks', 42, 1, 200]],
  'Motion Tile': [['w', 'Output Width', 300, 100, 900, '%'], ['mirror', 'Mirror Edges', 1, 0, 1]],
  Vignette: [['amount', 'Amount', 50, 0, 100, '%']],
  'RGB Split': [['amount', 'Split', 14, 0, 200]],
};
const GENERIC = [['amount', 'Amount', 50, 0, 100, '%'], ['mix', 'Blend With Original', 0, 0, 100, '%']];
const fxDefs = (name) => FX[name] || GENERIC;
function makeFx(name, set = {}) {
  const f = { id: uid++, name, on: true, open: true, p: {} };
  for (const [k, , d] of fxDefs(name)) f.p[k] = prop(set[k] ?? d);
  return f;
}

// ------------------------------------------------------------------ preview renderer
const BLEND = { Normal: 'source-over', Multiply: 'multiply', Screen: 'screen', Overlay: 'overlay', Add: 'lighter', Darken: 'darken', Lighten: 'lighten', 'Color Dodge': 'color-dodge', 'Color Burn': 'color-burn', 'Soft Light': 'soft-light', 'Hard Light': 'hard-light', Difference: 'difference', Exclusion: 'exclusion', Hue: 'hue', Saturation: 'saturation', Color: 'color', Luminosity: 'luminosity' };
const canvas = (w, h) => { const c = document.createElement('canvas'); c.width = Math.max(1, w); c.height = Math.max(1, h); return c; };
const pool = [];
function off(w, h) {
  const c = pool.pop() || canvas(w, h);
  if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
  const x = c.getContext('2d');
  x.setTransform(1, 0, 0, 1, 0, 0); x.globalAlpha = 1; x.globalCompositeOperation = 'source-over'; x.filter = 'none'; x.clearRect(0, 0, w, h);
  return x;
}
const done = (x) => { if (pool.length < 12) pool.push(x.canvas); };

function blur(x, r) {
  if (r < 0.4) return;
  const { width: w, height: h } = x.canvas, k = Math.max(1, r / 3), t = off(Math.max(1, Math.round(w / k)), Math.max(1, Math.round(h / k)));
  t.imageSmoothingQuality = 'high';
  if ('filter' in t) t.filter = `blur(${r / k}px)`;
  t.drawImage(x.canvas, 0, 0, t.canvas.width, t.canvas.height);
  x.clearRect(0, 0, w, h); x.imageSmoothingQuality = 'high'; x.drawImage(t.canvas, 0, 0, w, h); done(t);
}
function applyFx(x, f, t, s) {
  const { width: w, height: h } = x.canvas, v = (k) => val(f.p[k], t), self = () => { const o = off(w, h); o.drawImage(x.canvas, 0, 0); return o; };
  const css = (flt) => { const o = self(); x.clearRect(0, 0, w, h); x.filter = flt; x.drawImage(o.canvas, 0, 0); x.filter = 'none'; done(o); };
  switch (f.name) {
    case 'Gaussian Blur': blur(x, v('amount') * s); break;
    case 'Directional Blur': {
      const o = self(), a = (v('angle') * Math.PI) / 180, n = 16, d = v('amount') * s; x.clearRect(0, 0, w, h);
      x.globalCompositeOperation = 'lighter'; x.globalAlpha = 1 / n;
      for (let i = 0; i < n; i++) x.drawImage(o.canvas, Math.sin(a) * d * (i / (n - 1) - 0.5), Math.cos(a) * d * (i / (n - 1) - 0.5));
      x.globalAlpha = 1; x.globalCompositeOperation = 'source-over'; done(o); break;
    }
    case 'Glow': { const o = self(); blur(o, v('radius') * s); x.globalCompositeOperation = 'lighter'; x.globalAlpha = clamp(v('amount') / 100, 0, 1); x.drawImage(o.canvas, 0, 0); x.globalAlpha = 1; x.globalCompositeOperation = 'source-over'; done(o); break; }
    case 'Drop Shadow': {
      const o = self(); o.globalCompositeOperation = 'source-in'; o.fillStyle = '#000'; o.fillRect(0, 0, w, h); blur(o, (v('soft') * s) / 2);
      const a = (v('angle') * Math.PI) / 180, d = v('dist') * s; x.globalCompositeOperation = 'destination-over'; x.globalAlpha = v('op') / 100;
      x.drawImage(o.canvas, Math.sin(a) * d, -Math.cos(a) * d); x.globalAlpha = 1; x.globalCompositeOperation = 'source-over'; done(o); break;
    }
    case 'Brightness & Contrast': css(`brightness(${1 + v('b') / 100}) contrast(${1 + v('c') / 100})`); break;
    case 'Hue/Saturation': css(`hue-rotate(${v('hue')}deg) saturate(${1 + v('sat') / 100}) brightness(${1 + v('lum') / 100})`); break;
    case 'Tint': css(`grayscale(${v('amount') / 100})`); break;
    case 'Invert': css(`invert(${1 - v('amount') / 100})`); break;
    case 'Mosaic': { const a = Math.max(1, Math.round(v('x'))), b = Math.max(1, Math.round(v('y'))), o = off(a, b); o.drawImage(x.canvas, 0, 0, a, b); x.clearRect(0, 0, w, h); x.imageSmoothingEnabled = false; x.drawImage(o.canvas, 0, 0, w, h); x.imageSmoothingEnabled = true; done(o); break; }
    case 'Motion Tile': { const o = self(), n = v('w') / 100; x.clearRect(0, 0, w, h); const m = 3; for (let i = -m; i <= m; i++) for (let j = -m; j <= m; j++) { x.save(); x.translate(w / 2 + (i * w) / n, h / 2 + (j * h) / n); x.scale(v('mirror') > 0.5 && i % 2 ? -1 / n : 1 / n, v('mirror') > 0.5 && j % 2 ? -1 / n : 1 / n); x.drawImage(o.canvas, -w / 2, -h / 2); x.restore(); } done(o); break; }
    case 'Vignette': { const g = x.createRadialGradient(w / 2, h / 2, Math.min(w, h) * 0.3, w / 2, h / 2, Math.hypot(w, h) * 0.56); g.addColorStop(0, 'rgba(0,0,0,0)'); g.addColorStop(1, `rgba(0,0,0,${v('amount') / 100})`); x.globalCompositeOperation = 'source-atop'; x.fillStyle = g; x.fillRect(0, 0, w, h); x.globalCompositeOperation = 'source-over'; break; }
    case 'RGB Split': {
      const o = self(), d = v('amount') * s; x.clearRect(0, 0, w, h); x.globalCompositeOperation = 'lighter';
      [['#f00', -d], ['#0f0', 0], ['#00f', d]].forEach(([c, dx]) => { const q = off(w, h); q.drawImage(o.canvas, 0, 0); q.globalCompositeOperation = 'multiply'; q.fillStyle = c; q.fillRect(0, 0, w, h); q.globalCompositeOperation = 'destination-in'; q.drawImage(o.canvas, 0, 0); x.drawImage(q.canvas, dx, 0); done(q); });
      x.globalCompositeOperation = 'source-over'; done(o); break;
    }
  }
}

const meas = canvas(1, 1).getContext('2d');
const fontOf = (l, size) => `${l.weight} ${size}px "${l.font}", system-ui, sans-serif`;
function textLines(l, f) {
  const size = val(l.pr.size, f), tr = (val(l.pr.track, f) / 1000) * size * 10;
  meas.font = fontOf(l, size);
  return { size, tr, lead: (val(l.pr.lead, f) / 100) * size, rows: l.text.split('\n').map((s) => { const ch = [...s].map((c) => ({ c, w: meas.measureText(c).width + tr })); return { ch, w: ch.reduce((a, b) => a + b.w, 0) - (ch.length ? tr : 0) }; }) };
}
/** The layer's own box in layer space, centred on the anchor origin: [halfW, halfH]. */
function half(l, c, f) {
  if (l.type === 'text') { const t = textLines(l, f); return [Math.max(30, ...t.rows.map((r) => r.w / 2)), Math.max(20, (t.rows.length * t.lead) / 2)]; }
  if (l.type === 'shape') return [Math.max(4, val(l.pr.w, f) / 2), Math.max(4, val(l.pr.h, f) / 2)];
  if (l.asset && l.type !== 'audio') { const a = asset(l.asset); if (!a) return [100, 100]; const k = Math.max(c.w / a.w, c.h / a.h); return [(a.w * k) / 2, (a.h * k) / 2]; }
  if (l.type === 'null') return [60, 60];
  if (l.type === 'comp') { const s = P.comps.find((x) => x.id === l.comp); return s ? [s.w / 2, s.h / 2] : [100, 100]; }
  return [c.w / 2, c.h / 2];
}
const cam = (c, f) => { const k = c.layers.find((l) => l.type === 'camera' && l.on && f >= l.in && f < l.out); return k ? { x: val(k.pr.pos, f)[0] - c.w / 2, y: val(k.pr.pos, f)[1] - c.h / 2, z: val(k.pr.zoom, f) / 100, r: val(k.pr.rot, f) } : null; };
function matrix(l, c, f, depth = 0) {
  const p = l.pr, a = val(p.anchor, f), pos = val(p.pos, f), s = val(p.scale, f), m = new DOMMatrix();
  const up = l.parent && depth < 16 ? c.layers.find((x) => x.id === l.parent) : null;
  if (up) m.multiplySelf(matrix(up, c, f, depth + 1));
  else if (l.d3) { const k = cam(c, f); if (k) { m.translateSelf(c.w / 2, c.h / 2); m.scaleSelf(k.z, k.z); m.rotateSelf(-k.r); m.translateSelf(-c.w / 2 - k.x, -c.h / 2 - k.y); } }
  m.translateSelf(pos[0], pos[1]);
  let kx = 1, ky = 1;
  if (l.d3) { const z = 2000 / Math.max(200, 2000 + val(p.z, f)); kx = z * Math.cos((val(p.ry, f) * Math.PI) / 180) || 0.001; ky = z * Math.cos((val(p.rx, f) * Math.PI) / 180) || 0.001; }
  m.rotateSelf(val(p.rot, f)); m.scaleSelf((s[0] / 100) * kx || 0.001, (s[1] / 100) * ky || 0.001); m.translateSelf(-a[0], -a[1]);
  return m;
}
function shapePath(x, l, f) {
  const w = val(l.pr.w, f), h = val(l.pr.h, f); x.beginPath();
  if (l.shape === 'ellipse') x.ellipse(0, 0, w / 2, h / 2, 0, 0, Math.PI * 2);
  else if (l.shape === 'rect') { const r = (Math.min(w, h) / 2) * clamp(val(l.pr.round, f) / 100, 0, 1); x.roundRect ? x.roundRect(-w / 2, -h / 2, w, h, r) : x.rect(-w / 2, -h / 2, w, h); }
  else { const n = Math.max(3, Math.round(val(l.pr.points, f))), star = l.shape === 'star', m = star ? n * 2 : n; for (let i = 0; i < m; i++) { const a = -Math.PI / 2 + (i * 2 * Math.PI) / m, r = star && i % 2 ? 0.45 : 1; x[i ? 'lineTo' : 'moveTo']((Math.cos(a) * w * r) / 2, (Math.sin(a) * h * r) / 2); } x.closePath(); }
}
const srcTime = (l, f, fps) => { const t = (((l.reverse ? l.out - f : f - l.in) / fps) * l.speed) / 100; return Math.max(0, t); };
function content(x, l, c, f, depth) {
  const [hw, hh] = half(l, c, f);
  if (l.type === 'text') {
    const t = textLines(l, f), rev = val(l.pr.reveal, f) / 100, total = t.rows.reduce((a, r) => a + r.ch.length, 0), sw = val(l.pr.sw, f);
    let i = 0; x.font = fontOf(l, t.size); x.textBaseline = 'middle'; x.textAlign = 'left'; x.lineJoin = 'round';
    t.rows.forEach((r, n) => {
      let cx = l.align === 'left' ? -hw : l.align === 'right' ? hw - r.w : -r.w / 2; const cy = (n - (t.rows.length - 1) / 2) * t.lead + t.size * 0.04;
      for (const g of r.ch) { const k = clamp(rev * (total + 3) - i, 0, 3) / 3; if (k > 0) { const was = x.globalAlpha; x.globalAlpha = was * k; const y = cy + (1 - k) * t.size * 0.3; if (sw > 0) { x.strokeStyle = l.stroke; x.lineWidth = sw * 2; x.strokeText(g.c, cx, y); } x.fillStyle = l.fill; x.fillText(g.c, cx, y); x.globalAlpha = was; } cx += g.w; i++; }
    });
  } else if (l.type === 'shape') {
    shapePath(x, l, f);
    if (!l.noFill) { x.fillStyle = l.fill; x.fill(); }
    const sw = val(l.pr.sw_, f);
    if (sw > 0) {
      const len = l.shape === 'ellipse' ? Math.PI * (3 * (hw + hh) - Math.sqrt((3 * hw + hh) * (hw + 3 * hh))) : l.shape === 'rect' ? 4 * (hw + hh) : 8 * (hw + hh);
      const a = val(l.pr.trim0, f) / 100, b = val(l.pr.trim1, f) / 100; x.strokeStyle = l.stroke; x.lineWidth = sw; x.lineCap = 'round';
      if (b > a) { if (b - a < 0.999) { x.setLineDash([len * (b - a), len * 2]); x.lineDashOffset = -len * a; } x.stroke(); x.setLineDash([]); }
    }
  } else if (l.type === 'solid') { x.fillStyle = l.fill; x.fillRect(-hw, -hh, hw * 2, hh * 2); }
  else if (l.type === 'comp') { const s = P.comps.find((q) => q.id === l.comp); if (s && depth < 4) { const o = off(Math.round(s.w / 3), Math.round(s.h / 3)); render(o, s, clamp(Math.round(srcTime(l, f, c.fps) * s.fps), 0, s.dur - 1), 1 / 3, depth + 1); x.drawImage(o.canvas, -hw, -hh, hw * 2, hh * 2); done(o); } }
  else if (l.asset) {
    const a = asset(l.asset); if (!a) return;
    if (a.paint) { x.save(); x.translate(-hw, -hh); x.beginPath(); x.rect(0, 0, hw * 2, hh * 2); x.clip(); a.paint(x, hw * 2, hh * 2, a.kind === 'video' ? srcTime(l, f, c.fps) : 0); x.restore(); }
    else if (a.el && (a.kind === 'image' || a.el.readyState >= 2)) x.drawImage(a.el, -hw, -hh, hw * 2, hh * 2);
  }
}
function maskClip(x, l, m, f) {
  const o = off(x.canvas.width, x.canvas.height); let first = true;
  for (const k of l.masks) {
    if (!k.on) continue;
    const q = off(x.canvas.width, x.canvas.height); q.setTransform(m); const w = val(k.p.w, f) + val(k.p.exp, f) * 2, h = val(k.p.h, f) + val(k.p.exp, f) * 2, cx = val(k.p.x, f), cy = val(k.p.y, f);
    q.fillStyle = '#fff'; q.beginPath(); if (k.shape === 'ellipse') q.ellipse(cx, cy, Math.max(0, w / 2), Math.max(0, h / 2), 0, 0, 7); else q.rect(cx - w / 2, cy - h / 2, w, h); q.fill(); q.setTransform(1, 0, 0, 1, 0, 0);
    blur(q, (val(k.p.feather, f) * Math.hypot(m.a, m.b)) / 2);
    if (k.inv) { q.globalCompositeOperation = 'source-out'; q.fillStyle = '#fff'; q.fillRect(0, 0, q.canvas.width, q.canvas.height); }
    o.globalCompositeOperation = first ? 'source-over' : k.mode === 'Subtract' ? 'destination-out' : k.mode === 'Intersect' ? 'destination-in' : 'source-over'; o.globalAlpha = val(k.p.op, f) / 100; o.drawImage(q.canvas, 0, 0); done(q); first = false;
  }
  if (!first) { x.globalCompositeOperation = 'destination-in'; x.drawImage(o.canvas, 0, 0); x.globalCompositeOperation = 'source-over'; }
  done(o);
}
function drawLayer(l, c, f, s, depth) {
  const x = off(Math.round(c.w * s), Math.round(c.h * s)), base = new DOMMatrix([s, 0, 0, s, 0, 0]), at = (g) => base.multiply(matrix(l, c, g));
  const moving = l.mb && c.mb && Object.values(l.pr).some((p) => p.k.length > 1);
  if (moving) { const n = 6; x.globalCompositeOperation = 'lighter'; for (let i = 0; i < n; i++) { const g = f + (i / (n - 1) - 0.5) * 0.5; x.globalAlpha = 1 / n; x.setTransform(at(g)); content(x, l, c, g, depth); } x.globalCompositeOperation = 'source-over'; x.globalAlpha = 1; }
  else { x.setTransform(at(f)); content(x, l, c, f, depth); }
  x.setTransform(1, 0, 0, 1, 0, 0);
  if (l.masks.length) maskClip(x, l, at(f), f);
  for (const e of l.fx) if (e.on) applyFx(x, e, f, s);
  return x;
}
/** Draw composition `c` at frame `f` into context `x`, whose canvas is c.w*s by c.h*s. */
function render(x, c, f, s, depth = 0, clear = true) {
  const W = x.canvas.width, Hh = x.canvas.height;
  if (clear) { x.setTransform(1, 0, 0, 1, 0, 0); x.globalCompositeOperation = 'source-over'; x.globalAlpha = 1; x.fillStyle = c.bg; x.fillRect(0, 0, W, Hh); }
  const solo = c.layers.some((l) => l.solo), mattes = new Set(c.layers.filter((l) => l.matte).map((l) => l.matte.id));
  for (let i = c.layers.length - 1; i >= 0; i--) {
    const l = c.layers[i];
    if (!l.on || (solo && !l.solo) || f < l.in || f >= l.out || mattes.has(l.id) || ['audio', 'null', 'camera', 'light'].includes(l.type)) continue;
    const op = clamp(val(l.pr.op, f) / 100, 0, 1);
    if (l.type === 'adjust') {
      if (!l.fx.some((e) => e.on)) continue;
      const o = off(W, Hh); o.drawImage(x.canvas, 0, 0); for (const e of l.fx) if (e.on) applyFx(o, e, f, s);
      if (l.masks.length) maskClip(o, l, new DOMMatrix([s, 0, 0, s, 0, 0]).multiply(matrix(l, c, f)), f);
      x.globalAlpha = op; x.drawImage(o.canvas, 0, 0); x.globalAlpha = 1; done(o); continue;
    }
    const o = drawLayer(l, c, f, s, depth);
    const mt = l.matte && c.layers.find((q) => q.id === l.matte.id);
    if (mt && f >= mt.in && f < mt.out) {
      const m = drawLayer(mt, c, f, s, depth);
      if (l.matte.luma) { const d = m.getImageData(0, 0, W, Hh), a = d.data; for (let k = 0; k < a.length; k += 4) a[k + 3] = ((a[k] * 0.3 + a[k + 1] * 0.59 + a[k + 2] * 0.11) * a[k + 3]) / 255; m.putImageData(d, 0, 0); }
      o.globalCompositeOperation = l.matte.inv ? 'destination-out' : 'destination-in'; o.drawImage(m.canvas, 0, 0); o.globalCompositeOperation = 'source-over'; done(m);
    }
    x.globalAlpha = op; x.globalCompositeOperation = BLEND[l.blend] || 'source-over'; x.drawImage(o.canvas, 0, 0); x.globalAlpha = 1; x.globalCompositeOperation = 'source-over'; done(o);
  }
}
