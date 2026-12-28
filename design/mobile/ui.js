'use strict';
/* The Mobicraft phone UI, as a prototype. Regions are drawn by one function each (top, transport,
   timeline, panel, dock, sheet, page); every button names an action (data-a="name|argument").
   DESIGN.md says what each region is for, surface-map.json which EffectCraft command it runs. */

// ------------------------------------------------------------------ icons: drawn for this project, 24 px grid
const IC = {
  map: 'M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2zM9 4v14M15 6v14', chart: 'M4 20h16M7 20v-7M12 20V6M17 20v-10', cube: 'M12 3l8 4.5v9L12 21l-8-4.5v-9zM4 7.500l8 4.500 8-4.500M12 12v9', group: 'M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4M8 8h8v8H8z', stagger: 'M4 6h8M8 12h8M12 18h8', safe: 'M12 3l7 3v5c0 5-3 8-7 10-4-2-7-5-7-10V6z', fxp: 'M5 19l9-9M14 4v4M12 6h4M19 9v4M17 11h4M6 5v3M4.500 6.500h3', path: 'M5 19C5 9 19 15 19 5M3 17h4v4H3zM17 3h4v4h-4z', news: 'M4 5h13v14H6a2 2 0 01-2-2zM17 9h3v8a2 2 0 01-2 2M7 9h7M7 13h7M7 16h4', clock: 'M12 4a8 8 0 100 16 8 8 0 000-16M12 8v4l3 2',
  back: 'M15 5l-7 7 7 7', fwd: 'M9 5l7 7-7 7', down: 'M6 9l6 6 6-6', up: 'M6 15l6-6 6 6', close: 'M6 6l12 12M18 6L6 18', check: 'M5 12.5l4.5 4.5L19 7.5', plus: 'M12 5v14M5 12h14', minus: 'M5 12h14',
  undo: 'M8 5L4 9l4 4M4 9h10a6 6 0 010 12h-3', redo: 'M16 5l4 4-4 4M20 9H10a6 6 0 000 12h3', more: 'M12 5v.01M12 12v.01M12 19v.01',
  play: 'M8 5.5v13l11-6.500z', pause: 'M8 5v14M16 5v14', prevf: 'M17 6l-8 6 8 6zM6 6v12', nextf: 'M7 6l8 6-8 6zM18 6v12', full: 'M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5', view: 'M4 7h10M18 7h2M4 17h2M10 17h10M16 5v4M8 15v4',
  video: 'M4 6h11v12H4zM15 10.500l5-3v9l-5-3', image: 'M4 5h16v14H4zM4 16l5-5 4 4 2.500-2.500L20 17M15.500 9v.01', audio: 'M4 10v4M8 7v10M12 4v16M16 8v8M20 10.500v3', text: 'M5 7V5h14v2M12 5v14M9 19h6', shape: 'M4 11h9v9H4zM10 8a5 5 0 1110 0 5 5 0 01-5 5', solid: 'M5 5h14v14H5z',
  adjust: 'M12 4a8 8 0 100 16 8 8 0 000-16zM12 4v16M12 9h7M12 14h7.500', nul: 'M6 6h12v12H6zM6 6l12 12', camera: 'M3 8h4l2-3h6l2 3h4v11H3zM12 10a3.300 3.300 0 100 6.600 3.300 3.300 0 000-6.600', light: 'M9 18h6M10 21h4M8 14a6 6 0 118 0c-.7.7-1 1.300-1 2H9c0-.7-.3-1.300-1-2', comp: 'M4 7h16v12H4zM7 7V4h10v3', eye: 'M2.500 12S6 6 12 6s9.500 6 9.500 6-3.500 6-9.500 6-9.500-6-9.500-6zM12 9.500a2.500 2.500 0 100 5 2.500 2.500 0 000-5', eyeoff: 'M4 4l16 16M9 6.500A9 9 0 0112 6c6 0 9.500 6 9.500 6a17 17 0 01-3 3.500M6 8a17 17 0 00-3.500 4S6 18 12 18a9 9 0 003.500-.7',
  move: 'M12 3v18M3 12h18M9.500 5.500L12 3l2.500 2.500M9.500 18.500L12 21l2.500-2.500M5.500 9.500L3 12l2.500 2.500M18.500 9.500L21 12l-2.500 2.500', fx: 'M12 3l1.800 5.200L19 10l-5.200 1.800L12 17l-1.800-5.200L5 10l5.200-1.800zM18.500 16v5M16 18.500h5', graph: 'M4 4v16h16M7 17c6 0 5-10 12-10', split: 'M12 3v18M8 8H4v8h4M16 8h4v8h-4', copy: 'M8 8h12v12H8zM16 8V4H4v12h4', trash: 'M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13',
  blend: 'M9 5a6 6 0 100 12A6 6 0 009 5zM15 7a6 6 0 100 12 6 6 0 000-12', mask: 'M4 4h16v16H4zM12 8a4 4 0 100 8 4 4 0 000-8', link: 'M10 14a4 4 0 006 0l3-3a4 4 0 00-6-6l-1 1M14 10a4 4 0 00-6 0l-3 3a4 4 0 006 6l1-1', speed: 'M4 17a8.500 8.500 0 1116 0M12 16l4-6', layers: 'M12 4l8 4-8 4-8-4zM4 12l8 4 8-4M4 16l8 4 8-4', trim: 'M5 5v14M5 12h13M14 8l4 4-4 4', trimr: 'M19 5v14M19 12H6M10 8l-4 4 4 4', color: 'M12 4c4 5 6 7.500 6 10.500a6 6 0 01-12 0C6 11.500 8 9 12 4z', pen: 'M5 19l1-5L16 4l4 4L10 18zM13 7l4 4', folder: 'M3 6h7l2 2h9v11H3z', marker: 'M7 4h10v11l-5 5-5-5z', history: 'M4 12a8 8 0 108-8 8 8 0 00-6 2.700M5 3v4h4M12 8v4l3 2', gear: 'M12 9a3 3 0 100 6 3 3 0 000-6M12 3v3M12 18v3M3 12h3M18 12h3M5.600 5.600l2.100 2.100M16.300 16.300l2.100 2.100M5.600 18.400l2.100-2.100M16.300 7.700l2.100-2.100', update: 'M12 4v11M7.500 10.500L12 15l4.500-4.500M4 20h16', grid: 'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z', search: 'M10.500 4a6.500 6.500 0 100 13 6.500 6.500 0 000-13zM15.500 15.500L21 21', prevk: 'M8 7l-5 5 5 5M16 7.500l4.500 4.500-4.500 4.500-4.500-4.500z', nextk: 'M16 7l5 5-5 5M8 7.500L3.500 12 8 16.500l4.500-4.500z', reset: 'M5 12a7 7 0 107-7H7M9.500 2.500L7 5l2.500 2.500', names: 'M4 6h16M4 12h9M4 18h13', star: 'M12 4l2.400 5.200 5.600.700-4.100 3.900 1.100 5.600L12 16.600 7 19.400l1.100-5.600L4 9.900l5.600-.7z', lock: 'M6 11h12v9H6zM8.500 11V8a3.500 3.500 0 017 0v3', drop: 'M14 5l5 5M16.500 7.500L8 16l-3.500 3.500M10 8l6 6', home: 'M4 11l8-7 8 7v9h-5v-6H9v6H4z', share: 'M12 15V4M8 8l4-4 4 4M5 13v7h14v-7', hold: 'M4 18h8V7h8', lin: 'M5 19L19 5', ease: 'M4 19c9 0 7-14 16-14', paste: 'M8 5H5v15h14V5h-3M9 3h6v4H9z',
};
const ic = (n) => `<svg class="i" viewBox="0 0 24 24" aria-hidden="true"><path d="${IC[n] || IC.grid}"${n === 'play' ? ' fill="currentColor"' : n === 'more' ? ' stroke-width="3.2"' : ''}/></svg>`;
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const $ = (s, r = document) => r.querySelector(s);
const app = $('#app');
const ib = (a, icon, label, o = {}) => `<button class="ib" data-a="${a}" aria-label="${label}"${o.on !== undefined ? ` aria-pressed="${!!o.on}"` : ''}${o.off ? ' disabled' : ''}>${ic(icon)}</button>`;
const chip = (a, label, on, icon = '') => `<button class="chip" data-a="${esc(a)}"${on === undefined ? '' : ` aria-pressed="${!!on}"`}>${icon ? ic(icon) : ''}${esc(label)}</button>`;

// ------------------------------------------------------------------ UI state
const ui = {
  mode: 'port', page: null, sheet: null, panel: null, sub: null, sel: null, focus: 'pos.0', mul: 1, f: 44, playing: false, keys: [], clip: null, styleClip: null,
  zoom: 2, x0: 0, names: 1, split: {}, view: { z: 1, x: 0, y: 0 }, q: 0.5, safe: false, grid: false, loop: true, snap: true, full: false, mpath: true, many: null, pen: null, camMode: 'pan', shy: false,
  open: new Set(), msg: null, fav: new Set(['Gaussian Blur', 'Glow', 'Drop Shadow']), cat: 'Favourites', query: '', graph: 'value', pickCol: null, recent: ['#ffffff', '#f0a36a', '#e8745a', '#2f8a93', '#26456b', '#101113'],
  pickMedia: new Set(), mediaTab: 'all', nc: { name: 'My composition', w: 1080, h: 1920, fps: 30, sec: 10, bg: '#101113' }, ex: { fmt: 'MP4 (H.264)', res: 1080, fps: 30, q: 'High' }, up: 'found', prog: 0, dev: '390x844', nav: 'gesture', auto: true, light: true, left: false,
};
sampleProject();
const sel = () => (ui.sel ? lay(ui.sel) : null);
const R = {}; // number fields on screen: path -> {label, step, min, max, unit}

function propAt(path, l = sel()) {
  const [a, b, c] = path.split('.');
  if (!l) return null;
  if (a === 'fx') { const e = l.fx.find((x) => x.id === +b); return e ? { p: e.p[c], i: null } : null; }
  if (a === 'mask') { const m = l.masks.find((x) => x.id === +b); return m ? { p: m.p[c], i: null } : null; }
  if (a === 'own') return { own: l, key: b };
  return l.pr[a] ? { p: l.pr[a], i: b === undefined ? null : +b } : null;
}
function getNum(path) { const q = propAt(path); if (!q) return 0; if (q.own) return q.own[q.key]; const v = val(q.p, ui.f); return q.i === null ? v : v[q.i]; }
function putNum(path, n) {
  const q = propAt(path), d = R[path] || {}; if (!q) return;
  n = clamp(Math.round(n * 1000) / 1000, d.min ?? -1e5, d.max ?? 1e5);
  if (q.own) { q.own[q.key] = n; if (q.key === 'speed') fitSpeed(q.own); return; }
  let v = val(q.p, ui.f);
  if (q.i !== null) { v = [...v]; const was = v[q.i]; v[q.i] = n; if (path.startsWith('scale') && ui.linkScale !== false) v[1 - q.i] = was ? (v[1 - q.i] * n) / was : n; }
  else v = n;
  setVal(q.p, ui.f, v);
}
const fmt = (n) => { const r = Math.round(n * 100) / 100; return (Math.abs(r) >= 1000 ? Math.round(r) : Math.abs(r) >= 100 ? Math.round(r * 10) / 10 : r).toString().replace('-', '\u2212'); };
function tc(f, c = comp()) { const s = Math.floor(f / c.fps), p = (n) => String(n).padStart(2, '0'); return `${p(Math.floor(s / 60))}:${p(s % 60)}:${p(Math.floor(f % c.fps))}`; }
let msgT;
function say(t) { ui.msg = t; clearTimeout(msgT); msgT = setTimeout(() => { ui.msg = null; drawTop(); }, 2400); drawTop(); }
function act(label, fn, tell) { const r = edit(label, fn); draw(); if (tell !== false) say(tell || label); return r; }

// ------------------------------------------------------------------ layout
function layout() {
  const W = app.clientWidth, Hh = app.clientHeight;
  ui.mode = W >= 760 && Hh >= 560 ? 'tab' : W > Hh * 1.1 ? 'land' : 'port';
  app.className = ui.mode;
  const phone = matchMedia('(max-width: 760px), (pointer: coarse)').matches;
  const bars = ui.mode === 'land' ? { st: 0, sb: 0, sl: 30, sr: ui.nav === 'buttons' ? 48 : 24 } : { st: 28, sb: ui.nav === 'buttons' ? 48 : 24, sl: 0, sr: 0 };
  const inset = (k, n) => (phone && n ? `max(${n}px, env(safe-area-inset-${k}, 0px))` : n + 'px');
  const S = app.style; S.setProperty('--st', inset('top', bars.st)); S.setProperty('--sb', inset('bottom', bars.sb)); S.setProperty('--sl', inset('left', bars.sl)); S.setProperty('--sr', inset('right', bars.sr));
  const c = comp(), tall = c.h > c.w;
  const free = ui.mode === 'land' ? W - bars.sl - bars.sr - 16 - 66 : Hh - bars.st - bars.sb - 48 - 48 - 16 - 62;
  const share = ui.split[ui.mode] ?? (ui.mode === 'port' && ui.panel ? (Hh < 700 ? 0.32 : ui.panel === 'graph' ? 0.4 : null) : null) ?? (ui.mode === 'land' ? 0.42 : ui.mode === 'tab' ? 0.56 : tall ? 0.52 : 0.4);
  const snug = ui.mode === 'land' && W < 780, lo = ui.mode === 'land' ? (snug ? 300 : 324) : 132, hi = free - (ui.mode === 'land' ? 200 : 188);
  const stage = Math.round(clamp(share * free, Math.min(lo, hi), Math.max(lo, hi))), tight = ui.mode === 'land' && free - stage < 320;
  ui.free = free; S.setProperty('--stage', stage + 'px'); app.classList.toggle('slim', W < 350 || snug); app.classList.toggle('tight', tight);
  if (tight !== ui.tight) { ui.tight = tight; ui.names = tight ? 0 : 1; } // little room sideways: icons only, names on request
  S.setProperty('--names', [46, ui.mode === 'tab' ? 200 : tight ? 112 : 158][+ui.names] + 'px');
}
const showsPanel = () => ui.panel || (ui.mode === 'tab' ? (sel() ? 'transform' : 'project') : null);

// ------------------------------------------------------------------ regions
function shell() {
  app.innerHTML = '<div class="s0"></div><header class="top"></header><section class="stage" aria-label="Preview"><canvas id="cv"></canvas><canvas id="ov"></canvas></section><div class="trans"></div><div class="split" role="separator" aria-label="Resize preview"></div><section class="work"></section><section class="side"></section><nav class="dock"></nav><div class="s1"></div><div id="over"></div>';
}
function drawTop() {
  const c = comp(), t = $('.top', app); if (!t) return;
  const mid = ui.msg ? `<div class="title msg" role="status"><span>${esc(ui.msg)}</span></div>` : `<button class="title" data-a="sheet|comps" aria-label="Switch composition"><b>${esc(c.name)}</b>${ic('down')}</button>`;
  t.innerHTML = ib('home', 'home', 'Home') + mid + ib('undo', 'undo', 'Undo', { off: !H.undo.length }) + ib('redo', 'redo', 'Redo', { off: !H.redo.length }) + ib('sheet|menu', 'more', 'More') + `<button class="btn pri" data-a="page|export">Export</button>`;
}
function drawTrans() {
  const c = comp();
  $('.trans', app).innerHTML = `<button class="time" data-a="goto" aria-label="Current time. Tap to type, drag to step frames"><span id="tc">${tc(ui.f)}</span><small>${tc(c.dur)}</small></button><span class="gap"></span>${ib('step|-1', 'prevf', 'Previous frame')}<button class="play" data-a="play" aria-label="${ui.playing ? 'Pause' : 'Play'}">${ic(ui.playing ? 'pause' : 'play')}</button>${ib('step|1', 'nextf', 'Next frame')}<span class="gap"></span>${ib('sheet|view', 'view', 'Preview options')}${ib('full', 'full', 'Full screen', { on: ui.full })}`;
}

const DOCK = {
  none: [['sheet|add', 'media', 'image', 'page|media'], ['text', 'Text', 'text', 'add|text'], ['shape', 'Shape', 'shape', 'sheet|shapes'], ['audio', 'Audio', 'audio', 'media|audio'], ['project', 'Project', 'folder', 'panel|project'], ['markers', 'Markers', 'marker', 'panel|markers'], ['comp', 'Comp', 'comp', 'sheet|compset'], ['tools', 'All tools', 'grid', 'page|tools'], ['history', 'History', 'history', 'panel|history']],
};
function dockItems() {
  const l = sel(), other = penDock() || manyDock(); if (other) return other;
  if (ui.keys.length) return [['ks', 'Easy ease', 'ease', 'ease|easy'], ['kl', 'Linear', 'lin', 'ease|linear'], ['kh', 'Hold', 'hold', 'ease|hold'], ['graph', 'Graph', 'graph', 'panel|graph'], '-', ['kc', 'Copy', 'copy', 'copykeys'], ['kp', 'Paste', 'paste', 'pastekeys'], ['kd', 'Delete', 'trash', 'delkeys'], ['kx', 'Done', 'check', 'donekeys']];
  if (!l) return DOCK.none.map((d) => (d[0] === 'sheet|add' ? ['media', 'Media', 'image', 'page|media'] : d));
  const own = { text: ['text', 'Text', 'text', 'panel|text'], shape: ['shape', 'Shape', 'shape', 'panel|shape'], audio: ['audio', 'Audio', 'audio', 'panel|audio'], solid: ['fill', 'Colour', 'color', 'color|own.fill'], camera: ['camera', 'Camera', 'camera', 'panel|camera'], map: ['map', 'Map', 'map', 'panel|map'], chart: ['chart', 'Chart', 'chart', 'panel|chart'], comp: ['open', 'Open', 'comp', 'opencomp'], video: ['speed', 'Speed', 'speed', 'panel|speed'] }[l.type];
  const seen = !['audio'].includes(l.type), pix = seen && !['null', 'camera', 'light'].includes(l.type), out = [];
  if (own) out.push(own);
  if (seen) out.push(['transform', 'Transform', 'move', 'panel|transform']);
  if (pix || l.type === 'null') out.push(['effects', 'Effects', 'fx', 'panel|effects']);
  out.push(['graph', 'Graph', 'graph', 'panel|graph'], '-', ['split', 'Split', 'split', 'split'], ['dup', 'Duplicate', 'copy', 'dup'], ['del', 'Delete', 'trash', 'del'], ['ti', 'Trim in', 'trim', 'trim|in'], ['to', 'Trim out', 'trimr', 'trim|out'], '-');
  if (pix) out.push(['blend', 'Blend', 'blend', 'panel|blend'], ['mask', 'Mask', 'mask', 'panel|mask']);
  if (seen) out.push(['parent', 'Parent', 'link', 'panel|parent']);
  if (l.type === 'video') out.push(['audio', 'Audio', 'audio', 'panel|audio']);
  if (l.type === 'audio' || l.type === 'comp') out.push(['speed', 'Speed', 'speed', 'panel|speed']);
  out.push(['layer', 'Layer', 'layers', 'panel|layer'], ['tools', 'All tools', 'grid', 'page|tools']);
  return out;
}
function drawDock() {
  const d = $('.dock', app), s = $('.dk-s', d), keep = s ? [s.scrollLeft, s.scrollTop] : [0, 0], who = `${ui.sel}/${!!ui.keys.length}`;
  d.innerHTML = `<button class="dk add" data-a="sheet|add">${ic('plus')}<span>Add</span></button><div class="dk-s">${dockItems().map((x) => (x === '-' ? '<hr>' : `<button class="dk" data-a="${x[3]}" aria-pressed="${ui.panel === x[0]}">${ic(x[2])}<span>${x[1]}</span></button>`)).join('')}</div>`;
  if (drawDock.who === who) { $('.dk-s', d).scrollLeft = keep[0]; $('.dk-s', d).scrollTop = keep[1]; }
  drawDock.who = who;
}

// ---- timeline
const thumbs = {};
function thumb(a) {
  if (!thumbs[a.id]) { const k = canvas(64, 64), x = k.getContext('2d'); if (a.paint) { const z = 64 / Math.min(a.w, a.h); x.translate(32 - (a.w * z) / 2, 32 - (a.h * z) / 2); a.paint(x, a.w * z, a.h * z, 1); } else if (a.el) { try { x.drawImage(a.el, 0, 0, 64, 64); } catch (e) { return ''; } } thumbs[a.id] = k.toDataURL('image/jpeg', 0.7); }
  return thumbs[a.id];
}
const wave = (pk) => { const n = pk.length; return `<svg class="wv" viewBox="0 0 ${n} 100" preserveAspectRatio="none" aria-hidden="true"><path d="M0 50${pk.map((p, i) => `L${i} ${50 - p * 46}`).join('')}L${n} 50${[...pk].reverse().map((p, i) => `L${n - i} ${50 + p * 46}`).join('')}Z"/></svg>`; };
const laneW = () => Math.max(60, ($('.ruler', app)?.clientWidth || 240));
/** The playhead stays at this place in the lane and time slides under it, so any drag on the timeline scrubs. */
const headX = () => Math.round(laneW() * 0.32), hold = () => { ui.x0 = ui.f - headX() / ui.zoom; };
const fx2 = (f) => (f - ui.x0) * ui.zoom; // frame -> px in the lane
const layerKeys = (l) => [...new Set([...Object.values(l.pr), ...l.fx.flatMap((e) => Object.values(e.p)), ...l.masks.flatMap((m) => Object.values(m.p))].flatMap((p) => p.k.map((k) => k.t)))];
const NAMES = { anchor: 'Anchor Point', pos: 'Position', scale: 'Scale', rot: 'Rotation', op: 'Opacity', z: 'Z Position', rx: 'X Rotation', ry: 'Y Rotation', size: 'Font Size', track: 'Tracking', lead: 'Leading', sw: 'Stroke Width', reveal: 'Reveal', sw_: 'Stroke Width', w: 'Width', h: 'Height', round: 'Roundness', points: 'Points', trim0: 'Trim Start', trim1: 'Trim End', vol: 'Volume', zoom: 'Zoom', focus: 'Focus Distance', blur: 'Blur Level', ox: 'Orbit Up', oy: 'Orbit Around', num: 'Number', along: 'Path Offset', gang: 'Gradient Angle', rep: 'Copies', repx: 'Copy Offset', repr: 'Copy Rotation', reps: 'Copy Scale', path: 'Path', at: 'Map Centre', mz: 'Map Zoom', route: 'Route', grow: 'Build Up' };
/** The rows under an open layer: transform first, then anything animated. */
function subRows(l) {
  const base = l.type === 'audio' ? ['vol'] : ['pos', 'scale', 'rot', 'op'], rows = [];
  for (const k of [...base, ...Object.keys(l.pr).filter((q) => !base.includes(q) && l.pr[q].k.length)]) if (l.pr[k]) rows.push([Array.isArray(l.pr[k].v) && k !== 'path' ? k + '.0' : k, NAMES[k] || k, l.pr[k]]);
  for (const e of l.fx) for (const d of fxDefs(e.name)) if (e.p[d[0]].k.length) rows.push([`fx.${e.id}.${d[0]}`, `${e.name}: ${d[1]}`, e.p[d[0]]]);
  return rows;
}
const show = (v) => (Array.isArray(v) && (Array.isArray(v[0]) || !v.length) ? `${v.length} points` : Array.isArray(v) ? v.map((x) => fmt(Math.round(x))).join(', ') : typeof v === 'number' ? fmt(v) : v);
/** The property that the keyframe button in the timeline's corner works on: the one last touched, else Position. */
function keyAt() { const l = sel(); if (!l) return null; for (const p of [ui.focus, 'pos.0', 'vol']) { const q = p && propAt(p, l); if (q && q.p) return p; } return null; }
const keyBtn = () => { const p = keyAt(), q = propAt(p).p; return `<button class="kb${q.k.length ? ' has' : ''}${q.k.some((x) => x.t === ui.f) ? ' at' : ''}" data-a="key|${p}" data-k="${p}" aria-label="Add or remove a keyframe here"></button>`; };
function drawTimeline(host) {
  hold(); ui.drawn = ui.x0;
  const c = comp(), was = $('.tl-body', host)?.scrollTop || 0;
  const rows = c.layers.filter((l) => !(ui.shy && l.shy)).map((l) => {
    const on = l.id === ui.sel || !!ui.many?.has(l.id), a = l.asset && asset(l.asset), op = ui.open.has(l.id), x = fx2(l.in), w = Math.max(4, (l.out - l.in) * ui.zoom);
    const fill = a && a.kind !== 'audio' ? `<i style="background-image:url(${thumb(a)})"></i>` : a ? wave(beatPeaks) : '';
    const grips = on && !ui.many && !l.lock ? `<span class="hd l" style="left:${x - 0}px" data-g="in"></span><span class="hd r" style="left:${x + w - 22}px" data-g="out"></span>` : '';
    let s = `<div class="tr${on ? ' sel' : ''}${l.on ? '' : ' off'}" data-l="${l.id}"><div class="nm"><button class="tw${op ? ' op' : ''}" data-a="twirl|${l.id}" aria-label="Show properties of ${esc(l.name)}" aria-expanded="${op}">${ic('fwd')}</button><button class="nb" data-a="pick|${l.id}" style="color:${on ? 'var(--ink)' : ''}"><i style="color:color-mix(in srgb, ${l.color} 62%, white)">${ic(TYPES[l.type].icon)}</i><span>${esc(l.name)}</span></button><button class="eye" data-a="eye|${l.id}" aria-label="Show or hide ${esc(l.name)}" aria-pressed="${l.on}">${ic(l.lock ? 'lock' : l.on ? 'eye' : 'eyeoff')}</button></div><div class="trk" data-t="${l.id}"><div class="sl"><div class="bar" style="left:${x}px;width:${w}px;background:${l.color}">${fill}</div>${grips}${l.marks.map((m) => `<b class="lm" style="left:${fx2(l.in + m.t)}px"></b>`).join('')}${layerKeys(l).map((t) => `<b class="kd" style="left:${fx2(t)}px"></b>`).join('')}</div></div></div>`;
    if (op) s += subRows(l).map(([path, name, p]) => `<div class="tr sub${l.id === ui.sel && keyAt() === path ? ' fo' : ''}" data-l="${l.id}"><div class="nm"><button class="nb" data-a="focus|${l.id}|${path}"><span>${esc(name)}</span><output data-v="${l.id}|${path}">${show(val(p, ui.f))}</output></button></div><div class="trk" data-t="${l.id}" data-p="${path}"><div class="sl">${p.k.map((k) => `<b class="kf${k.e === 'hold' ? ' hold' : k.e.join() === EASE.linear.join() ? ' lin' : ''}${ui.keys.some((q) => q.l === l.id && q.p === path && q.t === k.t) ? ' on' : ''}" style="left:${fx2(k.t)}px"></b>`).join('')}</div></div></div>`).join('');
    return s;
  }).join('');
  host.innerHTML = `<div class="tl${ui.names ? '' : ' nn'}"><div class="tl-head"><div class="corner">${ib('names', 'names', 'Show or hide layer names', { on: ui.names })}${!ui.names ? '' : keyAt() ? ib('nk|-1', 'prevk', 'Previous keyframe') + keyBtn() + ib('nk|1', 'nextk', 'Next keyframe') : ib('zoom|0.7', 'minus', 'Zoom out in time') + ib('zoom|1.42', 'plus', 'Zoom in in time')}</div><div class="ruler" aria-label="Time ruler, drag to scrub"><canvas></canvas></div></div><div class="tl-body">${rows || '<p class="empty">This composition is empty. Tap Add to bring in a photo, video, text or shape.</p>'}</div><div class="lane"><div class="ph"></div></div></div>`;
  $('.tl-body', host).scrollTop = was;
  placeHead();
}
function hidpi(cv) { const d = Math.min(2, devicePixelRatio || 1), w = cv.clientWidth, h = cv.clientHeight; if (cv.width !== Math.round(w * d) || cv.height !== Math.round(h * d)) { cv.width = Math.round(w * d); cv.height = Math.round(h * d); } const x = cv.getContext('2d'); x.setTransform(d, 0, 0, d, 0, 0); x.clearRect(0, 0, w, h); return [x, w, h]; }
function drawRuler() {
  const cv = $('.ruler canvas', app); if (!cv) return;
  const [x, w, h] = hidpi(cv), c = comp(), z = ui.zoom, step = [1, 2, 5, 10, 15, 30, 60, 150, 300, 900, 1800].find((s) => s * z >= 9) || 3600, big = [5, 10, 15, 30, 60, 150, 300, 900, 1800, 9000].find((s) => s * z >= 62 && s % step === 0) || 9000;
  x.fillStyle = '#6db98a'; x.fillRect(fx2(0), h - 3, Math.max(0, Math.min(ui.cached ?? c.dur, c.dur) * z), 3);
  x.font = '500 12px "JetBrains Mono", monospace'; x.textBaseline = 'middle';
  for (let f = Math.max(0, Math.floor(ui.x0 / step) * step); fx2(f) < w && f <= c.dur; f += step) {
    const p = Math.round(fx2(f)) + 0.5, m = f % big === 0; x.strokeStyle = m ? '#85888c' : '#4a4d51'; x.beginPath(); x.moveTo(p, m ? 20 : 27); x.lineTo(p, h - 4); x.stroke();
    if (m) { x.fillStyle = '#b1b3b6'; const s = f / c.fps; x.fillText(big % c.fps ? `${Math.floor(s)}s ${f % c.fps}` : `${s}s`, p + 4, 12); }
  }
  for (const m of c.markers) { const p = fx2(m.t); x.fillStyle = '#d9c26a'; x.beginPath(); x.moveTo(p - 5, 20); x.lineTo(p + 5, 20); x.lineTo(p + 5, 27); x.lineTo(p, 32); x.lineTo(p - 5, 27); x.fill(); }
}
function placeHead() { const p = $('.ph', app); if (!p) return; hold(); p.style.transform = `translateX(${headX()}px)`; $('.tl-body', app).style.setProperty('--slide', `${(ui.drawn - ui.x0) * ui.zoom}px`); drawRuler(); }
const minZoom = () => (laneW() - headX() - 12) / comp().dur;
function fitTime() { ui.zoom = clamp(minZoom(), 0.05, 40); }

// ---- panels
function row(path, label, o = {}) {
  const q = propAt(path), many = o.pair;
  R[path] = { label, step: 1, ...o }; if (many) R[many] = { label, step: 1, ...o };
  const cell = (p) => `<button class="vb${ui.focus === p ? ' fo' : ''}" data-a="num|${p}" data-n="${p}" aria-label="${esc(label)} value">${fmt(getNum(p))}${o.unit ? `<small>${o.unit}</small>` : ''}</button>`;
  const k = q && q.p ? `<button class="kb${q.p.k.length ? ' has' : ''}${q.p.k.some((x) => x.t === ui.f) ? ' at' : ''}" data-a="key|${path}" data-k="${path}" aria-label="Keyframe ${esc(label)} here"></button>` : '<span class="kb" style="visibility:hidden"></span>';
  const more = q && q.p; return `<div class="pr">${k}${more ? `<button class="lb${q.p.expr || q.p.link ? ' ex' : ''}" data-a="prop|${path}" aria-label="${esc(label)}: loop, expression, link">${esc(label)}</button>` : `<span class="lb">${esc(label)}</span>`}${cell(path)}${many ? cell(many) : ''}</div>`;
}
const toggle = (a, label, on, hint = '') => `<button class="row-b" role="switch" aria-checked="${!!on}" data-a="${a}"><span>${label}${hint ? `<small>${hint}</small>` : ''}</span><span class="sw"></span></button>`;
const line = (a, icon, label, small = '', end = '') => `<button class="row-b" data-a="${esc(a)}">${icon ? ic(icon) : ''}<span>${esc(label)}${small ? `<small>${esc(small)}</small>` : ''}</span>${end}</button>`;
const swatch = (path, label, col) => `<div class="pr"><span class="kb" style="visibility:hidden"></span><span class="lb">${label}</span><button class="cs" style="background:${esc(col)}" data-a="color|${path}" aria-label="${label}"></button></div>`;
const BLENDS = 'Normal,Dissolve,Dancing Dissolve,Darken,Multiply,Color Burn,Classic Color Burn,Linear Burn,Darker Color,Add,Lighten,Screen,Color Dodge,Classic Color Dodge,Linear Dodge,Lighter Color,Overlay,Soft Light,Hard Light,Linear Light,Vivid Light,Pin Light,Hard Mix,Difference,Classic Difference,Exclusion,Subtract,Divide,Hue,Saturation,Color,Luminosity,Stencil Alpha,Stencil Luma,Silhouette Alpha,Silhouette Luma,Alpha Add,Luminescent Premul'.split(',');
const PANELS = {
  transform(l) {
    return { title: 'Transform', dial: 1, more: 'resetgroup|transform', body: row('pos.0', 'Position', { pair: 'pos.1', step: 1 }) + row('scale.0', 'Scale', { pair: 'scale.1', step: 0.5, unit: '%' }) + row('rot', 'Rotation', { step: 0.5, unit: '°' }) + row('op', 'Opacity', { step: 0.5, min: 0, max: 100, unit: '%' }) + row('anchor.0', 'Anchor point', { pair: 'anchor.1' }) + (l.d3 ? row('z', 'Z position', { step: 5 }) + row('rx', 'X rotation', { step: 0.5, unit: '°' }) + row('ry', 'Y rotation', { step: 0.5, unit: '°' }) : '') + toggle('link', 'Keep scale proportions', ui.linkScale !== false) + toggle('sw|d3', '3D layer', l.d3, 'Adds Z position and X / Y rotation') + `<div class="sec">Quick place</div><div class="chips">${chip('place|fit', 'Fit to comp')}${chip('place|centre', 'Centre')}${chip('place|fliph', 'Flip horizontal')}${chip('place|flipv', 'Flip vertical')}</div>` + pathTools(l) };
  },
  effects(l) {
    if (ui.sub === 'browse') return fxBrowser(l);
    const list = l.fx.map((e, i) => `<div class="fx-h">${ib(`fxopen|${e.id}`, e.open ? 'down' : 'fwd', 'Open or close')}<b>${esc(e.name)}</b>${ib(`fxup|${e.id}`, 'up', 'Move up', { off: !i })}${ib(`fxon|${e.id}`, e.on ? 'eye' : 'eyeoff', 'Turn on or off', { on: e.on })}${ib(`fxdel|${e.id}`, 'trash', 'Remove effect')}</div>${e.open ? fxDefs(e.name).map((d) => row(`fx.${e.id}.${d[0]}`, d[1], { min: d[3], max: d[4], unit: d[5] || '', step: d[4] <= 1 ? 1 : d[4] > 200 ? 1 : 0.5 })).join('') : ''}`).join('');
    return { title: 'Effects', dial: l.fx.length, tools: ib('fxbrowse', 'plus', 'Add effect'), body: (list || '<p class="empty">No effects on this layer yet.</p>') + `<div class="pad"><button class="btn" style="width:100%" data-a="fxbrowse">${ic('plus')}Add effect</button></div><div class="chips">${chip('copyfx', 'Copy effects', undefined, 'copy')}${chip('pastefx', 'Paste effects', undefined, 'paste')}</div>` };
  },
  graph(l) {
    const rows = [...Object.entries(l.pr).map(([k, p]) => [k, NAMES[k] || k, p]), ...l.fx.flatMap((e) => fxDefs(e.name).map((d) => [`fx.${e.id}.${d[0]}`, `${e.name}: ${d[1]}`, e.p[d[0]]]))].filter((r) => r[2].k.length > 1 && r[0] !== 'path');
    if (!rows.length) return { title: 'Graph', body: '<p class="empty">Nothing is animated yet. Set two keyframes on a property, then shape the motion between them here.</p>' };
    if (!rows.some((r) => r[0] === ui.gp)) ui.gp = rows[0][0];
    const cur = segEase(l), on = (e) => cur && JSON.stringify(cur.e) === JSON.stringify(EASE[e]);
    return { title: 'Graph', tools: `<button class="chip" style="margin:0 8px 0 4px" data-a="gmode" aria-label="Switch between value and speed graph">${ui.graph === 'value' ? 'Value' : 'Speed'}</button>`, top: `<div class="chips">${rows.map((r) => chip(`gp|${r[0]}`, r[1], ui.gp === r[0])).join('')}</div>`, body: '<div class="graph"><canvas></canvas></div>', noscroll: 1, foot: `<div class="chips">${[['easy', 'Easy ease'], ['linear', 'Linear'], ['in', 'Ease in'], ['out', 'Ease out'], ['soft', 'Soft land'], ['over', 'Overshoot'], ['back', 'Wind up'], ['hold', 'Hold']].map(([k, n]) => chip(`segease|${k}`, n, on(k))).join('')}</div>` };
  },
  text(l) {
    const F = ['Inter', 'Anton', 'Playfair Display', 'Permanent Marker', 'JetBrains Mono'], A = [['Typewriter', 'type'], ['Fade up', 'fade'], ['Pop in', 'pop'], ['Slide in', 'slide'], ['Tracking in', 'track']];
    return { title: 'Text', dial: 1, body: `<div class="pad"><textarea class="field" id="txt" rows="2" aria-label="Text">${esc(l.text)}</textarea></div><div class="chips">${F.map((f) => `<button class="chip" style="font-family:'${f}'" data-a="font|${f}" aria-pressed="${l.font === f}">${f}</button>`).join('')}${chip('importfont', 'Add font', undefined, 'plus')}</div><div class="chips">${['left', 'center', 'right'].map((a) => chip(`own|align|${a}`, a[0].toUpperCase() + a.slice(1), l.align === a)).join('')}${chip('bold', 'Bold', l.weight > 600)}</div>` + row('size', 'Font size', { min: 4, max: 1200 }) + row('track', 'Tracking', { step: 0.5 }) + row('lead', 'Leading', { step: 0.5, unit: '%' }) + swatch('own.fill', 'Fill colour', l.fill) + row('sw', 'Stroke width', { min: 0, max: 100, step: 0.5 }) + swatch('own.stroke', 'Stroke colour', l.stroke) + textMore(l) + row('reveal', 'Reveal', { min: 0, max: 100, step: 0.5, unit: '%' }) + `<div class="sec">Animate in from the playhead</div><div class="chips">${A.map(([n, k]) => chip(`anim|${k}`, n)).join('')}</div><div class="chips">${chip('presets|Text', 'More text presets', undefined, 'fxp')}</div>` };
  },
  shape(l) {
    return { title: 'Shape', dial: 1, body: `<div class="chips">${[['rect', 'Rectangle'], ['ellipse', 'Ellipse'], ['polygon', 'Polygon'], ['star', 'Star']].map(([k, n]) => chip(`own|shape|${k}`, n, l.shape === k)).join('')}${chip('penedit', 'Edit points', undefined, 'pen')}</div>` + (l.shape === 'path' ? '' : row('w', 'Size', { pair: 'h', min: 0, max: 8000 })) + (l.shape === 'rect' ? row('round', 'Roundness', { min: 0, max: 100, step: 0.5, unit: '%' }) : '') + (['star', 'polygon'].includes(l.shape) ? row('points', 'Points', { min: 3, max: 40, step: 0.1 }) : '') + toggle('sw|noFill', 'No fill', l.noFill) + shapeFill(l) + row('sw_', 'Stroke width', { min: 0, max: 400, step: 0.5 }) + swatch('own.stroke', 'Stroke colour', l.stroke) + row('trim0', 'Trim start', { min: 0, max: 100, step: 0.5, unit: '%' }) + row('trim1', 'Trim end', { min: 0, max: 100, step: 0.5, unit: '%' }) + shapeMore(l) };
  },
  audio(l) {
    return { title: 'Audio', dial: 1, body: row('vol', 'Volume', { min: -60, max: 12, step: 0.1, unit: 'dB' }) + (l.type === 'audio' ? row('own.fadeIn', 'Fade in', { min: 0, max: 300, unit: 'f' }) + row('own.fadeOut', 'Fade out', { min: 0, max: 300, unit: 'f' }) + `<div class="sec">Rhythm</div><div class="chips">${chip('beats', 'Mark the beats', undefined, 'marker')}</div><p class="note">Adds a marker on every beat, so layers and keyframes snap to the music.</p>` : '') };
  },
  speed(l) {
    return { title: 'Speed', dial: 1, body: row('own.speed', 'Speed', { min: 5, max: 1000, unit: '%' }) + `<div class="chips">${[25, 50, 100, 200, 400].map((n) => chip(`spd|${n}`, n + '%', l.speed === n)).join('')}</div>` + toggle('sw|reverse', 'Play in reverse', l.reverse) + `<div class="chips">${chip('freeze', 'Freeze frame here')}${chip('eng|layer.enableTimeRemap', 'Time remapping')}</div>` };
  },
  blend(l) {
    const c = comp(), i = c.layers.indexOf(l), oth = c.layers.filter((x) => x !== l && !['audio', 'null', 'camera', 'light'].includes(x.type));
    return { title: 'Blend and matte', body: `<div class="sec">Track matte</div><div class="chips">${chip('matte|0', 'None', !l.matte)}${oth.map((x) => chip(`matte|${x.id}`, x.name, l.matte?.id === x.id)).join('')}</div>${l.matte ? `<div class="chips">${chip('mattek|luma', l.matte.luma ? 'Luma' : 'Alpha', undefined, 'blend')}${chip('mattek|inv', 'Inverted', l.matte.inv)}</div>` : ''}<div class="sec">Blending mode</div><div class="grid2">${BLENDS.map((b) => `<button class="tile" data-a="blend|${b}" aria-pressed="${l.blend === b}"><span>${b}</span></button>`).join('')}</div>`, i };
  },
  mask(l) {
    return { title: 'Masks', dial: l.masks.length, tools: ib('maskadd|ellipse', 'plus', 'Add mask'), body: `<div class="chips">${chip('maskadd|rect', 'Rectangle mask', undefined, 'plus')}${chip('maskadd|ellipse', 'Ellipse mask', undefined, 'plus')}${chip('penmask', 'Draw with pen', undefined, 'pen')}</div>` + l.masks.map((m, n) => `<div class="fx-h"><span style="width:12px"></span><b>Mask ${n + 1}</b>${ib(`maskon|${m.id}`, m.on ? 'eye' : 'eyeoff', 'Turn on or off', { on: m.on })}${ib(`maskdel|${m.id}`, 'trash', 'Remove mask')}</div><div class="chips">${['Add', 'Subtract', 'Intersect'].map((k) => chip(`maskmode|${m.id}|${k}`, k, m.mode === k)).join('')}${chip(`maskinv|${m.id}`, 'Inverted', m.inv)}</div>` + row(`mask.${m.id}.x`, 'Position', { pair: `mask.${m.id}.y` }) + (m.shape === 'path' ? `<div class="chips">${chip(`penedit|${m.id}`, 'Edit points', undefined, 'pen')}${chip(`pathkey|mask.${m.id}.path`, 'Keyframe the path', undefined, 'path')}</div>` : row(`mask.${m.id}.w`, 'Size', { pair: `mask.${m.id}.h`, min: 0 })) + row(`mask.${m.id}.feather`, 'Feather', { min: 0, max: 800 }) + row(`mask.${m.id}.exp`, 'Expansion', { min: -2000, max: 2000 }) + row(`mask.${m.id}.op`, 'Opacity', { min: 0, max: 100, unit: '%', step: 0.5 })).join('') };
  },
  parent(l) {
    const c = comp(), kids = (id, d = 0) => (d > 16 ? [] : c.layers.filter((x) => x.parent === id).flatMap((x) => [x.id, ...kids(x.id, d + 1)])), bad = new Set([l.id, ...kids(l.id)]);
    return { title: 'Parent and link', body: line('parent|0', 'close', 'No parent', '', l.parent ? '' : ic('check')) + c.layers.filter((x) => !bad.has(x.id) && x.type !== 'audio').map((x) => line(`parent|${x.id}`, TYPES[x.type].icon, x.name, TYPES[x.type].label, l.parent === x.id ? ic('check') : '')).join('') + `<div class="pad"><button class="btn" style="width:100%" data-a="nullparent">${ic('nul')}Add a parent null</button></div>` };
  },
  layer(l) {
    const cols = ['#b8493a', '#c58a3d', '#a08a3c', '#5b8f56', '#3f8f8a', '#4d7ea8', '#7d6bb3', '#b0607a', '#6f7480'];
    return { title: 'Layer', body: `<div class="pad"><input class="field" id="lname" value="${esc(l.name)}" aria-label="Layer name"></div><div class="chips">${chip('order|-1', 'Move up', undefined, 'up')}${chip('order|1', 'Move down', undefined, 'down')}${chip('order|-99', 'To front')}${chip('order|99', 'To back')}</div>` + toggle('sw|solo', 'Solo', l.solo) + toggle('sw|lock', 'Lock', l.lock) + toggle('sw|mb', 'Motion blur', l.mb) + toggle('sw|d3', '3D layer', l.d3) + toggle('sw|shy', 'Shy', l.shy, 'Hidden from the timeline when shy layers are hidden') + `<div class="sec">Label colour</div><div class="chips wrap">${cols.map((k) => `<button class="cs" style="background:${k}${l.color === k ? ';border-color:#fff' : ''}" data-a="own|color|${k}" aria-label="Label ${k}"></button>`).join('')}</div><div class="chips">${chip('copystyle', 'Copy style', undefined, 'copy')}${chip('pastestyle', 'Paste style', undefined, 'paste')}${chip('precomp', 'Pre-compose', undefined, 'comp')}</div><div class="chips">${chip('manyon', 'Select more layers', undefined, 'group')}${chip('copylayer', 'Copy layer', undefined, 'copy')}${chip('pastelayer', 'Paste layer', undefined, 'paste')}${chip('layermark', 'Marker on this layer', undefined, 'marker')}</div>` };
  },
  project() { return { title: 'Project', tools: ib('sheet|missing', 'link', 'Find missing files') + ib('page|media', 'plus', 'Import'), body: P.comps.map((c) => line(`opencomp|${c.id}`, 'comp', c.name, `${c.w} × ${c.h}, ${c.fps} fps, ${tc(c.dur, c)}`, c.id === P.active ? ic('check') : '')).join('') + ASSETS.map((a) => line(`use|${a.id}`, a.kind, a.name, a.w ? `${a.w} × ${a.h}` : `${Math.round(a.dur)} s`, ic('plus'))).join('') }; },
  markers() { const c = comp(); return { title: 'Markers', tools: ib('markadd', 'plus', 'Add marker at playhead'), body: c.markers.map((m, i) => `<div class="fx-h"><button class="row-b" style="border:0;flex:1" data-a="goto|${m.t}">${ic('marker')}<span>${esc(m.name)}<small>${tc(m.t)}</small></span></button>${ib(`markdel|${i}`, 'trash', 'Delete marker')}</div>`).join('') + layerMarks() || '<p class="empty">No markers. Tap + to mark this moment.</p>' }; },
  history() { return { title: 'History', body: H.redo.map((h, i) => `<div style="opacity:.55">${line(`jump|${-(H.redo.length ? i + 1 : 0)}`, 'redo', H.redo[i].label)}</div>`).join('') + `<div class="row-b">${ic('check')}<span>Now</span></div>` + [...H.undo].reverse().map((h, i) => line(`jump|${i + 1}`, 'undo', h.label)).join('') || '' }; },
};
function fxBrowser() {
  const all = SURFACE.effects, cats = ['Favourites', 'Animation presets', 'New from PC', ...new Set(all.map((e) => e[1]))], q = ui.query.toLowerCase();
  const list = q ? all.filter((e) => (e[0] + e[1]).toLowerCase().includes(q)) : ui.cat === 'Favourites' ? [...ui.fav].map((n) => all.find((e) => e[0] === n) || [n, 'Preset']) : ui.cat === 'Animation presets' ? SURFACE.presets.map((p) => [p[0], p[1], 0]) : ui.cat === 'New from PC' ? all.filter((e) => e[3]) : all.filter((e) => e[1] === ui.cat);
  return { title: 'Add effect', back: 'fxback', top: `<div class="pad"><input class="field" id="fxq" type="search" placeholder="Search ${all.length} effects" value="${esc(ui.query)}" aria-label="Search effects"></div>${q ? '' : `<div class="chips">${cats.map((k) => chip(`cat|${k}`, k, ui.cat === k)).join('')}</div>`}`, body: `<div class="grid2" id="fxl">${list.map((e) => `<div style="display:flex"><button class="tile" style="flex:1;border-radius:10px 0 0 10px" data-a="fxadd|${esc(e[0])}"><span>${esc(e[0])}</span>${e[3] ? '<b class="new">New</b>' : ''}</button><button class="ib" style="height:auto;border-radius:0 10px 10px 0;background:var(--pane2)" data-a="fav|${esc(e[0])}" aria-pressed="${ui.fav.has(e[0])}" aria-label="Favourite ${esc(e[0])}">${ic('star')}</button></div>`).join('') || '<p class="empty">No effect has that name.</p>'}</div>` };
}
function drawPanel(host, name) {
  const l = sel(), need = !['project', 'markers', 'history'].includes(name);
  for (const k in R) delete R[k];
  if (need && !l) { ui.panel = null; return drawTimeline(host); }
  const d = PANELS[name](l), was = host.dataset.n === name + ui.sub + ui.sel ? $('.scr', host)?.scrollTop || 0 : 0, chipsWas = [...host.querySelectorAll('.chips')].map((x) => x.scrollLeft), same = host.dataset.n === name + ui.sub + ui.sel;
  d.dial = d.dial && Object.keys(R).length;
  if (d.dial && !R[ui.focus]) ui.focus = Object.keys(R)[0];
  if (d.dial && !same) return void ((host.dataset.n = name + ui.sub + ui.sel), drawPanel(host, name));
  const keyed = (d.dial || name === 'graph') && !(ui.sub === 'browse');
  const back = ui.panel ? ib(d.back || 'panel|', 'back', 'Back') : '<span style="width:14px"></span>';
  host.innerHTML = `<div class="pn"><div class="pn-h">${back}<h2>${d.title}</h2>${keyed ? ib('nk|-1', 'prevk', 'Previous keyframe') + ib('nk|1', 'nextk', 'Next keyframe') : ''}${d.tools || ''}${d.more ? ib(d.more, 'reset', 'Reset') : ''}</div><div>${need && ui.mode !== 'tab' && name !== 'graph' ? '<div class="scrub" aria-label="Scrub time"><canvas></canvas></div>' : ''}${d.top || ''}</div><div class="${d.noscroll ? '' : 'scr'}">${d.body}</div><div>${d.foot || ''}${d.dial ? `<div class="dial">${ib('nudge|-1', 'minus', 'One step less')}<div class="face" role="slider" aria-label="Dial" aria-valuenow="${getNum(ui.focus)}" tabindex="0"><canvas></canvas></div>${ib('nudge|1', 'plus', 'One step more')}<button class="ib mul" data-a="mul" aria-label="Dial speed">×${ui.mul}</button></div>` : ''}</div></div>`;
  host.dataset.n = name + ui.sub + ui.sel;
  const s = $('.scr', host); if (s) s.scrollTop = was;
  if (same) host.querySelectorAll('.chips').forEach((x, i) => (x.scrollLeft = chipsWas[i] || 0));
  drawScrub(); drawDial(); drawGraph();
}
function drawScrub() {
  const cv = $('.scrub canvas', app); if (!cv) return; const [x, w] = hidpi(cv), c = comp(), l = sel(), X = (f) => 14 + (f / Math.max(1, c.dur - 1)) * (w - 28);
  x.fillStyle = '#33363a'; x.fillRect(14, 13, w - 28, 2); if (l) { x.fillStyle = l.color; x.fillRect(X(l.in), 11, X(l.out - 1) - X(l.in), 6); }
  const q = ui.panel === 'graph' ? propAt(ui.gp || '') : propAt(ui.focus), ks = q && q.p ? q.p.k.map((k) => k.t) : [];
  for (const t of l ? layerKeys(l) : []) { x.save(); x.translate(X(t), 14); x.rotate(Math.PI / 4); x.fillStyle = ks.includes(t) ? '#f2f0ec' : '#85888c'; const r = ks.includes(t) ? 4 : 2.5; x.fillRect(-r, -r, r * 2, r * 2); x.restore(); }
  x.fillStyle = '#ff8d63'; x.fillRect(X(ui.f) - 1, 0, 2, 28);
}
function drawDial() {
  const cv = $('.face canvas', app); if (!cv) return; const [x, w, h] = hidpi(cv), d = R[ui.focus] || { step: 1 }, n = getNum(ui.focus) / (d.step * ui.mul), gap = 9, mid = w / 2;
  for (let i = Math.ceil(n - mid / gap); i <= n + mid / gap; i++) { const p = mid + (i - n) * gap, a = 1 - Math.abs(p - mid) / mid; x.fillStyle = `rgba(242,240,236,${0.12 + a * 0.6})`; const t = i % 10 === 0 ? 22 : i % 5 === 0 ? 15 : 9; x.fillRect(p - 0.75, h - t - 6, 1.5, t); }
  x.fillStyle = '#ff8d63'; x.fillRect(mid - 1.5, h - 34, 3, 30);
  x.fillStyle = '#f2f0ec'; x.font = '600 12px Inter, sans-serif'; x.textAlign = 'center'; x.fillText(d.label || '', mid, 14);
}

// ---- graph editor
let G = null;
function segEase(l) { const q = l && propAt((ui.gp || '').includes('.') ? ui.gp : ui.gp || 'pos'); if (!q || !q.p || q.p.k.length < 2) return null; const k = q.p.k; let i = k.findIndex((a, n) => n < k.length - 1 && ui.f >= a.t && ui.f < k[n + 1].t); if (i < 0) i = ui.f < k[0].t ? 0 : k.length - 2; return k[i]; }
function drawGraph() {
  G = null; const cv = $('.graph canvas', app), l = sel(); if (!cv || !l) return; const q = propAt(ui.gp); if (!q) return;
  const [x, w, h] = hidpi(cv), p = q.p, k = p.k, seg = segEase(l), si = k.indexOf(seg), sb = k[si + 1], arr = Array.isArray(k[0].v), dim = arr ? k[0].v.length : 1, at = (f, j) => { const v = val(p, f); return arr ? v[j] : v; };
  const f0 = k[0].t, f1 = k[k.length - 1].t, pad = 58, X = (f) => pad + ((f - f0) / Math.max(1, f1 - f0)) * (w - pad - 20), speed = ui.graph === 'speed', N = Math.max(40, Math.round(w / 3)), cur = [];
  for (let j = 0; j < dim; j++) { const pts = []; for (let i = 0; i <= N; i++) { const f = f0 + ((f1 - f0) * i) / N; pts.push([f, speed ? ((at(f + 0.25, j) - at(f - 0.25, j)) / 0.5) * comp().fps : at(f, j)]); } cur.push(pts); }
  let lo = Math.min(...cur.flat().map((a) => a[1])), hi = Math.max(...cur.flat().map((a) => a[1])); if (hi - lo < 1e-6) { hi += 1; lo -= 1; } const m = (hi - lo) * 0.12; lo -= m; hi += m;
  const Y = (v) => h - 16 - ((v - lo) / (hi - lo)) * (h - 32);
  x.font = '500 12px "JetBrains Mono", monospace'; x.textBaseline = 'middle';
  const nl = h > 170 ? 4 : 2; for (let i = 0; i < nl; i++) { const v = lo + ((hi - lo) * (i + 0.5)) / nl; x.strokeStyle = '#2c2f32'; x.beginPath(); x.moveTo(0, Y(v)); x.lineTo(w, Y(v)); x.stroke(); x.fillStyle = '#8b8e92'; x.textAlign = 'right'; x.fillText(Math.abs(v) >= 1000 ? Math.round(v / 100) / 10 + 'k' : Math.round(v * 10) / 10, 44, Y(v) - 8); x.textAlign = 'left'; }
  if (sb) { x.fillStyle = 'rgba(255,141,99,.09)'; x.fillRect(X(seg.t), 0, X(sb.t) - X(seg.t), h); }
  const cols = ['#e98a86', '#8fc49a', '#8db4e0'];
  cur.forEach((pts, j) => { x.strokeStyle = dim > 1 ? cols[j] : '#f2f0ec'; x.lineWidth = 2; x.beginPath(); pts.forEach((a, i) => x[i ? 'lineTo' : 'moveTo'](X(a[0]), Y(a[1]))); x.stroke(); });
  if (!speed) for (const a of k) for (let j = 0; j < dim; j++) { x.save(); x.translate(X(a.t), Y(arr ? a.v[j] : a.v)); x.rotate(Math.PI / 4); x.fillStyle = a === seg || a === sb ? '#ff8d63' : '#d5d3cf'; x.fillRect(-5, -5, 10, 10); x.restore(); }
  x.fillStyle = '#ff8d63'; x.fillRect(X(clamp(ui.f, f0, f1)) - 1, 0, 2, h);
  if (sb && seg.e !== 'hold') {
    let j = 0; if (arr) k[0].v.forEach((_, n) => { if (Math.abs(sb.v[n] - seg.v[n]) > Math.abs(sb.v[j] - seg.v[j])) j = n; });
    const a = arr ? seg.v[j] : seg.v, b = arr ? sb.v[j] : sb.v, flat = Math.abs(b - a) < 1e-6 || speed, e = seg.e;
    const HX = (u) => X(seg.t + (sb.t - seg.t) * u), HY = (u) => (flat ? h / 2 : Y(a + (b - a) * u));
    const hs = [[HX(e[0]), HY(e[1])], [HX(e[2]), HY(e[3])]].map(([px, py]) => [clamp(px, 14, w - 14), clamp(py, 14, h - 14)]), ends = [[X(seg.t), HY(0)], [X(sb.t), HY(1)]];
    hs.forEach((pt, i) => { x.strokeStyle = '#ff8d63'; x.lineWidth = 1.5; x.beginPath(); x.moveTo(...ends[i]); x.lineTo(...pt); x.stroke(); x.fillStyle = '#1e2022'; x.beginPath(); x.arc(...pt, 10, 0, 7); x.fill(); x.lineWidth = 3; x.stroke(); });
    G = { hs, seg, sb, x0: X(seg.t), x1: X(sb.t), y: (py) => (flat ? null : (hi - ((py - 16) / (h - 32)) * (hi - lo) - a) / (b - a)) };
  }
  G = G || {}; G.k = k; G.X = X;
}

function drawWork() {
  const n = showsPanel(), w = $('.work', app), s = $('.side', app);
  if (ui.mode === 'tab') { drawTimeline(w); drawPanel(s, n); } else { s.innerHTML = ''; s.dataset.n = ''; if (n) drawPanel(w, n); else { w.dataset.n = ''; drawTimeline(w); } }
}

// ------------------------------------------------------------------ sheets
const SHEETS = {
  add: () => ['Add', `<div class="adds">${[['page|media', 'image', 'Media'], ['media|audio', 'audio', 'Audio'], ['add|text', 'text', 'Text'], ['sheet|shapes', 'shape', 'Shape'], ['add|solid', 'solid', 'Solid'], ['add|adjust', 'adjust', 'Adjustment'], ['add|null', 'nul', 'Null'], ['add|camera', 'camera', 'Camera'], ['add|light', 'light', 'Light'], ['sheet|precomps', 'comp', 'Pre-comp'], ['page|templates', 'chart', 'Maps and charts'], ['page|newcomp', 'plus', 'New comp'], ['device', 'folder', 'From phone']].map(([a, i, n]) => `<button data-a="${a}">${ic(i)}${n}</button>`).join('')}</div><p class="note">New layers land above the selected layer, starting at the playhead.</p>`],
  shapes: () => ['Add a shape', `<div class="adds">${[['rect', 'Rectangle', 'solid'], ['ellipse', 'Ellipse', 'blend'], ['polygon', 'Polygon', 'shape'], ['star', 'Star', 'star']].map(([k, n, i]) => `<button data-a="add|shape|${k}">${ic(i)}${n}</button>`).join('')}<button data-a="pennew">${ic('pen')}Pen path</button></div>`],
  precomps: () => ['Add a composition', P.comps.filter((c) => c.id !== P.active).map((c) => line(`add|comp|${c.id}`, 'comp', c.name, `${c.w} × ${c.h}`)).join('') || '<p class="empty">There is no other composition yet.</p>'],
  comps: () => ['Compositions', P.comps.map((c) => line(`opencomp|${c.id}`, 'comp', c.name, `${c.w} × ${c.h}, ${c.fps} fps, ${tc(c.dur, c)}`, c.id === P.active ? ic('check') : '')).join('') + line('page|newcomp', 'plus', 'New composition') + line('sheet|compset', 'gear', 'Composition settings')],
  menu: () => ['More', line('page|tools', 'search', 'All tools', `Search ${SURFACE.commands.length} commands from EffectCraft`) + line('panel|project', 'folder', 'Project files') + line('panel|markers', 'marker', 'Markers') + line('panel|history', 'history', 'History') + line('sheet|compset', 'comp', 'Composition settings') + line('page|backups', 'safe', 'Older versions', 'Autosaves and recovery') + line('sheet|missing', 'link', 'Missing files') + line('snapshot', 'image', 'Save this frame as an image') + line('page|update', 'update', 'Update Mobicraft', `EffectCraft ${SURFACE.version} is available`, '<i class="badge"></i>') + line('page|settings', 'gear', 'Settings')],
  view: () => ['Preview', `<div class="sec">Zoom</div><div class="chips">${[['Fit', 1], ['150%', 1.5], ['200%', 2], ['400%', 4]].map(([n, z]) => chip(`vz|${z}`, n, ui.view.z === z)).join('')}</div><div class="sec">Preview quality</div><div class="chips">${[['Full', 1], ['Half', 0.5], ['Third', 0.34], ['Quarter', 0.25]].map(([n, z]) => chip(`vq|${z}`, n, ui.q === z)).join('')}</div>` + toggle('t|safe', 'Reels, Shorts and TikTok safe area', ui.safe, 'Keeps text clear of buttons and captions (approximate)') + toggle('t|grid', 'Grid', ui.grid) + toggle('t|mpath', 'Motion path', ui.mpath, 'Drag its points, or the dot between them to curve it') + toggle('t|snap', 'Snap layers and keyframes', ui.snap) + toggle('t|loop', 'Loop playback', ui.loop) + toggle('t|shy', 'Hide shy layers', ui.shy) + toggle('compmb', 'Motion blur in preview', comp().mb)],
  compset: () => { const c = comp(); return ['Composition settings', `<div class="pad"><input class="field" id="cname" value="${esc(c.name)}" aria-label="Composition name"></div><div class="sec">Shape</div>${aspects(c.w, c.h, 'casp')}<div class="sec">Frame rate</div><div class="chips">${[24, 25, 30, 60].map((n) => chip(`cfps|${n}`, n + ' fps', c.fps === n)).join('')}</div><div class="sec">Length</div><div class="chips">${[6, 10, 15, 30, 60].map((n) => chip(`cdur|${n}`, n + ' s', c.dur === n * c.fps)).join('')}</div>${swatch('comp.bg', 'Background', c.bg)}`]; },
  num: () => { const d = R[ui.focus] || ui.numDef || { label: 'Value' }; return [d.label, `<div class="show" id="num">${esc(ui.typed || fmt(getNum(ui.focus)))}</div><div class="keys">${['7', '8', '9', '⌫', '4', '5', '6', '±', '1', '2', '3', 'C', '0', '.'].map((k) => `<button data-a="nk2|${k}">${k}</button>`).join('')}<button class="pri" style="grid-column:span 2" data-a="numok">Set</button></div>`]; },
  goto: () => ['Go to time', `<div class="show" id="num">${esc(ui.typed ? ui.typed.padStart(6, '0').replace(/(..)(..)(..)/, '$1:$2:$3') : tc(ui.f))}</div><div class="keys">${['7', '8', '9', '⌫', '4', '5', '6', 'Start', '1', '2', '3', 'End', '0', '00'].map((k) => `<button data-a="gt|${k}"${k.length > 2 ? ' style="font-size:15px"' : ''}>${k}</button>`).join('')}<button class="pri" style="grid-column:span 2" data-a="gtok">Go</button></div>`],
  color: () => { const [h, s, v] = ui.hsv, hex = hsvHex(ui.hsv); return ['Colour', `<div class="sv" style="background:linear-gradient(transparent,#000),linear-gradient(90deg,#fff,hsl(${h} 100% 50%))"><i class="knob" style="left:${s * 100}%;top:${(1 - v) * 100}%;background:${hex}"></i></div><div class="hue"><i class="knob" style="left:${h / 3.6}%;background:hsl(${h} 100% 50%)"></i></div><div class="pad" style="display:flex;gap:8px"><input class="field" id="hex" value="${hex}" maxlength="7" aria-label="Hex colour" style="font-family:var(--mono)"><button class="btn" data-a="eyedrop">${ic('drop')}Pick</button><button class="btn pri" data-a="closesheet">Done</button></div><div class="chips">${ui.recent.map((k) => `<button class="cs" style="background:${k}" data-a="setcol|${k}" aria-label="${k}"></button>`).join('')}</div>`]; },
  proj: () => ['Night Ride', line('editor', 'pen', 'Open') + line('duproj', 'copy', 'Duplicate project') + line('page|backups', 'safe', 'Older versions', 'Autosaves and recovery') + line('eng|file.collectFiles', 'share', 'Send to a computer', 'The project and its media in one file, for EffectCraft on PC') + line('eng|file.saveAs', 'text', 'Rename')],
};
const ASPECTS = [['9:16', 1080, 1920], ['1:1', 1080, 1080], ['4:5', 1080, 1350], ['16:9', 1920, 1080], ['21:9', 2560, 1080]];
const aspects = (w, h, a) => `<div class="asp">${ASPECTS.map(([n, W, Hh]) => { const k = 42 / Math.max(W, Hh); return `<button data-a="${a}|${W}|${Hh}" aria-pressed="${w === W && h === Hh}"><i style="width:${W * k}px;height:${Hh * k}px"></i>${n}</button>`; }).join('')}</div>`;

// ------------------------------------------------------------------ pages
const pageHead = (title, back = 'editor', end = '') => `<div class="pg-h">${ib(back, 'back', 'Back')}<h2>${title}</h2>${end}</div>`;
const PAGES = {
  home: () => `<div class="pg-b"><div class="wide"><div class="hero"><h1>Mobicraft</h1><div class="acts"><button class="btn pri" data-a="page|newcomp">${ic('plus')}New project</button><button class="btn" data-a="device">${ic('folder')}Open file</button></div></div>${line('page|update', 'update', 'Update ready', `Brings EffectCraft ${SURFACE.version} to your phone`, '<i class="badge"></i>')}<div class="sec" style="padding-left:16px">Recent projects</div><div class="projs">${P.comps.map((c) => `<div class="pj"><button data-a="opencomp|${c.id}"><canvas data-c="${c.id}"></canvas><b>${esc(c.name)}</b><small>${tc(c.dur, c).slice(0, 5)}, ${c.w} × ${c.h}</small></button>${ib('sheet|proj', 'more', 'Project options')}</div>`).join('')}</div></div></div><div class="pg-f"><button class="btn" data-a="page|tools">${ic('search')}All tools</button><button class="btn" data-a="page|settings">${ic('gear')}Settings</button></div>`,
  newcomp: () => { const n = ui.nc; return `${pageHead('New composition', ui.from === 'home' ? 'home' : 'editor')}<div class="pg-b"><div class="wide"><div class="pad" style="padding-top:16px"><input class="field" id="ncname" value="${esc(n.name)}" aria-label="Name"></div><div class="sec">Shape</div>${aspects(n.w, n.h, 'ncasp')}<div class="sec">Resolution</div><div class="chips">${[720, 1080, 1440, 2160].map((s) => chip(`ncres|${s}`, s === 2160 ? '4K' : s + 'p', Math.min(n.w, n.h) === s)).join('')}</div><div class="sec">Frame rate</div><div class="chips">${[24, 25, 30, 60].map((s) => chip(`nc|fps|${s}`, s + ' fps', n.fps === s)).join('')}</div><div class="sec">Length</div><div class="chips">${[6, 10, 15, 30, 60].map((s) => chip(`nc|sec|${s}`, s + ' s', n.sec === s)).join('')}</div>${custom('nc', n)}${swatch('nc.bg', 'Background', n.bg)}<p class="note">${n.w} × ${n.h} pixels. You can change all of this later.</p></div></div><div class="pg-f"><button class="btn pri" data-a="create">Create</button></div>`; },
  media: () => { const list = ASSETS.filter((a) => ui.mediaTab === 'all' || a.kind === ui.mediaTab); return `${pageHead('Add media', 'editor', ib('device', 'folder', 'Browse phone files'))}<div class="chips" style="background:var(--pane)">${[['all', 'All'], ['video', 'Videos'], ['image', 'Photos'], ['audio', 'Audio']].map(([k, n]) => chip(`mtab|${k}`, n, ui.mediaTab === k)).join('')}</div><div class="pg-b"><div class="med">${list.map((a) => `<button data-a="mpick|${a.id}" aria-pressed="${ui.pickMedia.has(a.id)}">${a.kind === 'audio' ? `<i class="au">${ic('audio')}</i>` : `<img alt="" src="${thumb(a)}">`}<span>${esc(a.name)}</span></button>`).join('')}</div><p class="note">Tap the folder to add your own photos, videos and audio.</p></div><div class="pg-f"><button class="btn" data-a="madd|project"${ui.pickMedia.size ? '' : ' disabled'}>Import only</button><button class="btn pri" data-a="madd|comp"${ui.pickMedia.size ? '' : ' disabled'}>Add ${ui.pickMedia.size || ''} to comp</button></div>`; },
  export: () => {
    const e = ui.ex, c = comp();
    if (ui.prog > 0 && ui.prog < 1) return `${pageHead('Exporting', 'excancel')}<div class="pg-b"><div class="wide"><canvas class="big" id="exc"></canvas><div class="pad"><div class="meter"><i id="exm" style="width:${ui.prog * 100}%"></i></div><p class="note" id="ext" style="text-align:center">Frame 0 of ${c.dur}</p></div></div></div><div class="pg-f"><button class="btn" data-a="excancel">Stop</button></div>`;
    if (ui.prog >= 1) return `${pageHead('Export finished')}<div class="pg-b"><div class="wide"><canvas class="big" id="exc"></canvas><p class="note" style="text-align:center">Every frame of ${esc(c.name)} rendered. This is a design prototype, so no video file was written. The app saves it to Movies / Mobicraft.</p></div></div><div class="pg-f"><button class="btn" data-a="exagain">Export again</button><button class="btn pri" data-a="editor">Back to editing</button></div>`;
    return exportPage(e, c);
  },
  update: () => {
    const S = ['Download the new version', 'Check that the file is genuine', 'Install, keeping your projects', 'Reopen where you left off'], n = SURFACE.commands.filter((c) => c[3]).length + SURFACE.effects.filter((c) => c[3]).length, st = ui.up;
    const news = [...SURFACE.effects.filter((c) => c[3]).map((c) => [c[0], 'Effect']), ...SURFACE.commands.filter((c) => c[3]).map((c) => [c[0], c[1]])];
    return `${pageHead('Update', ui.from === 'home' ? 'home' : 'editor')}<div class="pg-b"><div class="wide"><div class="hero"><h1>${st === 'done' ? 'You are up to date' : `EffectCraft ${SURFACE.version} is ready`}</h1><p class="note" style="padding:0">${st === 'done' ? `This phone now runs EffectCraft ${SURFACE.version}.` : 'This phone runs EffectCraft 0.14.0.'} Prototype screen: nothing is downloaded.</p></div>${st === 'found' || st === 'done' ? `<div class="sec" style="padding-left:16px">${n} new things from the PC version</div>${news.slice(0, 40).map(([a, b]) => `<div class="row-b"><span>${esc(a)}<small>${esc(b)}</small></span><b class="new">New</b></div>`).join('')}` : `<ol class="steps">${S.map((s, i) => `<li class="${i < st ? 'd' : i === st ? 'n' : ''}">${ic(i < st ? 'check' : 'update')}${s}</li>`).join('')}</ol><div class="pad"><div class="meter"><i style="width:${(st / 4) * 100}%"></i></div></div>`}</div></div><div class="pg-f">${st === 'done' ? `<button class="btn" data-a="upreset">Show again</button><button class="btn pri" data-a="page|tools">See new tools</button>` : st === 'found' ? '<button class="btn pri" data-a="upgo">Update now</button>' : '<button class="btn" data-a="upreset">Cancel</button>'}</div>`;
  },
  tools: () => {
    const q = (ui.tq || '').toLowerCase(), all = [...SURFACE.commands.map((c) => ({ n: c[0], m: c[1], a: `eng|${c[2]}`, w: c[3] })), ...SURFACE.effects.map((e) => ({ n: e[0], m: `Effect > ${e[1]}`, a: `fxadd|${e[0]}`, w: e[3] }))], list = q ? all.filter((c) => (c.n + ' ' + c.m).toLowerCase().includes(q)) : all.filter((c) => c.w);
    return `${pageHead('All tools', ui.from === 'home' ? 'home' : 'editor')}<div class="pad"><div class="wide"><input class="field" id="tq" type="search" placeholder="Search ${all.length} tools and effects" value="${esc(ui.tq || '')}" aria-label="Search all tools"></div></div><div class="pg-b"><div class="wide" id="tl">${q ? '' : '<div class="sec">New from PC</div>'}${list.slice(0, 80).map((c) => line(c.a, '', c.n, c.m, c.w ? '<b class="new">New</b>' : '')).join('') || '<p class="empty">Nothing has that name.</p>'}${list.length > 80 ? `<p class="note">${list.length - 80} more. Type a little more to narrow it down.</p>` : ''}</div></div>`;
  },
  settings: () => `${pageHead('Settings', ui.from === 'home' ? 'home' : 'editor')}<div class="pg-b"><div class="wide">${toggle('t|auto', 'Check for updates by itself', ui.auto, 'Asks before it downloads')}${toggle('eng|preferences.autoSave', 'Autosave every minute', true, 'Your project comes back after a crash or a low battery')}${toggle('eng|playback.cacheWhenIdle', 'Build previews while idle', true)}${toggle('eng|file.useProxy', 'Use small proxies for 4K video', true)}${toggle('t|light', 'Lighter preview on slow phones', ui.light, 'Lowers preview quality while playing, never the export')}${line('page|backups', 'safe', 'Older versions', 'Autosaves and recovery')}<div class="sec">Navigation bar on this phone</div><div class="chips">${chip('nav|gesture', 'Gesture line', ui.nav === 'gesture')}${chip('nav|buttons', 'Three buttons', ui.nav === 'buttons')}</div><p class="note">The black strips stay clear of the status bar and navigation bar. The app reads their real height from the phone.</p>${line('page|update', 'update', 'Update Mobicraft', `EffectCraft 0.14.0 now, ${SURFACE.version} available`)}<div class="sec">Open source</div><p class="note">Based on EffectCraft by the ArtCraft Team and the EffectCraft contributors, MIT or Apache-2.0. Mobicraft is a separate app and is not made or endorsed by them.</p></div></div>`,
};
function drawOver() {
  const o = $('#over', app), was = o.dataset.n === (ui.sheet || ui.page) ? $('.pg-b, .sh-b', o)?.scrollTop || 0 : 0; let h = '';
  if (ui.page) h += `<div class="over page">${PAGES[ui.page]()}</div>`;
  if (ui.sheet) { const [t, b] = SHEETS[ui.sheet](); h += `<div class="over sheet" data-a="closesheet"><div class="sh" data-a="" role="dialog" aria-label="${esc(t)}"><div class="sh-h"><h2>${esc(t)}</h2>${ib('closesheet', 'close', 'Close')}</div><div class="scr sh-b">${b}</div></div></div>`; }
  o.innerHTML = h; o.dataset.n = ui.sheet || ui.page || ''; const b = $('.pg-b, .sh-b', o); if (b) b.scrollTop = was;
  o.querySelectorAll('canvas[data-c]').forEach((cv) => { const c = P.comps.find((q) => q.id === +cv.dataset.c), s = 0.3; const t = off(Math.round(c.w * s), Math.round(c.h * s)); render(t, c, Math.min(c.dur - 1, Math.round(c.dur * 0.5)), s); cv.width = 300; cv.height = 375; const k = Math.max(300 / t.canvas.width, 375 / t.canvas.height); cv.getContext('2d').drawImage(t.canvas, 150 - (t.canvas.width * k) / 2, 187 - (t.canvas.height * k) / 2, t.canvas.width * k, t.canvas.height * k); done(t); });
  const e = $('#exc', o); if (e) { const c = comp(), s = 480 / Math.max(c.w, c.h); e.width = c.w * s; e.height = c.h * s; render(e.getContext('2d'), c, ui.f, s); }
}

// ------------------------------------------------------------------ preview
let buf = null, queued = false;
function paint() { if (!queued) { queued = true; requestAnimationFrame(() => { queued = false; paintNow(); }); } }
function stageRect() { const s = $('.stage', app), c = comp(), w = s.clientWidth, h = s.clientHeight, m = ui.full ? 0 : 10, k = Math.min((w - m * 2) / c.w, (h - m * 2) / c.h) * ui.view.z; return { w, h, k, x: w / 2 - (c.w * k) / 2 + ui.view.x, y: h / 2 - (c.h * k) / 2 + ui.view.y }; }
function paintNow() {
  const cv = $('#cv', app); if (!cv || ui.page) return; const [x, w, h] = hidpi(cv), c = comp(), r = stageRect(), d = Math.min(2, devicePixelRatio || 1), s = clamp(r.k * d * (ui.q === 1 ? 1 : ui.q === 0.5 ? 0.8 : ui.q), 0.05, 1);
  ui.f = clamp(ui.f, 0, c.dur - 1); buf = buf || canvas(1, 1); const W = Math.round(c.w * s), Hh = Math.round(c.h * s); if (buf.width !== W || buf.height !== Hh) { buf.width = W; buf.height = Hh; }
  render(buf.getContext('2d'), c, ui.f, s); x.imageSmoothingQuality = 'high'; x.drawImage(buf, r.x, r.y, c.w * r.k, c.h * r.k); overlay(r);
}
let handles = null;
function overlay(r) {
  const [x, w, h] = hidpi($('#ov', app)), c = comp(), l = sel(); handles = null;
  const box = (a, b, cw, ch) => x.strokeRect(r.x + a * r.k, r.y + b * r.k, cw * r.k, ch * r.k);
  if (ui.grid) { x.strokeStyle = 'rgba(255,255,255,.28)'; x.lineWidth = 1; x.beginPath(); for (let i = 1; i < 6; i++) { x.moveTo(r.x + (c.w * r.k * i) / 6, r.y); x.lineTo(r.x + (c.w * r.k * i) / 6, r.y + c.h * r.k); x.moveTo(r.x, r.y + (c.h * r.k * i) / 6); x.lineTo(r.x + c.w * r.k, r.y + (c.h * r.k * i) / 6); } x.stroke(); }
  if (ui.safe) { x.fillStyle = 'rgba(255,141,99,.22)'; const W = c.w * r.k, Q = c.h * r.k; x.fillRect(r.x, r.y, W, Q * 0.12); x.fillRect(r.x, r.y + Q * 0.8, W, Q * 0.2); x.fillRect(r.x + W * 0.87, r.y + Q * 0.12, W * 0.13, Q * 0.68); x.strokeStyle = '#ff8d63'; x.lineWidth = 1; box(0, c.h * 0.12, c.w * 0.87, c.h * 0.68); }
  if (ui.pen) return penOverlay(x, r);
  if (l && ui.mpath && !ui.playing && !ui.full) pathOverlay(x, r, l);
  if (!l || ui.playing || ui.full || !l.on || ['audio', 'adjust'].includes(l.type) || ui.f < l.in || ui.f >= l.out) return;
  if (ui.panel === 'mask') { x.save(); x.setLineDash([5, 4]); x.strokeStyle = '#d9c26a'; x.lineWidth = 1.5; const m = new DOMMatrix([r.k, 0, 0, r.k, r.x, r.y]).multiply(matrix(l, c, ui.f)); for (const k of l.masks) { x.save(); x.transform(m.a, m.b, m.c, m.d, m.e, m.f); x.beginPath(); const [a, b, W, Q] = ['x', 'y', 'w', 'h'].map((n) => val(k.p[n], ui.f)); if (k.shape === 'ellipse') x.ellipse(a, b, W / 2, Q / 2, 0, 0, 7); else x.rect(a - W / 2, b - Q / 2, W, Q); x.restore(); x.stroke(); } x.restore(); }
  const m = new DOMMatrix([r.k, 0, 0, r.k, r.x, r.y]).multiply(matrix(l, c, ui.f)), [hw, hh] = half(l, c, ui.f), pt = (a, b) => { const q = m.transformPoint({ x: a, y: b }); return [q.x, q.y]; }, cs = [pt(-hw, -hh), pt(hw, -hh), pt(hw, hh), pt(-hw, hh)], o = pt(...val(l.pr.anchor, ui.f));
  x.strokeStyle = 'rgba(0,0,0,.55)'; x.lineWidth = 3.5; const path = () => { x.beginPath(); cs.forEach((p, i) => x[i ? 'lineTo' : 'moveTo'](...p)); x.closePath(); x.stroke(); }; path(); x.strokeStyle = '#f2f0ec'; x.lineWidth = 1.5; path();
  // Handles never leave the preview: a corner outside it is shown at the edge, where a finger can reach it.
  const inb = ([a, b]) => [clamp(a, 13, w - 13), clamp(b, 13, h - 13)], hs = cs.map(inb), top = [(cs[0][0] + cs[1][0]) / 2, (cs[0][1] + cs[1][1]) / 2], bot = [(cs[2][0] + cs[3][0]) / 2, (cs[2][1] + cs[3][1]) / 2], len = Math.hypot(top[0] - bot[0], top[1] - bot[1]) || 1;
  let rot = [top[0] + ((top[0] - bot[0]) / len) * 30, top[1] + ((top[1] - bot[1]) / len) * 30]; if (rot[1] < 13 || rot[1] > h - 13) rot = [bot[0] + ((bot[0] - top[0]) / len) * 30, bot[1] + ((bot[1] - top[1]) / len) * 30]; rot = inb(rot);
  if (l.type !== 'camera') { for (const p of hs) { x.fillStyle = '#f2f0ec'; x.strokeStyle = '#1b1b1c'; x.lineWidth = 1.5; x.beginPath(); x.arc(...p, 7, 0, 7); x.fill(); x.stroke(); } x.fillStyle = '#ff8d63'; x.beginPath(); x.arc(...rot, 8, 0, 7); x.fill(); x.stroke(); x.strokeStyle = '#2a1208'; x.beginPath(); x.arc(...rot, 3.5, 0.6, 5.4); x.stroke(); }
  x.strokeStyle = '#ff8d63'; x.lineWidth = 2; x.beginPath(); x.arc(...o, 5, 0, 7); x.moveTo(o[0] - 10, o[1]); x.lineTo(o[0] + 10, o[1]); x.moveTo(o[0], o[1] - 10); x.lineTo(o[0], o[1] + 10); x.stroke();
  handles = { hs, rot, o };
}
function hitLayer(px, py) { const c = comp(), r = stageRect(), base = new DOMMatrix([r.k, 0, 0, r.k, r.x, r.y]); return c.layers.find((l) => { if (!l.on || l.lock || ui.f < l.in || ui.f >= l.out || ['audio', 'adjust', 'camera', 'light'].includes(l.type)) return false; const q = base.multiply(matrix(l, c, ui.f)).inverse().transformPoint({ x: px, y: py }), [a, b] = half(l, c, ui.f); return Math.abs(q.x) <= a + 8 / r.k && Math.abs(q.y) <= b + 8 / r.k; }); }

// ------------------------------------------------------------------ redraw
function draw() { layout(); drawTop(); drawTrans(); drawDock(); drawWork(); drawOver(); paint(); }
/** After the playhead or a value moved: only what depends on them. */
function tick() {
  const t = $('#tc', app); if (t) t.textContent = tc(ui.f);
  placeHead(); drawScrub(); drawDial(); if (ui.panel === 'graph') drawGraph();
  app.querySelectorAll('[data-n]').forEach((b) => { if (b.dataset.n in R) { const u = R[b.dataset.n].unit; b.innerHTML = fmt(getNum(b.dataset.n)) + (u ? `<small>${u}</small>` : ''); } });
  app.querySelectorAll('[data-k]').forEach((b) => { const q = propAt(b.dataset.k); if (q && q.p) { b.classList.toggle('has', !!q.p.k.length); b.classList.toggle('at', q.p.k.some((k) => k.t === ui.f)); } });
  app.querySelectorAll('[data-v]').forEach((b) => { const [id, p] = b.dataset.v.split('|'), q = propAt(p, lay(+id)); if (q && q.p) b.textContent = show(val(q.p, ui.f)); });
  paint();
}
function seek(f) { ui.f = clamp(Math.round(f), 0, comp().dur - 1); for (const a of ASSETS) if (a.el && a.kind === 'video' && !ui.playing) { const l = comp().layers.find((q) => q.asset === a.id); if (l) a.el.currentTime = Math.min(a.dur, srcTime(l, ui.f, comp().fps)); } tick(); }

// ------------------------------------------------------------------ playback
let t0 = 0, f0 = 0; const sounds = {};
function sound(a) { if (!sounds[a.id]) { const s = new Audio(a.beat ? URL.createObjectURL(beatWav()) : a.url); s.preload = 'auto'; sounds[a.id] = s; } return sounds[a.id]; }
function play(on = !ui.playing) {
  ui.playing = on; const c = comp();
  if (on) { if (ui.f >= c.dur - 1) ui.f = 0; t0 = performance.now(); f0 = ui.f; requestAnimationFrame(loop); } else { Object.values(sounds).forEach((s) => s.pause()); ASSETS.forEach((a) => a.kind === 'video' && a.el && a.el.pause()); }
  drawTrans(); paint();
}
function loop(now) {
  if (!ui.playing) return; const c = comp(); let f = f0 + ((now - t0) / 1000) * c.fps;
  if (f >= c.dur) { if (!ui.loop) { ui.f = c.dur - 1; tick(); return play(false); } t0 = now; f0 = 0; f = 0; Object.values(sounds).forEach((s) => s.pause()); }
  ui.f = Math.floor(f);
  for (const l of c.layers) { const a = l.asset && asset(l.asset); if (!a || (a.kind !== 'audio' && !a.el)) continue; const el = a.kind === 'audio' ? sound(a) : a.el, live = l.on && ui.f >= l.in && ui.f < l.out; if (!live) { if (!el.paused) el.pause(); continue; } const t = srcTime(l, f, c.fps); el.volume = clamp(10 ** (val(l.pr.vol, ui.f) / 20) * (l.fadeIn ? clamp((f - l.in) / l.fadeIn, 0, 1) : 1) * (l.fadeOut ? clamp((l.out - f) / l.fadeOut, 0, 1) : 1), 0, 1); el.playbackRate = clamp(l.speed / 100, 0.1, 8); if (el.paused) { el.currentTime = t; el.play().catch(() => {}); } else if (Math.abs(el.currentTime - t) > 0.25) el.currentTime = t; }
  tick(); requestAnimationFrame(loop);
}

// ------------------------------------------------------------------ colour
const hsvHex = ([h, s, v]) => { const f = (n) => { const k = (n + h / 60) % 6; return Math.round(255 * (v - v * s * Math.max(0, Math.min(k, 4 - k, 1)))); }; return '#' + [f(5), f(3), f(1)].map((n) => n.toString(16).padStart(2, '0')).join(''); };
const hexHsv = (hex) => { const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255), v = Math.max(r, g, b), d = v - Math.min(r, g, b); return [d ? (((v === r ? (g - b) / d : v === g ? 2 + (b - r) / d : 4 + (r - g) / d) * 60) + 360) % 360 : 0, v ? d / v : 0, v]; };
function colGet() { const [a, b] = ui.colAt.split('.'); return a === 'own' ? sel()[b] : a === 'nc' ? ui.nc.bg : comp().bg; }
function colPut(hex) { const [a, b] = ui.colAt.split('.'); if (a === 'own') sel()[b] = hex; else if (a === 'nc') ui.nc.bg = hex; else comp().bg = hex; }

// ------------------------------------------------------------------ actions
function fitSpeed(l) { const a = l.asset && asset(l.asset), c = comp(); if (a && a.dur) l.out = Math.min(Math.max(l.in + 1, l.in + Math.round((a.dur * c.fps * 100) / l.speed)), c.dur * 4); }
function insert(l) { const c = comp(), i = ui.sel ? c.layers.findIndex((x) => x.id === ui.sel) : 0; c.layers.splice(Math.max(0, i), 0, l); ui.sel = l.id; ui.keys = []; }
function addAsset(a) { const c = comp(), l = layer(a.kind, a.name.replace(/\.\w+$/, ''), c, { asset: a.id, in: ui.f }); l.out = a.dur ? Math.min(c.dur, ui.f + Math.round(a.dur * c.fps)) : c.dur; insert(l); return l; }
function animKeys(p, ks) { p.k = ks; }
const eachKey = (fn) => { for (const q of ui.keys) { const l = lay(q.l), r = l && propAt(q.p, l), k = r && r.p.k.find((x) => x.t === q.t); if (k) fn(k, r.p, l); } };
const go = (page) => { ui.from = ui.page === 'home' ? 'home' : ui.page && page !== 'media' ? ui.from : null; if (ui.playing) play(false); ui.page = page; ui.sheet = null; };
let exT = 0;
const A = {
  home() { go('home'); ui.from = null; draw(); }, editor() { cancelAnimationFrame(exT); ui.page = null; ui.sheet = null; ui.prog = 0; draw(); },
  page(p) { go(p); if (p === 'export') ui.prog = 0; if (p === 'media') { ui.pickMedia.clear(); ui.mediaTab = 'all'; } draw(); }, media(t) { go('media'); ui.pickMedia.clear(); ui.mediaTab = t; draw(); },
  sheet(s) { ui.sheet = s; draw(); }, closesheet() { if (ui.sheet === 'color') commit(); ui.sheet = null; ui.typed = ''; draw(); },
  panel(p) { ui.panel = p === ui.panel ? null : p || null; ui.sub = null; ui.sheet = null; ui.page = null; ui.query = ''; draw(); },
  undo() { const l = travel(H.undo, H.redo); after(l && `Undid ${l.toLowerCase()}`); }, redo() { const l = travel(H.redo, H.undo); after(l && `Redid ${l.toLowerCase()}`); },
  jump(n) { n = +n; for (let i = 0; i < Math.abs(n); i++) n > 0 ? travel(H.undo, H.redo) : travel(H.redo, H.undo); after('Jumped in history'); },
  play: () => play(), step(n) { if (ui.playing) play(false); seek(ui.f + +n); }, full() { ui.full = !ui.full; ui.wasSplit = ui.full; draw(); },
  goto(t) { if (t === undefined) { ui.typed = ''; ui.sheet = 'goto'; draw(); } else seek(+t); },
  gt(k) { if (k === 'Start') return A.closesheet(), seek(0); if (k === 'End') return A.closesheet(), seek(comp().dur - 1); ui.typed = k === '⌫' ? (ui.typed || '').slice(0, -1) : ((ui.typed || '') + k).slice(-6); drawOver(); },
  gtok() { const c = comp(), s = (ui.typed || '').padStart(6, '0'), f = ui.typed ? (+s.slice(0, 2) * 60 + +s.slice(2, 4)) * c.fps + +s.slice(4) : ui.f; A.closesheet(); seek(f); },
  zoom(k) { ui.zoom = clamp(ui.zoom * +k, minZoom() / 1.01, 40); drawWork(); },
  names() { ui.names = 1 - ui.names; draw(); }, twirl(id) { id = +id; ui.open.has(id) ? ui.open.delete(id) : ui.open.add(id); drawWork(); },
  pick(id) { if (ui.many) return A.manytap(id); ui.sel = +id === ui.sel && !ui.keys.length ? null : +id; ui.keys = []; if (!ui.sel) ui.panel = null; draw(); }, eye(id) { act('Show or hide layer', () => { const l = lay(+id); if (l.lock) l.lock = false; else l.on = !l.on; }, false); },
  focus(id, path) { ui.sel = +id; ui.keys = []; ui.panel = path.startsWith('fx') ? 'effects' : path === 'vol' ? 'audio' : ['size', 'track', 'lead', 'sw', 'reveal', 'num', 'along'].includes(path) ? 'text' : sel().type === 'camera' ? 'camera' : ['map', 'chart'].includes(sel().type) && path in { w: 1, h: 1, at: 1, 'at.0': 1, mz: 1, route: 1, grow: 1 } ? sel().type : ['w', 'h', 'sw_', 'round', 'points', 'trim0', 'trim1', 'gang', 'rep', 'repx.0', 'repr', 'reps', 'path'].includes(path) ? 'shape' : 'transform'; ui.focus = path; if (path.startsWith('fx')) { const e = sel().fx.find((q) => q.id === +path.split('.')[1]); if (e) e.open = true; } draw(); },
  num(p) { if (ui.focus !== p) { ui.focus = p; drawWork(); } else { ui.typed = ''; ui.numDef = R[p]; ui.sheet = 'num'; drawOver(); } },
  nk2(k) { let s = ui.typed || ''; s = k === 'C' ? '' : k === '⌫' ? s.slice(0, -1) : k === '±' ? (s.startsWith('-') ? s.slice(1) : '-' + (s || String(getNum(ui.focus)).replace('-', ''))) : k === '.' && s.includes('.') ? s : (s + k).slice(0, 9); ui.typed = s; drawOver(); },
  numok() { const n = parseFloat(ui.typed); ui.sheet = null; ui.typed = ''; if (Number.isFinite(n)) act(`Set ${(R[ui.focus]?.label || 'value').toLowerCase()}`, () => putNum(ui.focus, n), false); else draw(); },
  nudge(d) { const r = R[ui.focus]; if (r) { edit(`Change ${r.label.toLowerCase()}`, () => putNum(ui.focus, getNum(ui.focus) + d * r.step * ui.mul)); drawTop(); tick(); } }, mul() { ui.mul = { 1: 10, 10: 0.1, 0.1: 1 }[ui.mul]; $('.mul', app).textContent = '×' + ui.mul; drawDial(); },
  key(p) { const q = propAt(p); let on; act('Toggle keyframe', () => { on = toggleKey(q.p, ui.f); }, false); ui.focus = p; say(on ? 'Keyframe added' : 'Keyframe removed'); drawWork(); },
  nk(d) { const l = sel(), q = ui.panel === 'graph' ? propAt(ui.gp) : propAt(ui.focus), own = q && q.p && q.p.k.length ? q.p.k.map((k) => k.t) : layerKeys(l), t = own.sort((a, b) => a - b), n = d > 0 ? t.find((x) => x > ui.f) : [...t].reverse().find((x) => x < ui.f); if (n === undefined) say('No more keyframes this way'); else seek(n); },
  link() { ui.linkScale = ui.linkScale === false; drawWork(); }, sw(k) { act('Change layer switch', () => { const l = sel(); l[k] = !l[k]; }, false); }, own(k, v) { act(`Change ${k}`, () => { sel()[k] = v; }, false); },
  resetgroup() { act('Reset transform', () => { const l = sel(), c = comp(), n = { anchor: [0, 0], pos: l.parent ? [0, 0] : [c.w / 2, c.h / 2], scale: [100, 100], rot: 0, op: 100, z: 0, rx: 0, ry: 0 }; for (const k in n) l.pr[k] = prop(n[k]); }); },
  place(k) { act('Place layer', () => { const l = sel(), c = comp(), [a, b] = half(l, c, ui.f), s = val(l.pr.scale, ui.f); if (k === 'fit') { const z = Math.min(c.w / (a * 2), c.h / (b * 2)) * 100; setVal(l.pr.scale, ui.f, [z, z]); } if ((k === 'fit' || k === 'centre') && !l.parent) setVal(l.pr.pos, ui.f, [c.w / 2, c.h / 2]); if (k === 'fliph') setVal(l.pr.scale, ui.f, [-s[0], s[1]]); if (k === 'flipv') setVal(l.pr.scale, ui.f, [s[0], -s[1]]); }, false); },
  fxbrowse() { ui.panel = 'effects'; ui.sub = 'browse'; draw(); }, fxback() { ui.sub = null; ui.query = ''; draw(); }, cat(c) { ui.cat = c; drawWork(); }, fav(n) { ui.fav.has(n) ? ui.fav.delete(n) : ui.fav.add(n); drawWork(); },
  fxadd(n) { if (SURFACE.presets.some((p) => p[0] === n)) return A.preset(n); const l = sel(); if (!l || ['audio', 'camera', 'light'].includes(l.type)) { ui.page = null; draw(); return say('Select a visible layer first'); } act(`Add ${n}`, () => { l.fx.forEach((e) => (e.open = false)); const e = makeFx(n); l.fx.push(e); ui.focus = `fx.${e.id}.${fxDefs(n)[0][0]}`; ui.panel = 'effects'; ui.sub = null; ui.query = ''; ui.page = null; }, FX[n] ? `Added ${n}` : `Added ${n} (drawn by the real engine)`); },
  fxopen(id) { const e = sel().fx.find((x) => x.id === +id); e.open = !e.open; draw(); }, fxon(id) { act('Turn effect on or off', () => { const e = sel().fx.find((x) => x.id === +id); e.on = !e.on; }, false); }, fxdel(id) { act('Remove effect', () => { sel().fx = sel().fx.filter((x) => x.id !== +id); }); }, fxup(id) { act('Reorder effects', () => { const f = sel().fx, i = f.findIndex((x) => x.id === +id); f.splice(i - 1, 0, ...f.splice(i, 1)); }, false); },
  copyfx() { ui.fxClip = copy(sel().fx); say(`${ui.fxClip.length} effects copied`); }, pastefx() { if (!ui.fxClip?.length) return say('Copy effects from a layer first'); act('Paste effects', () => sel().fx.push(...ui.fxClip.map((e) => ({ ...copy(e), id: uid++ })))); },
  copystyle() { const l = sel(); ui.styleClip = copy({ fx: l.fx, blend: l.blend, fill: l.fill, stroke: l.stroke, font: l.font, weight: l.weight }); say('Style copied'); }, pastestyle() { if (!ui.styleClip) return say('Copy a style first'); act('Paste style', () => { const l = sel(), s = copy(ui.styleClip); l.fx = s.fx.map((e) => ({ ...e, id: uid++ })); for (const k of ['blend', 'fill', 'stroke', 'font', 'weight']) if (s[k] !== undefined && l[k] !== undefined) l[k] = s[k]; }); },
  gp(p) { ui.gp = p; drawWork(); }, gmode() { ui.graph = ui.graph === 'value' ? 'speed' : 'value'; drawWork(); }, segease(e) { const k = segEase(sel()); if (k) act('Change easing', () => { k.e = copy(EASE[e]); }, false); },
  ease(e) { act('Change easing', () => eachKey((k, p) => { k.e = copy(EASE[e]); if (e === 'easy') { const i = p.k.indexOf(k); if (i > 0 && p.k[i - 1].e !== 'hold') { p.k[i - 1].e = [p.k[i - 1].e[0], p.k[i - 1].e[1], EASE.easy[2], EASE.easy[3]]; } } })); },
  delkeys() { act('Delete keyframes', () => { eachKey((k, p) => { p.k = p.k.filter((x) => x !== k); if (!p.k.length) p.v = k.v; }); ui.keys = []; }); }, donekeys() { ui.keys = []; draw(); },
  copykeys() { const out = []; eachKey((k, p, l) => out.push({ p: ui.keys.find((q) => q.l === l.id && q.t === k.t).p, k: copy(k) })); const m = Math.min(...out.map((o) => o.k.t)); out.forEach((o) => (o.k.t -= m)); ui.clip = out; say(`${out.length} keyframe copied`); }, pastekeys() { if (!ui.clip) return say('Copy a keyframe first'); act('Paste keyframes', () => ui.clip.forEach((o) => { const q = propAt(o.p); if (q && q.p) { const t = o.k.t + ui.f; q.p.k = q.p.k.filter((x) => x.t !== t); q.p.k.push({ ...copy(o.k), t }); q.p.k.sort((a, b) => a.t - b.t); } })); },
  font(f) { act('Change font', () => { sel().font = f; }, false); document.fonts?.load(`800 40px "${f}"`).then(paint, () => {}); }, bold() { act('Change weight', () => { const l = sel(); l.weight = l.weight > 600 ? 400 : 800; }, false); }, importfont() { say('Opens the phone file picker for .ttf and .otf'); },
  anim(k) { act('Animate text', () => { const l = sel(), p = l.pr, a = ui.f, b = Math.min(l.out - 1, a + 24), s = val(p.scale, a), o = val(p.pos, a); if (k === 'type') animKeys(p.reveal, [key(a, 0, EASE.linear), key(Math.min(l.out - 1, a + 36), 100)]); if (k === 'fade') { animKeys(p.op, [key(a, 0, EASE.out), key(b, 100)]); animKeys(p.pos, [key(a, [o[0], o[1] + 90], EASE.soft), key(b, o)]); } if (k === 'pop') animKeys(p.scale, [key(a, [0, 0], EASE.over), key(b, s)]); if (k === 'slide') animKeys(p.pos, [key(a, [o[0] - comp().w, o[1]], EASE.soft), key(b, o)]); if (k === 'track') { animKeys(p.track, [key(a, 60, EASE.soft), key(b, val(p.track, a))]); animKeys(p.op, [key(a, 0, EASE.out), key(b, 100)]); } }, 'Animation added. Press play'); },
  add(t, x) { const c = comp(); ui.sheet = null; ui.page = null; act(`Add ${TYPES[t].label.toLowerCase()}`, () => { const n = c.layers.filter((l) => l.type === t).length + 1; const l = t === 'comp' ? layer('comp', P.comps.find((q) => q.id === +x).name, c, { comp: +x, in: ui.f }) : layer(t, `${TYPES[t].label} ${n}`, c, { in: ['camera', 'adjust', 'null'].includes(t) ? 0 : ui.f, ...(t === 'shape' ? { shape: x } : {}) }); insert(l); }); ui.panel = t === 'text' ? 'text' : t === 'shape' ? 'shape' : t === 'adjust' ? 'effects' : ui.panel ? 'transform' : null; if (t === 'adjust') ui.sub = 'browse'; else ui.sub = null; draw(); },
  use(id) { act('Add media', () => addAsset(asset(id))); }, mtab(t) { ui.mediaTab = t; drawOver(); }, mpick(id) { ui.pickMedia.has(id) ? ui.pickMedia.delete(id) : ui.pickMedia.add(id); drawOver(); }, madd(to) { const ids = [...ui.pickMedia]; ui.page = null; ui.pickMedia.clear(); if (to === 'project') { ui.panel = 'project'; draw(); say('Imported to the project'); } else act(`Add ${ids.length} media`, () => ids.forEach((i) => addAsset(asset(i)))); }, device() { $('#file').click(); },
  split() { const l = sel(); if (ui.f <= l.in || ui.f >= l.out) return say('Move the playhead over the layer to split it'); act('Split layer', () => { const c = comp(), n = { ...copy(l), id: uid++, in: ui.f, name: l.name }; l.out = ui.f; c.layers.splice(c.layers.indexOf(l), 0, n); ui.sel = n.id; }); }, trim(s) { const l = sel(); if (s === 'in' ? ui.f >= l.out : ui.f < l.in) return say('Move the playhead over the layer first'); act(s === 'in' ? 'Trim start to playhead' : 'Trim end to playhead', () => { if (s === 'in') l.in = ui.f; else l.out = ui.f + 1; }); },
  dup() { act('Duplicate layer', () => { const c = comp(), l = sel(), n = { ...copy(l), id: uid++, name: l.name + ' copy' }; c.layers.splice(c.layers.indexOf(l), 0, n); ui.sel = n.id; }); }, del() { act('Delete layer', () => { const c = comp(), l = sel(); c.layers = c.layers.filter((x) => x !== l); c.layers.forEach((x) => { if (x.parent === l.id) x.parent = null; if (x.matte?.id === l.id) x.matte = null; }); ui.sel = null; ui.panel = null; }, 'Layer deleted. Undo brings it back'); },
  order(n) { act('Reorder layers', () => { const c = comp(), l = sel(), i = c.layers.indexOf(l); c.layers.splice(i, 1); c.layers.splice(clamp(i + +n, 0, c.layers.length), 0, l); }, false); },
  blend(b) { act('Change blending mode', () => { sel().blend = b; }, `Blending mode: ${b}`); }, matte(id) { act('Change track matte', () => { sel().matte = +id ? { id: +id, luma: false, inv: false } : null; }, false); }, mattek(k) { act('Change track matte', () => { const m = sel().matte; m[k] = !m[k]; }, false); },
  parent(id) { act('Change parent', () => reparent(sel(), +id || null), false); }, nullparent() { act('Add null parent', () => { const c = comp(), l = sel(), n = layer('null', `Null ${c.layers.filter((x) => x.type === 'null').length + 1}`, c); const m = matrix(l, c, ui.f); n.pr.pos = prop([Math.round(m.e), Math.round(m.f)]); c.layers.splice(c.layers.indexOf(l), 0, n); reparent(l, n.id); }); },
  maskadd(s) { act('Add mask', () => { const l = sel(), [a, b] = half(l, comp(), ui.f), id = uid++; l.masks.push({ id, shape: s, on: true, inv: false, mode: 'Add', p: { x: prop(0), y: prop(0), w: prop(Math.round(a * 1.4)), h: prop(Math.round(b * 1.4)), feather: prop(0), exp: prop(0), op: prop(100) } }); ui.focus = `mask.${id}.feather`; }); }, maskdel(id) { act('Remove mask', () => { sel().masks = sel().masks.filter((m) => m.id !== +id); }); }, maskon(id) { act('Turn mask on or off', () => { const m = sel().masks.find((q) => q.id === +id); m.on = !m.on; }, false); }, maskinv(id) { act('Invert mask', () => { const m = sel().masks.find((q) => q.id === +id); m.inv = !m.inv; }, false); }, maskmode(id, k) { act('Change mask mode', () => { sel().masks.find((q) => q.id === +id).mode = k; }, false); },
  spd(n) { act('Change speed', () => { const l = sel(); l.speed = +n; fitSpeed(l); }, false); }, freeze() { act('Freeze frame', () => { const l = sel(), c = comp(), n = { ...copy(l), id: uid++, name: l.name + ' freeze', in: ui.f, speed: 0.001 }; c.layers.splice(c.layers.indexOf(l), 0, n); }); },
  beats() { act('Mark the beats', () => { const c = comp(), l = sel(); c.markers = c.markers.filter((m) => m.name !== 'Beat'); for (let t = 0; l.in + t < Math.min(l.out, c.dur); t += c.fps / 2) c.markers.push({ t: Math.round(l.in + t), name: 'Beat' }); c.markers.sort((a, b) => a.t - b.t); }, `Beats marked`); },
  markadd() { act('Add marker', () => { const c = comp(); c.markers.push({ t: ui.f, name: `Marker ${c.markers.length + 1}` }); c.markers.sort((a, b) => a.t - b.t); }); }, markdel(i) { act('Delete marker', () => comp().markers.splice(+i, 1)); },
  opencomp(id) { const l = sel(); ui.many = ui.pen = null; P.active = id ? +id : l.comp; ui.sel = null; ui.keys = []; ui.panel = null; ui.page = null; ui.sheet = null; ui.view = { z: 1, x: 0, y: 0 }; ui.f = Math.min(ui.f, comp().dur - 1); draw(); fitTime(); draw(); },
  precomp() { act('Pre-compose', () => { const c = comp(), l = sel(), i = c.layers.indexOf(l), n = newComp(`${l.name} comp`, c.w, c.h, c.fps, c.dur / c.fps, '#00000000'); n.layers = [l]; const k = layer('comp', n.name, c, { comp: n.id }); l.parent = null; c.layers[i] = k; P.comps.push(n); ui.sel = k.id; ui.panel = null; }); },
  ncasp(w, h) { ui.nc.w = +w; ui.nc.h = +h; drawOver(); }, ncres(s) { const n = ui.nc, k = +s / Math.min(n.w, n.h); n.w = Math.round((n.w * k) / 2) * 2; n.h = Math.round((n.h * k) / 2) * 2; drawOver(); }, nc(k, v) { ui.nc[k] = +v; drawOver(); }, create() { const n = ui.nc; edit('New composition', () => { const c = newComp(n.name || 'Composition', n.w, n.h, n.fps, n.sec, n.bg); P.comps.unshift(c); P.active = c.id; }); ui.f = 0; A.opencomp(P.active); },
  casp(w, h) { act('Change composition shape', () => { const c = comp(), dx = (+w - c.w) / 2, dy = (+h - c.h) / 2; c.w = +w; c.h = +h; c.layers.forEach((l) => { if (!l.parent) { const s = (v) => [v[0] + dx, v[1] + dy]; l.pr.pos.v = s(l.pr.pos.v); l.pr.pos.k.forEach((k) => (k.v = s(k.v))); } }); ui.view = { z: 1, x: 0, y: 0 }; }, false); }, cfps(n) { act('Change frame rate', () => { comp().fps = +n; }, false); }, cdur(n) { act('Change length', () => { const c = comp(), was = c.dur; c.dur = +n * c.fps; c.layers.forEach((l) => { if (l.out === was) l.out = c.dur; }); }, false); fitTime(); draw(); }, compmb() { act('Motion blur', () => { comp().mb = !comp().mb; }, false); },
  vz(z) { ui.view = { z: +z, x: 0, y: 0 }; draw(); }, vq(q) { ui.q = +q; draw(); }, t(k) { ui[k] = !ui[k]; draw(); }, nav(n) { ui.nav = n; draw(); guide(); },
  color(at) { ui.colAt = at; begin('Change colour'); ui.hsv = hexHsv(colGet().slice(0, 7)); ui.sheet = 'color'; draw(); }, setcol(h) { ui.hsv = hexHsv(h); colPut(h); drawOver(); drawWork(); paint(); }, eyedrop() { ui.sheet = null; ui.drop = true; draw(); say('Tap a colour in the preview'); },
  ex(k, v) { ui.ex[k] = isNaN(+v) ? v : +v; drawOver(); }, exgo() { ui.prog = 0.0001; drawOver(); const c = comp(); let f = 0; const run = () => { const e = $('#exc', app); if (!e || ui.page !== 'export') return; const s = e.width / c.w; for (let i = 0; i < 2 && f < c.dur; i++, f++) render(e.getContext('2d'), c, f, s); ui.prog = f / c.dur; $('#exm', app).style.width = ui.prog * 100 + '%'; $('#ext', app).textContent = `Frame ${f} of ${c.dur}`; if (f >= c.dur) { ui.prog = 1; drawOver(); } else exT = requestAnimationFrame(run); }; exT = requestAnimationFrame(run); }, excancel() { cancelAnimationFrame(exT); ui.prog = 0; drawOver(); }, exagain() { ui.prog = 0; drawOver(); },
  upgo() { ui.up = 0; const n = () => { if (ui.page !== 'update' || typeof ui.up !== 'number') return; ui.up++; if (ui.up >= 4) ui.up = 'done'; else upT = setTimeout(n, 900); drawOver(); }; drawOver(); let upT = setTimeout(n, 900); }, upreset() { ui.up = 'found'; drawOver(); },
  snapshot() { ui.sheet = null; draw(); say('Frame saved to Pictures (in the app)'); }, duproj() { ui.sheet = null; edit('Duplicate project', () => { const c = copy(P.comps[0]); c.id = uid++; c.name += ' copy'; P.comps.push(c); }); draw(); },
  eng(id) { ui.sheet = null; ui.page = null; draw(); say(`Runs ${id} in the engine`); },
};
function after(m) { ui.keys = []; ui.many = null; if (ui.pen && !penTarget()) ui.pen = null; if (ui.sel && !sel()) { ui.sel = null; ui.panel = null; } ui.f = Math.min(ui.f, comp().dur - 1); draw(); if (m) say(m); }
/** Change a layer's parent without moving it on screen. */
function reparent(l, id) { const c = comp(), was = matrix(l, c, ui.f), a = val(l.pr.anchor, ui.f), at = was.transformPoint({ x: a[0], y: a[1] }); l.parent = id; const up = id ? matrix(lay(id), c, ui.f).inverse() : new DOMMatrix(), n = up.transformPoint(at), o = val(l.pr.pos, ui.f), d = [n.x - o[0], n.y - o[1]], mv = (v) => [Math.round(v[0] + d[0]), Math.round(v[1] + d[1])]; l.pr.pos.v = mv(l.pr.pos.v); l.pr.pos.k.forEach((k) => (k.v = mv(k.v))); }

// ------------------------------------------------------------------ input
let hush = 0; // swallow the click that ends a drag
document.addEventListener('click', (e) => { if (performance.now() < hush) { hush = 0; return; } const b = e.target.closest('[data-a]'); if (!b || b.disabled) return; const [n, ...arg] = b.dataset.a.split('|'); if (n && A[n]) A[n](...arg); });
document.addEventListener('input', (e) => {
  const v = e.target.value, l = sel();
  switch (e.target.id) {
    case 'txt': begin('Edit text'); l.text = v; if (l.name.startsWith('Text ') || l.auto) { l.auto = true; l.name = v.replace(/\n/g, ' ').slice(0, 24) || 'Text'; } paint(); break;
    case 'lname': begin('Rename layer'); l.name = v; break; case 'cname': begin('Rename composition'); comp().name = v; drawTop(); break; case 'ncname': ui.nc.name = v; break;
    case 'fxq': ui.query = v; $('#fxl', app).outerHTML = fxBrowser().body; break; case 'tq': { ui.tq = v; const h = document.createElement('div'); h.innerHTML = PAGES.tools(); $('#tl', app).innerHTML = $('#tl', h).innerHTML; break; }
    case 'hex': if (/^#[0-9a-f]{6}$/i.test(v)) { ui.hsv = hexHsv(v); colPut(v); paint(); } break;
  }
});
document.addEventListener('focusout', (e) => { if (['txt', 'lname', 'cname'].includes(e.target.id)) { commit(); drawTop(); } });
$('#file').addEventListener('change', async (e) => {
  const files = [...e.target.files]; e.target.value = ''; let n = 0;
  for (const f of files) {
    const kind = f.type.split('/')[0], url = URL.createObjectURL(f), a = { id: 'u' + uid++, kind, name: f.name, url };
    try {
      if (kind === 'image') { a.el = new Image(); a.el.src = url; await a.el.decode(); a.w = a.el.naturalWidth; a.h = a.el.naturalHeight; }
      else { a.el = document.createElement(kind); a.el.src = url; a.el.muted = kind === 'video'; a.el.playsInline = true; await new Promise((ok, no) => { a.el.onloadeddata = ok; a.el.onerror = no; setTimeout(no, 8000); }); a.dur = a.el.duration; a.w = a.el.videoWidth; a.h = a.el.videoHeight; if (kind === 'video') a.el.onseeked = paint; else { sounds[a.id] = a.el; a.el = null; } }
      ASSETS.unshift(a); ui.pickMedia.add(a.id); n++;
    } catch (x) { URL.revokeObjectURL(url); say(`This phone cannot open ${f.name}`); }
  }
  if (n) { ui.page = 'media'; ui.sheet = null; ui.mediaTab = 'all'; draw(); }
});

const loc = (e, el) => { const r = el.getBoundingClientRect(), k = r.width / (el.offsetWidth || el.clientWidth || 1) || 1; return [(e.clientX - r.left) / k, (e.clientY - r.top) / k, k]; };
const pts = new Map(); let drag = null;
function snapF(f, skip) { if (!ui.snap) return Math.round(f); const c = comp(), t = [0, c.dur, ui.f, ...c.markers.map((m) => m.t), ...c.layers.filter((l) => l.id !== skip).flatMap((l) => [l.in, l.out])], n = t.reduce((a, b) => (Math.abs(b - f) < Math.abs(a - f) ? b : a), 1e9); return Math.abs(n - f) * ui.zoom < 8 ? n : Math.round(f); }
app.addEventListener('pointerdown', (e) => {
  if (e.button) return; const T = e.target, on = (s) => T.closest(s); pts.set(e.pointerId, [e.clientX, e.clientY]);
  if (pts.size === 2 && drag && (drag.t === 'stage' || drag.t === 'trk' || drag.t === 'ruler')) { if (pending) { const w = JSON.parse(pending.was); pending = null; if (drag.moved && drag.t !== 'ruler') { P.comps = w.comps; } } const [a, b] = [...pts.values()]; drag = { t: drag.t === 'stage' ? 'pinch' : 'tpinch', d: Math.hypot(a[0] - b[0], a[1] - b[1]) || 1, m: [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], v: { ...ui.view }, z: ui.zoom, x0: ui.x0 }; return; }
  if (pts.size > 1) return;
  const start = (t, el, o = {}) => { const [x, y, k] = loc(e, el); drag = { t, el, x, y, k, id: e.pointerId, moved: false, ...o }; try { app.setPointerCapture?.(e.pointerId); } catch (x) {} };
  if (on('.ruler')) { if (ui.playing) play(false); start('ruler', on('.ruler'), { f: ui.f }); }
  else if (on('.scrub')) { start('scrub', on('.scrub')); if (ui.playing) play(false); seek(((drag.x - 14) / (on('.scrub').clientWidth - 28)) * (comp().dur - 1)); }
  else if (on('.split')) start('split', app, { s0: parseFloat(getComputedStyle(app).getPropertyValue('--stage')) });
  else if (on('.face')) start('dial', on('.face'), { v: getNum(ui.focus) });
  else if (on('.vb[data-n]')) start('dial', on('.vb'), { n: on('.vb').dataset.n });
  else if (on('.time')) start('time', on('.time'), { f: ui.f });
  else if (on('.sv')) { start('sv', on('.sv')); colDrag(e); } else if (on('.hue')) { start('hue', on('.hue')); colDrag(e); }
  else if (on('.graph')) { start('graph', on('.graph')); if (G?.hs) { const i = G.hs.map((h) => Math.hypot(h[0] - drag.x, h[1] - drag.y)); const n = i[0] < i[1] ? 0 : 1; if (i[n] < 34) { drag.h = n; begin('Change easing'); } } }
  else if (on('.stage')) startStage(e, start, on('.stage'));
  else if (on('.trk')) {
    const el = on('.trk'), l = lay(+el.dataset.t); start('trk', el, { l, f: ui.f }); const path = el.dataset.p;
    if (path) { const p = propAt(path, l).p, k = p.k.reduce((a, b) => (!a || Math.abs(fx2(b.t) - drag.x) < Math.abs(fx2(a.t) - drag.x) ? b : a), null); if (k && Math.abs(fx2(k.t) - drag.x) < 20) Object.assign(drag, { key: k, p, path, was: k.t }); }
    else if (ui.many?.has(l.id) && !l.lock) { drag.g = 'move'; drag.io = [l.in, l.out]; }
    else if (l.id === ui.sel && !l.lock) { const a = fx2(l.in), b = fx2(l.out), x = drag.x; drag.g = Math.abs(x - a - 6) < 24 && x < (a + b) / 2 ? 'in' : Math.abs(x - b + 6) < 24 ? 'out' : x > a && x < b ? 'move' : null; drag.io = [l.in, l.out]; }
  } else if (on('.nb') && !on('.sub') && on('.tl-body')) { const el = on('.tr'); start('hold', el, { l: +el.dataset.l }); drag.timer = setTimeout(() => { if (drag && drag.t === 'hold') { drag.t = 'order'; begin('Reorder layers'); el.classList.add('drop'); $('.tl-body', app).classList.add('ord'); navigator.vibrate?.(12); } }, 380); }
});
function startStage(e, start, el) {
  start('stage', el); if (!ui.drop && (penDown() || pathDown() || cameraDown())) return; const { x, y } = drag, l = sel(), near = (p, r) => p && Math.hypot(p[0] - x, p[1] - y) < r;
  if (ui.drop) { const d = Math.min(2, devicePixelRatio || 1), p = $('#cv', app).getContext('2d').getImageData(x * d, y * d, 1, 1).data; drag = null; ui.drop = false; const hx = '#' + [...p].slice(0, 3).map((n) => n.toString(16).padStart(2, '0')).join(''); colPut(hx); ui.recent = [hx, ...ui.recent.filter((q) => q !== hx)].slice(0, 7); ui.hsv = hexHsv(hx); ui.sheet = 'color'; hush = performance.now() + 300; draw(); return; }
  if (ui.full) { drag.g = 'none'; return; }
  if (l && !l.lock && handles) {
    drag.s = [...val(l.pr.scale, ui.f)]; drag.r = val(l.pr.rot, ui.f); drag.p0 = [...val(l.pr.pos, ui.f)]; drag.o = handles.o;
    if (l.type !== 'camera' && near(handles.rot, 26)) drag.g = 'rot'; else if (l.type !== 'camera' && handles.hs.some((p) => near(p, 24))) drag.g = 'scale';
  }
  if (!drag.g) { const h = hitLayer(x, y); drag.hit = h; if (l && !l.lock && (h === l || (handles && l.type !== 'video' && near(handles.o, 30)) || (h && h.type === 'video' && l !== h && false))) drag.g = 'move'; else drag.g = 'view'; drag.v = { ...ui.view }; }
}
function colDrag(e) { const r = drag.el.getBoundingClientRect(), x = clamp((e.clientX - r.left) / r.width, 0, 1), y = clamp((e.clientY - r.top) / r.height, 0, 1); if (drag.t === 'sv') { ui.hsv[1] = x; ui.hsv[2] = 1 - y; } else ui.hsv[0] = Math.min(359.9, x * 360); const h = hsvHex(ui.hsv); colPut(h); const o = $('#over', app), k = o.querySelectorAll('.knob'); k[0].style.left = ui.hsv[1] * 100 + '%'; k[0].style.top = (1 - ui.hsv[2]) * 100 + '%'; k[0].style.background = h; k[1].style.left = ui.hsv[0] / 3.6 + '%'; k[1].style.background = `hsl(${ui.hsv[0]} 100% 50%)`; $('.sv', o).style.background = `linear-gradient(transparent,#000),linear-gradient(90deg,#fff,hsl(${ui.hsv[0]} 100% 50%))`; $('#hex', o).value = h; paint(); }
app.addEventListener('pointermove', (e) => {
  if (pts.has(e.pointerId)) pts.set(e.pointerId, [e.clientX, e.clientY]); if (!drag) return;
  if (drag.t === 'pinch' || drag.t === 'tpinch') {
    if (pts.size < 2) return; const [a, b] = [...pts.values()], k = app.getBoundingClientRect().width / app.offsetWidth, z = Math.hypot(a[0] - b[0], a[1] - b[1]) / drag.d, m = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
    if (drag.t === 'pinch') { const nz = clamp(drag.v.z * z, 0.4, 12); ui.view = { z: Math.abs(nz - 1) < 0.04 ? 1 : nz, x: drag.v.x * (nz / drag.v.z) + (m[0] - drag.m[0]) / k, y: drag.v.y * (nz / drag.v.z) + (m[1] - drag.m[1]) / k }; paint(); }
    else { ui.zoom = clamp(drag.z * z, minZoom() / 1.01, 40); drawWork(); }
    return;
  }
  if (e.pointerId !== drag.id) return; const el = drag.el.isConnected ? drag.el : null, k = drag.k; let x, y; if (el) [x, y] = loc(e, el); else { drag.cx ??= e.clientX; x = drag.lx + (e.clientX - drag.cx) / k; y = drag.y; } drag.lx = x; if (el) drag.cx = e.clientX;
  const dx = x - drag.x, dy = y - drag.y; if (!drag.moved && Math.hypot(dx, dy) < 5) return; const first = !drag.moved; drag.moved = true;
  switch (drag.t) {
    case 'ruler': seek(drag.f - dx / ui.zoom); break; case 'scrub': seek(((x - 14) / (drag.el.clientWidth - 28)) * (comp().dur - 1)); break; case 'time': if (ui.playing) play(false); seek(drag.f + Math.round(dx / 7)); break;
    case 'split': ui.split[ui.mode] = clamp((drag.s0 + (ui.mode === 'land' ? dx : dy)) / ui.free, 0.1, 0.9); layout(); paint(); drawRuler(); drawScrub(); drawGraph(); break;
    case 'dial': { if (first && drag.n) { ui.focus = drag.n; drag.v = getNum(drag.n); app.querySelectorAll('.vb[data-n]').forEach((b) => b.classList.toggle('fo', b === drag.el)); } const r = R[ui.focus]; if (first) begin(`Change ${r.label.toLowerCase()}`); putNum(ui.focus, drag.v + Math.round(-dx / 9 * 4) / 4 * r.step * ui.mul * -1); tick(); break; }
    case 'sv': case 'hue': colDrag(e); break;
    case 'graph': if (drag.h === undefined) { if (G?.k) { const a = G.k[0].t, b = G.k[G.k.length - 1].t; seek(a + ((x - G.X(a)) / (G.X(b) - G.X(a))) * (b - a)); } } else if (G?.seg) { const u = clamp((x - G.x0) / (G.x1 - G.x0), 0, 1), v = G.y(y), q = G.seg.e; q[drag.h * 2] = u; if (v !== null) q[drag.h * 2 + 1] = clamp(v, -1.5, 2.5); drawGraph(); paint(); } break;
    case 'hold': clearTimeout(drag.timer); drag = null; break;
    case 'order': { const c = comp(), row = document.elementFromPoint(e.clientX, e.clientY)?.closest('.tr:not(.sub)'), to = row && c.layers.findIndex((l) => l.id === +row.dataset.l), from = c.layers.findIndex((l) => l.id === drag.l); if (row && to >= 0 && to !== from) { c.layers.splice(to, 0, ...c.layers.splice(from, 1)); const own = [...app.querySelectorAll(`.tr[data-l="${drag.l}"]`)], near = [...app.querySelectorAll(`.tr[data-l="${row.dataset.l}"]`)]; if (to > from) own[0].before(...near); else own[own.length - 1].after(...near); paint(); } break; }
    case 'trk': dragTrack(dx, first); break;
    case 'stage': dragStage(x, y, dx, dy, first); break;
  }
});
function shift(l, d) { l.in += d; l.out += d; for (const p of [...Object.values(l.pr), ...l.fx.flatMap((q) => Object.values(q.p)), ...l.masks.flatMap((q) => Object.values(q.p))]) p.k.forEach((k) => (k.t += d)); }
function dragTrack(dx, first) {
  const c = comp(), l = drag.l, df = dx / ui.zoom;
  if (drag.key) { if (first) begin('Move keyframe'); const t = clamp(snapF(drag.was + df), 0, c.dur - 1); if (t !== drag.key.t && !drag.p.k.some((k) => k !== drag.key && k.t === t)) { drag.key.t = t; drag.p.k.sort((a, b) => a.t - b.t); ui.keys = [{ l: l.id, p: drag.path, t }]; } }
  else if (drag.g === 'move') { if (first) begin('Move layer'); const len = drag.io[1] - drag.io[0]; let t = snapF(drag.io[0] + df, l.id); const e = snapF(drag.io[1] + df, l.id); if (t === Math.round(drag.io[0] + df) && e !== Math.round(drag.io[1] + df)) t = e - len; const d = t - l.in; if (d) for (const q of ui.many?.has(l.id) ? c.layers.filter((k) => ui.many.has(k.id) && !k.lock) : [l]) shift(q, d); }
  else if (drag.g === 'in') { if (first) begin('Trim layer'); l.in = clamp(snapF(drag.io[0] + df, l.id), -c.dur * 4, l.out - 1); } else if (drag.g === 'out') { if (first) begin('Trim layer'); l.out = Math.max(l.in + 1, snapF(drag.io[1] + df, l.id)); }
  else { if (ui.playing) play(false); return seek(drag.f - df); }
  drawWork(); paint();
}
function dragStage(x, y, dx, dy, first) {
  if (drag.do) return drag.do(dx / stageRect().k, dy / stageRect().k, first);
  const l = sel(), c = comp(), r = stageRect();
  if (drag.g === 'view') { ui.view = { ...drag.v, x: drag.v.x + dx, y: drag.v.y + dy }; return paint(); }
  if (drag.g === 'none' || !l) return;
  if (drag.g === 'move') { if (first) begin('Move layer'); const up = l.parent ? matrix(lay(l.parent), c, ui.f) : new DOMMatrix(), i = up.inverse(), a = i.transformPoint({ x: 0, y: 0 }), b = i.transformPoint({ x: dx / r.k, y: dy / r.k }); let nx = drag.p0[0] + b.x - a.x, ny = drag.p0[1] + b.y - a.y; if (ui.snap && !l.parent) { if (Math.abs(nx - c.w / 2) * r.k < 7) nx = c.w / 2; if (Math.abs(ny - c.h / 2) * r.k < 7) ny = c.h / 2; } setVal(l.pr.pos, ui.f, [Math.round(nx * 10) / 10, Math.round(ny * 10) / 10]); }
  if (drag.g === 'scale') { if (first) begin('Scale layer'); const d0 = Math.hypot(drag.x - drag.o[0], drag.y - drag.o[1]) || 1, z = Math.max(0.01, Math.hypot(x - drag.o[0], y - drag.o[1]) / d0); setVal(l.pr.scale, ui.f, drag.s.map((v) => Math.round(v * z * 10) / 10)); }
  if (drag.g === 'rot') { if (first) begin('Rotate layer'); let a = drag.r + ((Math.atan2(y - drag.o[1], x - drag.o[0]) - Math.atan2(drag.y - drag.o[1], drag.x - drag.o[0])) * 180) / Math.PI; const n = Math.round(a / 45) * 45; if (ui.snap && Math.abs(a - n) < 3) a = n; setVal(l.pr.rot, ui.f, Math.round(a * 10) / 10); }
  tick();
}
function up(e) {
  pts.delete(e.pointerId); if (!drag) return; if (drag.t === 'pinch' || drag.t === 'tpinch') { if (!pts.size) { drag = null; hush = performance.now() + 250; } return; } if (e.pointerId !== drag.id) return;
  const d = drag; drag = null; clearTimeout(d.timer);
  if (d.t === 'order') { if (!d.moved && e.type !== 'pointercancel') { commit(); hush = performance.now() + 250; return A.manyon(d.l); } commit(); hush = performance.now() + 250; return draw(); }
  if (d.moved) { hush = performance.now() + 250; if (pending && ui.sheet !== 'color') { commit(); draw(); } else if (d.t === 'split' || d.t === 'dial') draw(); return; }
  if (e.type === 'pointercancel') { if (pending && ui.sheet !== 'color') commit(); return; }
  if (d.t === 'ruler') seek(ui.x0 + d.x / ui.zoom);
  else if (d.t === 'trk') { if (d.key) { ui.sel = d.l.id; ui.keys = [{ l: d.l.id, p: d.path, t: d.key.t }]; seek(d.key.t); draw(); } else if (ui.many) A.manytap(d.l.id); else { ui.keys = []; if (ui.sel !== d.l.id) { ui.sel = d.l.id; draw(); } else seek(ui.x0 + d.x / ui.zoom), draw(); } }
  else if (d.t === 'stage' && d.do) { if (pending) commit(); draw(); }
  else if (d.t === 'stage' && !ui.full) { if (d.g === 'view' || d.g === 'move') { const h = hitLayer(d.x, d.y), c = comp(); if (h && h.id !== ui.sel) ui.sel = h.id; else if (!h) { ui.sel = null; ui.panel = null; } else if (d.g === 'move' && performance.now() - (up.last || 0) < 320) { ui.panel = h.type === 'text' ? 'text' : h.type === 'shape' ? 'shape' : 'transform'; } up.last = performance.now(); ui.keys = []; void c; draw(); } else if (pending) commit(); }
  else if (d.t === 'stage') A.full();
  else if (d.t === 'graph') { if (d.h !== undefined) commit(); else if (G?.k) { const k = G.k.reduce((a, b) => (Math.abs(G.X(b.t) - d.x) < Math.abs(G.X(a.t) - d.x) ? b : a)); seek(k.t); drawWork(); } }
}
app.addEventListener('pointerup', up); app.addEventListener('pointercancel', up);
app.addEventListener('touchmove', (e) => { if (drag && drag.t === 'order') e.preventDefault(); }, { passive: false });
app.addEventListener('contextmenu', (e) => { if (!e.target.closest('input, textarea')) e.preventDefault(); });
app.addEventListener('wheel', (e) => { if (e.target.closest('.trk, .ruler') && (e.ctrlKey || e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY))) { e.preventDefault(); if (e.ctrlKey) A.zoom(e.deltaY < 0 ? 1.15 : 0.87); else seek(ui.f + (e.deltaX || e.deltaY) / ui.zoom); } else if (e.target.closest('.stage')) { e.preventDefault(); ui.view.z = clamp(ui.view.z * (e.deltaY < 0 ? 1.12 : 0.89), 0.4, 12); paint(); } else { const s = e.target.closest('.dk-s, .chips, .asp'); if (s && ui.mode !== 'land') s.scrollLeft += e.deltaY; } }, { passive: false });
document.addEventListener('keydown', (e) => { if (e.target.closest('input, textarea')) return; const m = e.ctrlKey || e.metaKey; if (e.key === ' ' && !e.target.closest('button')) { e.preventDefault(); play(); } else if (m && e.key.toLowerCase() === 'z') { e.preventDefault(); e.shiftKey ? A.redo() : A.undo(); } else if (e.key === 'ArrowLeft') A.step(-1); else if (e.key === 'ArrowRight') A.step(1); else if (e.key === 'Escape') { if (ui.sheet) A.closesheet(); else if (ui.page) A.editor(); else if (ui.panel) A.panel(''); } else if (e.key === 'Delete' && ui.sel) ui.keys.length ? A.delkeys() : A.del(); });

// ------------------------------------------------------------------ the desk around the phone
const DEV = { '360x640': 'Small phone', '390x844': 'Phone', '412x915': 'Large phone', '844x390': 'Sideways', '800x1100': 'Tablet' };
const JUMP = [['Home', () => A.home()], ['New project', () => A.page('newcomp')], ['Editor', () => { ui.sel = null; ui.panel = null; A.editor(); }], ['Add', () => { A.editor(); A.sheet('add'); }], ['Media', () => A.page('media')], ['Transform', () => tour('transform')], ['Keyframes', () => { A.editor(); const l = titleLayer(); ui.sel = l.id; ui.panel = null; ui.open = new Set([l.id]); draw(); }], ['Graph', () => tour('graph')], ['Effects', () => tour('effects')], ['Effect list', () => { tour('effects'); ui.cat = 'Blur & Sharpen'; A.fxbrowse(); }], ['Text', () => tour('text')], ['Masks', () => tour('mask')], ['Blend', () => tour('blend')], ['Colour', () => { tour('text'); A.color('own.fill'); }], ['Maps and charts', () => A.page('templates')], ['Map', () => demo('map')], ['Chart', () => demo('chart')], ['Camera', () => demo('camera')], ['Pen tool', () => demo('pen')], ['Many layers', () => { A.editor(); A.manyon(titleLayer().id); }], ['Expression', () => { tour('transform'); A.prop('rot'); }], ['Older versions', () => A.page('backups')], ['All tools', () => A.page('tools')], ['Export', () => A.page('export')], ['Update', () => { ui.up = 'found'; A.page('update'); }], ['Settings', () => A.page('settings')]];
const titleLayer = () => comp().layers.find((l) => l.type === 'text') || comp().layers[0];
function tour(p) { A.editor(); if (!comp().layers.length) return; ui.sel = titleLayer().id; ui.keys = []; ui.panel = p; ui.sub = null; if (p === 'graph') ui.gp = 'scale'; if (p === 'transform') ui.focus = 'pos.0'; draw(); }
function guide() {
  $('#guide').innerHTML = `<h1>Mobicraft</h1><p>Yeh chalne wala design hai. Phone ke andar tap, drag aur scrub karke dekhiye.</p><h2>Screen size</h2><div class="pick">${Object.entries(DEV).map(([k, n]) => `<button data-dev="${k}" aria-pressed="${ui.dev === k}">${n}</button>`).join('')}</div><h2>Black strip</h2><div class="pick">${[['gesture', 'Gesture line'], ['buttons', 'Three buttons']].map(([k, n]) => `<button data-a="nav|${k}" aria-pressed="${ui.nav === k}">${n}</button>`).join('')}</div><h2>Seedha kisi screen par jaaiye</h2><div class="pick">${JUMP.map(([n], i) => `<button data-j="${i}">${n}</button>`).join('')}</div>`;
}
$('#guide').addEventListener('click', (e) => { const d = e.target.closest('[data-dev]'), j = e.target.closest('[data-j]'); if (d) { ui.dev = d.dataset.dev; place(); guide(); } if (j) JUMP[+j.dataset.j][1](); });
function place() {
  const ph = $('#phone'), b = $('#bench'), [w, h] = ui.dev.split('x').map(Number), W = w + 18, Hh = h + 18; ph.style.width = W + 'px'; ph.style.height = Hh + 'px'; app.style.width = app.style.height = '100%';
  const k = Math.min(1, (b.clientWidth - 24) / W, (b.clientHeight - 24) / Hh); ph.style.transform = `scale(${k}) translate(-50%, -50%)`; layout(); fitTime(); draw();
}
const boot = () => { shell(); guide(); place(); new ResizeObserver(() => place()).observe($('#bench')); }; // called at the end of ui-more.js
document.fonts?.ready.then(() => { if ($('.stage', app)) { drawRuler(); paint(); } });
