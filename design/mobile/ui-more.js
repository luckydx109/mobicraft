'use strict';
/* The motion design tools: expressions and loops, motion paths, pen tool, camera, maps and charts,
   several layers at once, export options and older versions. Loaded after ui.js, which calls into the
   functions here; the last line starts the app. */

const chips = (list) => `<div class="chips">${list.join('')}</div>`, sec = (t) => `<div class="sec">${t}</div>`, note = (t) => `<p class="note">${t}</p>`;
const input = (at, label, v, o = '') => `<label class="in"><span>${label}</span><input class="field" data-i="${at}" value="${esc(v)}" aria-label="${label}" ${o}></label>`;
const area = (at, label, v, rows = 3, o = '') => `<div class="pad"><textarea class="field" data-i="${at}" rows="${rows}" aria-label="${label}" ${o}>${esc(v)}</textarea></div>`;

// ------------------------------------------------------------------ typed fields
document.addEventListener('input', (e) => {
  const at = e.target.dataset.i; if (!at) return; const v = e.target.value, l = sel(), [a, b] = at.split('.');
  if (a === 'own') { begin('Edit ' + (b === 'data' ? 'chart' : 'layer')); l[b] = v; paint(); }
  else if (a === 'expr') { begin('Edit expression'); const p = propAt(ui.prop).p; p.expr = v.trim() || null; paint(); }
  else if (a === 'q') { ui.mapq = v; $('#mapl', app).innerHTML = places(); }
  else if (+v > 0) { ui[a][b] = clamp(Math.round(+v * 100) / 100, 1, b === 'fps' ? 120 : 8192); if (a === 'ex' && b !== 'fps') ui.ex.res = 0; }
});
document.addEventListener('focusout', (e) => { if (e.target.dataset?.i && pending && ui.sheet !== 'color') { commit(); drawTop(); } });

// ------------------------------------------------------------------ property: loop, expression, link
const LOOPS = [['', 'Off'], ['loopOut("cycle")', 'Repeat'], ['loopOut("pingpong")', 'Back and forth'], ['loopOut("continue")', 'Keep going'], ['wiggle(2, 30)', 'Wiggle'], ['time * 90', 'Spin with time']];
SHEETS.prop = () => {
  const q = propAt(ui.prop), p = q?.p; if (!p) return ['Property', '<p class="empty">Nothing is selected.</p>'];
  const from = p.link && lay(p.link.l);
  return [NAMES[ui.prop.split('.')[0]] || R[ui.prop]?.label || 'Property', chips([chip(`key|${ui.prop}`, p.k.some((k) => k.t === ui.f) ? 'Remove keyframe' : 'Keyframe here'), chip('propreset', 'Reset', undefined, 'reset')]) + sec('Loop and automatic motion') + chips(LOOPS.map(([x, n]) => chip(`loop|${x}`, n, (p.expr || '') === x))) + (/loopOut/.test(p.expr || '') && p.k.length < 2 ? note('A loop needs two keyframes to repeat.') : '')
    + sec('Expression') + area('expr', 'Expression', p.expr || '', 2, 'spellcheck="false" autocapitalize="off" style="font-family:var(--mono)" placeholder="wiggle(2, 30)"') + sec('Follow another layer') + (from ? line('unlink', 'link', `${from.name}: ${NAMES[p.link.p.split('.')[0]] || 'Slider'}`, 'Tap to stop following', ic('close')) : line('sheet|link', 'link', 'Pick a value to follow', 'A slider on a null can drive many layers', ic('fwd')))];
};
SHEETS.link = () => ['Follow which value?', comp().layers.filter((l) => l.id !== ui.sel && l.type !== 'audio').flatMap((l) => [...l.fx.filter((e) => e.name === 'Slider Control').map((e) => [`fx.${e.id}.v`, 'Slider']), ...(l.type === 'adjust' ? [] : [['pos', 'Position'], ['scale', 'Scale'], ['rot', 'Rotation'], ['op', 'Opacity']])].map(([p, n]) => line(`linkto|${l.id}|${p}`, TYPES[l.type].icon, `${l.name}: ${n}`))).join('') || '<p class="empty">There is no other layer to follow.</p>'];

// ------------------------------------------------------------------ transform, text, shape: the extra parts
function pathTools(l) {
  const n = l.pr.pos.k.length;
  return sec('Motion path') + (n > 1 ? chips([chip('straight', 'Straighten path', undefined, 'path'), chip('orient', 'Turn along path', l.orient)]) + note('In the preview, drag a point to move it, or the dot between two points to curve the path.') : note('Set two position keyframes and the path appears in the preview, ready to bend.'));
}
function textMore(l) {
  const shapes = comp().layers.filter((q) => q.type === 'shape');
  return toggle('sw|counter', 'Count a number', l.counter, 'For statistics, years and money') + (l.counter ? row('num', 'Number', { step: 1, min: -1e9, max: 1e9 }) + `<div class="two">${input('own.prefix', 'Before', l.prefix)}${input('own.suffix', 'After', l.suffix)}</div>` + chips([chip('countup', 'Count up from zero', undefined, 'plus')]) : '')
    + sec('Follow a path') + chips([chip('textpath|0', 'None', !l.path), ...shapes.map((q) => chip(`textpath|${q.id}`, q.name, l.path === q.id))]) + (l.path ? row('along', 'Path offset', { step: 0.5, unit: '%' }) : '')
    + sec('Animate by') + chips([['char', 'Letters'], ['word', 'Words'], ['line', 'Lines']].map(([k, n]) => chip(`own|unit|${k}`, n, l.unit === k)));
}
const shapeFill = (l) => chips([['solid', 'Solid'], ['linear', 'Linear gradient'], ['radial', 'Radial gradient']].map(([k, n]) => chip(`own|paint|${k}`, n, l.paint === k))) + swatch('own.fill', l.paint === 'solid' ? 'Fill colour' : 'First colour', l.fill) + (l.paint === 'solid' ? '' : swatch('own.fill2', 'Second colour', l.fill2)) + (l.paint === 'linear' ? row('gang', 'Gradient angle', { step: 1, unit: '°' }) : '');
const shapeMore = (l) => sec('Morph into, over one second') + chips([['rect', 'Square'], ['ellipse', 'Circle'], ['star', 'Star'], ['polygon', 'Pentagon']].map(([k, n]) => chip(`morph|${k}`, n))) + chips([chip('pathkey|path', 'Keyframe the path', undefined, 'path')])
  + sec('Repeater') + row('rep', 'Copies', { min: 1, max: 60, step: 0.25 }) + row('repx.0', 'Offset', { pair: 'repx.1' }) + row('repr', 'Turn', { step: 0.5, unit: '°' }) + row('reps', 'Scale', { min: 1, max: 200, step: 0.5, unit: '%' });
const layerMarks = () => comp().layers.flatMap((l) => l.marks.map((m, i) => `<div class="fx-h"><button class="row-b" style="border:0;flex:1" data-a="goto|${l.in + m.t}">${ic(TYPES[l.type].icon)}<span>${esc(m.name)}<small>${esc(l.name)}, ${tc(l.in + m.t)}</small></span></button>${ib(`layermarkdel|${l.id}|${i}`, 'trash', 'Delete marker')}</div>`)).join('');

// ------------------------------------------------------------------ camera
const LENS = [[15, 42], [24, 67], [35, 97], [50, 139], [80, 222]];
PANELS.camera = (l) => ({
  title: 'Camera', dial: 1, body: sec('Drag in the preview to') + chips([['pan', 'Pan'], ['orbit', 'Orbit'], ['dolly', 'Dolly'], ['roll', 'Roll']].map(([k, n]) => chip(`cammode|${k}`, n, ui.camMode === k))) + row('pos.0', 'Position', { pair: 'pos.1' }) + row('z', 'Distance in', { step: 5, min: -8000, max: 1800 }) + row('oy', 'Orbit around', { step: 0.5, unit: '°', min: -85, max: 85 }) + row('ox', 'Orbit up', { step: 0.5, unit: '°', min: -85, max: 85 }) + row('rot', 'Roll', { step: 0.5, unit: '°' }) + row('zoom', 'Zoom', { min: 5, max: 1000, step: 0.5, unit: '%' })
    + sec('Lens') + chips(LENS.map(([mm]) => chip(`lens|${mm}`, mm + ' mm', l.lens === mm))) + toggle('sw|dof', 'Depth of field', l.dof, 'Blurs what is far from the focus') + (l.dof ? row('focus', 'Focus depth', { step: 5 }) + row('blur', 'Blur level', { min: 0, max: 200, step: 0.5 }) + chips([chip('sheet|focuson', 'Focus on a layer', undefined, 'search')]) : '')
    + sec('Set up') + chips([chip('camnull', 'Move with a null', undefined, 'nul'), chip('all3d', 'Make every layer 3D', undefined, 'cube'), chip('spread', 'Spread layers in depth', undefined, 'layers')]) + note('The camera moves 3D layers. Layers with different Z positions slide past each other, which gives 2.5D depth.'),
});
SHEETS.focuson = () => ['Focus on', comp().layers.filter((l) => l.d3).map((l) => line(`focuson|${l.id}`, TYPES[l.type].icon, l.name)).join('') || '<p class="empty">No layer is 3D yet. Use Make every layer 3D first.</p>'];
function cameraDown() {
  const l = sel(); if (!l || l.type !== 'camera' || ui.panel !== 'camera' || l.lock || ui.full) return false;
  const p = l.pr, was = { pos: [...val(p.pos, ui.f)], z: val(p.z, ui.f), ox: val(p.ox, ui.f), oy: val(p.oy, ui.f), rot: val(p.rot, ui.f) }, r1 = (n) => Math.round(n * 10) / 10;
  drag.do = (dx, dy, first) => {
    if (first) begin('Move camera'); if (ui.camMode === 'pan') setVal(p.pos, ui.f, [r1(was.pos[0] - dx), r1(was.pos[1] - dy)]);
    if (ui.camMode === 'orbit') { setVal(p.oy, ui.f, clamp(r1(was.oy - dx * 0.08), -85, 85)); setVal(p.ox, ui.f, clamp(r1(was.ox + dy * 0.08), -85, 85)); }
    if (ui.camMode === 'dolly') setVal(p.z, ui.f, clamp(r1(was.z - dy * 2), -8000, 1800)); if (ui.camMode === 'roll') setVal(p.rot, ui.f, r1(was.rot + dx * 0.15)); tick();
  };
  return true;
}

// ------------------------------------------------------------------ motion path in the preview
const upMatrix = (l) => (l.parent ? matrix(lay(l.parent), comp(), ui.f) : new DOMMatrix());
function pathPoints(l, r) { const m = new DOMMatrix([r.k, 0, 0, r.k, r.x, r.y]).multiply(upMatrix(l)); return (v) => { const q = m.transformPoint({ x: v[0], y: v[1] }); return [q.x, q.y]; }; }
const hasPath = (l) => l && !l.lock && !l.d3 && !['camera', 'audio', 'light'].includes(l.type) && l.pr.pos.k.length > 1;
function pathOverlay(x, r, l) {
  if (!hasPath(l)) return; const at = pathPoints(l, r), k = l.pr.pos.k; x.strokeStyle = '#8db4e0'; x.lineWidth = 2; x.setLineDash([5, 5]); x.beginPath();
  for (let i = 0; i <= 60; i++) x[i ? 'lineTo' : 'moveTo'](...at(keyed(l.pr.pos, k[0].t + ((k[k.length - 1].t - k[0].t) * i) / 60))); x.stroke(); x.setLineDash([]);
  k.forEach((a, i) => { const p = at(a.v); x.fillStyle = a.t === ui.f ? '#ff8d63' : '#8db4e0'; x.fillRect(p[0] - 5, p[1] - 5, 10, 10); if (k[i + 1]) { const q = at(bendPoint(a, k[i + 1])); x.fillStyle = '#1e2022'; x.strokeStyle = '#8db4e0'; x.beginPath(); x.arc(...q, 5.5, 0, 7); x.fill(); x.stroke(); } });
}
const bendPoint = (a, b) => [0, 1].map((j) => (a.v[j] + b.v[j]) / 2 + (a.bend ? a.bend[j] : 0));
function pathDown() {
  const l = sel(); if (!ui.mpath || ui.full || !hasPath(l) || ui.panel !== 'transform') return false; const at = pathPoints(l, stageRect()), k = l.pr.pos.k, inv = upMatrix(l).inverse();
  const local = (dx, dy) => [inv.a * dx + inv.c * dy, inv.b * dx + inv.d * dy].map((n) => Math.round(n));
  const far = (p) => Math.hypot(p[0] - drag.x, p[1] - drag.y), spots = [...k.filter((a) => a.t !== ui.f).map((a) => ({ key: a, d: far(at(a.v)) })), ...k.slice(0, -1).map((a, i) => ({ mid: a, d: far(at(bendPoint(a, k[i + 1]))) }))].sort((a, b) => a.d - b.d);
  const { key, mid } = spots[0].d < 22 ? spots[0] : {};
  if (!key && !mid) return false; const was = [...(key ? key.v : mid.bend || [0, 0])];
  drag.do = (dx, dy, first) => { if (first) begin('Bend motion path'); const d = local(dx, dy), v = [was[0] + d[0], was[1] + d[1]]; if (key) key.v = v; else mid.bend = v; paint(); };
  return true;
}

// ------------------------------------------------------------------ pen tool
function penTarget() { const l = ui.pen && lay(ui.pen.l); if (!l) return null; if (!ui.pen.m) return l.shape === 'path' ? { l, p: l.pr.path, shut: l.closed } : null; const m = l.masks.find((q) => q.id === ui.pen.m); return m ? { l, m, p: m.p.path, shut: true } : null; }
function penMatrix(t, r) { const m = new DOMMatrix([r.k, 0, 0, r.k, r.x, r.y]).multiply(matrix(t.l, comp(), ui.f)); if (t.m) m.translateSelf(val(t.m.p.x, ui.f), val(t.m.p.y, ui.f)); return m; }
function penOverlay(x, r) {
  const t = penTarget(); if (!t) return; const m = penMatrix(t, r), q = val(t.p, ui.f), at = (a, b) => { const z = m.transformPoint({ x: a, y: b }); return [z.x, z.y]; };
  x.save(); x.transform(m.a, m.b, m.c, m.d, m.e, m.f); x.beginPath(); trace(x, q, t.shut); x.restore(); x.strokeStyle = '#ff8d63'; x.lineWidth = 2; x.stroke();
  q.forEach((a, i) => { const p = at(a[0], a[1]), on = i === ui.pen.at; if (on && (a[2] || a[3])) for (const s of [1, -1]) { const h = at(a[0] + a[2] * s, a[1] + a[3] * s); x.strokeStyle = '#ff8d63'; x.lineWidth = 1.5; x.beginPath(); x.moveTo(...p); x.lineTo(...h); x.stroke(); x.fillStyle = '#ff8d63'; x.beginPath(); x.arc(...h, 6, 0, 7); x.fill(); } x.fillStyle = on ? '#ff8d63' : '#f2f0ec'; x.strokeStyle = '#1b1b1c'; x.fillRect(p[0] - 6, p[1] - 6, 12, 12); x.strokeRect(p[0] - 6, p[1] - 6, 12, 12); });
}
function penDown() {
  const t = penTarget(); if (!t || ui.full) return false; const r = stageRect(), m = penMatrix(t, r), inv = m.inverse(), s = 1 / Math.max(0.01, Math.hypot(inv.a, inv.b)), here = inv.transformPoint({ x: drag.x, y: drag.y }), q = copy(val(t.p, ui.f)), dist = (a, b) => Math.hypot(a - here.x, b - here.y) * s, put = (v) => setVal(t.p, ui.f, v.map((a) => a.map((n) => Math.round(n)))), at = ui.pen.at;
  const vec = (dx, dy) => { const k = inv.a * r.k, c = inv.c * r.k, b = inv.b * r.k, d = inv.d * r.k; return [k * dx + c * dy, b * dx + d * dy]; };
  const h = q[at] && (q[at][2] || q[at][3]) ? [1, -1].find((n) => dist(q[at][0] + q[at][2] * n, q[at][1] + q[at][3] * n) < 20) : 0;
  if (h) { const o = [...q[at]]; drag.do = (dx, dy, first) => { if (first) begin('Bend path'); const d = vec(dx, dy); q[at] = [o[0], o[1], o[2] + d[0] * h, o[3] + d[1] * h]; put(q); paint(); }; return true; }
  const i = q.findIndex((a) => dist(a[0], a[1]) < 22);
  if (i >= 0) { ui.pen.at = i; const o = [...q[i]]; drag.do = (dx, dy, first) => { if (first) begin('Move point'); const d = vec(dx, dy); q[i] = [o[0] + d[0], o[1] + d[1], o[2], o[3]]; put(q); paint(); }; paint(); return true; }
  begin('Add point'); q.push([here.x, here.y, 0, 0]); ui.pen.at = q.length - 1; put(q); paint();
  drag.do = (dx, dy) => { const d = vec(dx, dy); q[q.length - 1] = [here.x, here.y, d[0], d[1]]; put(q); paint(); };
  return true;
}
function penDock() {
  const t = penTarget(); if (!t) return null; const n = val(t.p, ui.f).length;
  return [['pd', 'Done', 'check', 'pendone'], '-', ...(t.m ? [] : [['pc', t.shut ? 'Open' : 'Close', 'shape', 'penclose']]), ['ps', 'Curve', 'ease', 'pensmooth'], ['px', 'Delete', 'trash', 'pendel'], ['pk', 'Keyframe', 'path', `pathkey|${t.m ? `mask.${t.m.id}.path` : 'path'}`], ['pn', `${n} point${n === 1 ? '' : 's'}`, 'pen', 'penhelp']];
}

// ------------------------------------------------------------------ several layers at once
const MANY = [['mg', 'Group', 'comp', 'group'], ['mn', 'Null', 'nul', 'null'], ['ms', 'Stagger', 'stagger', 'stagger'], ['mc', 'Copy', 'copy', 'copy'], ['mu', 'Duplicate', 'copy', 'dup'], ['mv', 'Hide', 'eye', 'eye'], ['ml', 'Lock', 'lock', 'lock'], ['m3', '3D', 'cube', 'd3'], ['md', 'Delete', 'trash', 'del']];
const manyDock = () => (ui.many ? [['mx', `Done (${ui.many.size})`, 'check', 'manyoff'], ['ma', 'All', 'layers', 'manyall'], '-', ...MANY.map(([k, n, i, a]) => [k, n, i, `many|${a}`])] : null);
const chosen = () => comp().layers.filter((l) => ui.many?.has(l.id));

// ------------------------------------------------------------------ maps and charts
const places = () => { const q = (ui.mapq || '').toLowerCase(), l = sel(), list = q ? WORLD.filter((c) => c[0].toLowerCase().includes(q)) : WORLD.filter((c) => ['India', 'United States of America', 'United Kingdom', 'Japan', 'Brazil', 'Egypt', 'Australia', 'France', ...l.hi].includes(c[0])); return list.slice(0, 14).map(([n]) => `<div class="fx-h"><b style="padding-left:14px">${esc(n)}</b>${ib(`mapdo|fly|${n}`, 'search', `Fly to ${esc(n)}`)}${ib(`mapdo|hi|${n}`, 'color', `Highlight ${esc(n)}`, { on: l.hi.includes(n) })}${ib(`mapdo|pin|${n}`, 'marker', `Pin on ${esc(n)}`, { on: l.pins.includes(n) })}</div>`).join('') || '<p class="empty">No country has that name.</p>'; };
PANELS.map = (l) => ({
  title: 'Map', dial: 1, body: `<div class="pad"><input class="field" type="search" data-i="q" value="${esc(ui.mapq || '')}" placeholder="Search ${WORLD.length} countries" aria-label="Search countries"></div><div id="mapl">${places()}</div>` + sec('Route') + `<div class="two">${input('own.from', 'From', l.from)}${input('own.to', 'To', l.to)}</div>` + chips([chip('mapdo|draw', 'Draw the route from here', undefined, 'path')]) + row('route', 'Route drawn', { min: 0, max: 100, step: 0.5, unit: '%' }) + sec('View') + row('at.0', 'Centre', { pair: 'at.1', step: 0.5, min: -180, max: 180, unit: '°' }) + row('mz', 'Zoom', { min: 0.5, max: 40, step: 0.05 }) + toggle('sw|names', 'Show place names', l.names) + swatch('own.fill', 'Sea', l.fill) + swatch('own.fill2', 'Land', l.fill2) + swatch('own.stroke', 'Highlight', l.stroke) + note('Outlines are Natural Earth, 1:110m. Disputed borders are drawn as that source draws them, so check them for your country before publishing.'),
});
PANELS.chart = (l) => ({
  title: 'Chart', dial: 1, body: chips([['bar', 'Bars'], ['line', 'Line'], ['pie', 'Pie']].map(([k, n]) => chip(`own|kind|${k}`, n, l.kind === k))) + sec('Your data, one per line: name, number') + area('own.data', 'Chart data', l.data, 4, 'spellcheck="false" style="font-family:var(--mono)"') + chips([chip('growin', 'Build up from here', undefined, 'chart')]) + row('grow', 'Built up', { min: 0, max: 100, step: 0.5, unit: '%' }) + row('w', 'Size', { pair: 'h', min: 80, max: 8000 }) + toggle('sw|numbers', 'Show numbers', l.numbers) + swatch('own.fill', 'First colour', l.fill) + swatch('own.fill2', 'Last colour', l.fill2) + swatch('own.stroke', 'Text and lines', l.stroke),
});

/** Ready-made scenes. Each returns its layers, top first; every part stays an ordinary, editable layer. */
const txt = (c, s, x, y, size, o = {}) => layer('text', s.split('\n')[0], c, { text: s, weight: 800, ...o, pr: { pos: prop([x, y]), size: prop(size), ...(o.pr || {}) } });
const box = (c, n, x, y, w, h, fill, o = {}) => layer('shape', n, c, { fill, ...o, pr: { pos: prop([x, y]), w: prop(w), h: prop(h), ...(o.pr || {}) } });
const grow = (from, to, a, b) => prop(to, [key(a, from, EASE.soft), key(b, to)]);
const SCENES = [
  ['Maps', 'World map', (c) => [layer('map', 'World map', c, { hi: ['India'], pr: { mz: prop(1.1) } })]],
  ['Maps', 'Fly to a country', (c) => { const w = whereIs('India'); return [layer('map', 'Map', c, { hi: ['India'], pr: { at: grow([10, 22], w.at, 10, 60), mz: grow(1, w.mz * 0.8, 10, 60) } })]; }],
  ['Maps', 'Route', (c) => [layer('map', 'Route map', c, { from: 'India', to: 'United Kingdom', pr: { at: prop([38, 36]), mz: prop(2.6), route: grow(0, 100, 6, 70) } })]],
  ['Maps', 'Location pin', (c) => [layer('map', 'Pin map', c, { pins: ['Japan'], hi: ['Japan'], pr: { at: prop([137, 37]), mz: prop(6) } })]],
  ['Charts', 'Bar chart', (c) => [layer('chart', 'Bar chart', c, { pr: { grow: grow(0, 100, 0, 45) } })]],
  ['Charts', 'Line graph', (c) => [layer('chart', 'Line graph', c, { kind: 'line', data: '2019, 24\n2020, 18\n2021, 39\n2022, 52\n2023, 71', pr: { grow: grow(0, 100, 0, 60) } })]],
  ['Charts', 'Pie chart', (c) => [layer('chart', 'Pie chart', c, { kind: 'pie', data: 'Food, 45\nRent, 30\nTravel, 15\nOther, 10', pr: { grow: grow(0, 100, 0, 45) } })]],
  ['Charts', 'Counter', (c) => [txt(c, '0', c.w / 2, c.h / 2, c.w * 0.17, { counter: true, prefix: '₹', suffix: ' Cr', pr: { num: grow(0, 12500, 0, 60) } })]],
  ['Story', 'Date timeline', (c) => { const u = c.w / 1080, y = c.h / 2; return [...['1947', '1969', '1991', '2024'].flatMap((d, i) => { const x = c.w * (0.14 + i * 0.24), t = 8 + i * 14, op = () => grow(0, 100, t, t + 10); return [txt(c, d, x, y - 80 * u, 72 * u, { pr: { op: op() } }), box(c, `Dot ${d}`, x, y, 34 * u, 34 * u, '#f0a36a', { shape: 'ellipse', pr: { op: op() } })]; }), box(c, 'Line', c.w / 2, y, c.w, 6 * u, '#8b8e92', { pr: { w: grow(0, c.w, 0, 60) } })]; }, 1],
  ['Story', 'Newspaper', (c) => { const u = c.w / 1080, x = c.w / 2, y = c.h / 2, f = { font: 'Playfair Display', weight: 700, fill: '#1c1a17' }; const n = layer('null', 'Move the page', c, { pr: { pos: prop([x, y]), rot: grow(-14, -3, 0, 24), scale: grow([40, 40], [100, 100], 0, 24) } }), L = [txt(c, 'THE DAILY NEWS', 0, -400 * u, 88 * u, f), box(c, 'Rule', 0, -330 * u, 800 * u, 5 * u, '#1c1a17'), txt(c, 'City wakes to\na new skyline', 0, -190 * u, 104 * u, f), box(c, 'Marker', 0, -138 * u, 640 * u, 92 * u, '#e8c14a', { blend: 'Multiply', pr: { w: grow(0, 640 * u, 34, 56) } }), layer('image', 'Photo', c, { asset: 'a3', pr: { pos: prop([0, 200 * u]), scale: prop([72, 72].map((v) => (v * 800 * u) / Math.max(c.w, (c.h * 1600) / 1200))) }, fx: [makeFx('Tint')] }), box(c, 'Paper', 0, 40 * u, 900 * u, 1080 * u, '#e9e2d0')]; L.forEach((l) => (l.parent = n.id)); return [n, ...L, layer('solid', 'Desk', c, { fill: '#3a2f28' })]; }, 1],
  ['Story', 'Photo with depth', (c) => { const k = layer('camera', 'Camera', c, { dof: true, pr: { pos: grow([c.w * 0.42, c.h / 2], [c.w * 0.58, c.h / 2], 0, c.dur - 1), z: grow(-200, 250, 0, c.dur - 1), blur: prop(14) } }); const u = c.w / 1080; return [k, box(c, 'Front frame', c.w / 2, c.h / 2, c.w * 0.86, c.h * 0.8, '#000000', { d3: true, noFill: true, stroke: '#f2f0ec', pr: { z: prop(-420), sw_: prop(10 * u) } }), txt(c, 'DUNES', c.w / 2, c.h * 0.4, 230 * u, { d3: true, pr: { z: prop(-60) } }), layer('image', 'Photo', c, { asset: 'a3', d3: true, pr: { z: prop(600), scale: prop([150, 150]) } })]; }, 1],
  ['Story', 'Image reveal', (c) => { const l = layer('image', 'Reveal', c, { asset: 'a3' }); l.masks = [{ id: uid++, shape: 'rect', on: true, inv: false, mode: 'Add', p: { x: prop(0), y: prop(0), w: grow(0, c.w * 1.1, 0, 36), h: prop(c.h * 0.7), feather: prop(30), exp: prop(0), op: prop(100), path: prop([]) } }]; return [l]; }],
  ['Story', 'Name title', (c) => { const u = c.w / 1080, y = c.h * 0.78; return [txt(c, 'Asha Verma', c.w * 0.4, y - 26 * u, 78 * u, { pr: { reveal: grow(0, 100, 8, 30) } }), txt(c, 'Historian', c.w * 0.4, y + 48 * u, 44 * u, { weight: 500, fill: '#f0a36a', pr: { reveal: grow(0, 100, 16, 36) } }), box(c, 'Bar', c.w * 0.4, y, 640 * u, 200 * u, '#101113', { pr: { w: grow(0, 640 * u, 0, 18), op: prop(85) } })]; }, 1],
  ['Screens', 'HUD', (c) => { const u = c.w / 1080, x = c.w / 2, y = c.h / 2, ring = (d, w, a, b, t) => box(c, `Ring ${d}`, x, y, d * u, d * u, '#000000', { shape: 'ellipse', noFill: true, stroke: '#73d0d8', pr: { sw_: prop(w * u), trim0: prop(a), trim1: grow(a, b, t, t + 24), rot: prop(0, [key(0, 0, EASE.linear), key(c.dur - 1, t % 2 ? -160 : 200, EASE.linear)]) } }); return [txt(c, '0', x, y, 120 * u, { counter: true, suffix: '%', fill: '#d8f3f4', font: 'JetBrains Mono', weight: 500, pr: { num: grow(0, 87, 6, 50) } }), ring(420, 6, 0, 92, 4), ring(520, 22, 10, 62, 9), ring(640, 3, 0, 80, 12), box(c, 'Ticks', x, y - 380 * u, 6 * u, 34 * u, '#73d0d8', { pr: { rep: prop(1), op: prop(80) } })]; }, 1],
  ['Screens', 'Diagram label', (c) => { const u = c.w / 1080, x = c.w / 2, y = c.h / 2; return [txt(c, 'Main engine', x + 150 * u, y - 235 * u, 62 * u, { pr: { reveal: grow(0, 100, 20, 40) } }), box(c, 'Leader', x, y, 10, 10, '#000000', { shape: 'path', noFill: true, stroke: '#f0a36a', pr: { path: prop([[-160, 120, 0, 0], [0, -180, 0, 0], [330, -180, 0, 0]].map((p) => p.map((n) => n * u))), sw_: prop(6 * u), trim1: grow(0, 100, 4, 26) } }), box(c, 'Spot', x - 160 * u, y + 120 * u, 40 * u, 40 * u, '#f0a36a', { shape: 'ellipse', pr: { scale: grow([0, 0], [100, 100], 0, 10) } })]; }, 1],
];
PAGES.templates = () => `${pageHead('Maps and charts')}<div class="chips" style="background:var(--pane)">${['All', ...new Set(SCENES.map((s) => s[0]))].map((k) => chip(`scenes|${k}`, k, (ui.scenes || 'All') === k)).join('')}</div><div class="pg-b"><div class="wide"><div class="projs" style="padding-top:12px">${SCENES.map((s, i) => [s, i]).filter(([s]) => !ui.scenes || ui.scenes === 'All' || s[0] === ui.scenes).map(([s, i]) => `<div class="pj"><button data-a="scene|${i}"><canvas data-s="${i}"></canvas><b>${s[1]}</b><small>${s[0]}</small></button></div>`).join('')}</div>${note('A scene lands at the playhead and stays editable: open its panel to change places, numbers and colours.')}</div></div>`;
const sceneArt = {};
function drawScenes() {
  $('#over', app).querySelectorAll('canvas[data-s]').forEach((cv) => {
    const i = +cv.dataset.s; if (!sceneArt[i]) { const c = newComp('scene', 540, 540, 30, 4, '#1a1d20'); c.layers = SCENES[i][2](c); const was = [P.comps, P.active]; P.comps = [...was[0], c]; P.active = c.id; const t = off(300, 300); render(t, c, 84, 300 / 540); sceneArt[i] = canvas(300, 300); sceneArt[i].getContext('2d').drawImage(t.canvas, 0, 0); done(t); [P.comps, P.active] = was; }
    cv.width = cv.height = 300; cv.style.aspectRatio = '1'; cv.getContext('2d').drawImage(sceneArt[i], 0, 0);
  });
}
const overWas = drawOver; drawOver = function () { overWas(); drawScenes(); }; // thumbnails after the page is in place

// ------------------------------------------------------------------ export, older versions, missing files
const custom = (at, n) => `<div class="two">${input(`${at}.w`, 'Width', n.w || '', 'type="number" inputmode="numeric" min="16" max="8192"')}${input(`${at}.h`, 'Height', n.h || '', 'type="number" inputmode="numeric" min="16" max="8192"')}${input(`${at}.fps`, 'Frames a second', n.fps, 'type="number" inputmode="decimal" min="1" max="120"')}</div>`;
const FORMATS = [['MP4 (H.264)', 'Phones, YouTube, Instagram'], ['MOV (ProRes)', 'Editing on a computer', 'alpha'], ['GIF', 'Short loops', 'alpha'], ['PNG sequence', 'One picture a frame', 'alpha'], ['EXR sequence', 'Compositing on a computer', 'alpha'], ['WAV audio', 'Sound only']];
function exportPage(e, c) {
  const f = FORMATS.find((q) => q[0] === e.fmt) || FORMATS[0], k = e.res ? e.res / Math.min(c.w, c.h) : 1, w = e.res ? Math.round((c.w * k) / 2) * 2 : e.w || c.w, h = e.res ? Math.round((c.h * k) / 2) * 2 : e.h || c.h, wav = e.fmt === 'WAV audio', mb = Math.max(1, Math.round(((w * h * e.fps * { High: 0.12, Medium: 0.07, Small: 0.035 }[e.q]) / 8e6) * (c.dur / c.fps)));
  const pic = sec('Resolution') + chips([480, 720, 1080, 1440, 2160].map((r) => chip(`ex|res|${r}`, { 1440: '2K', 2160: '4K' }[r] || r + 'p', e.res === r))) + sec('Frame rate') + chips([24, 25, 30, 50, 60].map((r) => chip(`ex|fps|${r}`, r + ' fps', e.fps === r))) + sec('Or type your own') + custom('ex', { w, h, fps: e.fps }) + (f[2] ? toggle('exsw|alpha', 'Transparent background', e.alpha !== false && f[2], 'Leaves out the composition colour') : '') + (e.fmt.startsWith('MP4') ? sec('Quality') + chips(['High', 'Medium', 'Small'].map((r) => chip(`ex|q|${r}`, r, e.q === r))) : '') + (/MP4|MOV/.test(e.fmt) ? toggle('exsw|sound', 'Include sound', e.sound !== false) : '');
  return `${pageHead('Export')}<div class="pg-b"><div class="wide"><canvas class="big" id="exc" style="max-height:24vh"></canvas><div class="sec">Format</div>${chips(FORMATS.map(([n]) => chip(`ex|fmt|${n}`, n, e.fmt === n)))}${note(f[1])}${wav ? '' : pic}${toggle('exsw|back', 'Keep exporting when I leave the app', e.back !== false, 'Shows progress in the notification bar')}<p class="note">${wav ? tc(c.dur) : `${w} × ${h}, ${tc(c.dur)}`}${e.fmt.startsWith('MP4') ? `, about ${mb} MB` : ''}</p></div></div><div class="pg-f"><button class="btn pri" data-a="exgo">Start export</button></div>`;
}
const VERSIONS = [['Just now', 'Saved by itself'], ['5 minutes ago', 'Saved by itself'], ['Before the last export', 'Kept until you delete it'], ['Yesterday', 'Last version of the day']];
PAGES.backups = () => `${pageHead('Older versions', ui.from === 'home' ? 'home' : 'editor')}<div class="pg-b"><div class="wide"><p class="note">The app saves while you work. After a crash or a flat battery it opens the newest version by itself. Opening an old one never deletes the current one.</p>${VERSIONS.map(([a, b]) => line('eng|file.recoveryInfo', 'history', a, b, ic('fwd'))).join('')}${sec('Take it with you')}${line('eng|file.collectFiles', 'share', 'Send to a computer', 'The project and its media in one file, for EffectCraft on PC')}${line('eng|file.saveCopy', 'copy', 'Save a copy on this phone')}</div></div>`;
SHEETS.missing = () => ['Missing files', `<p class="empty">Every file in this project was found.</p>${note('When a photo, video or font has moved, it is listed here. Pick it once and every layer that uses it is repaired.')}<div class="pad"><button class="btn" style="width:100%" data-a="device">${ic('folder')}Look in a folder</button></div>`];

// ------------------------------------------------------------------ actions
const inserted = (list) => list.forEach((l) => { l.in += ui.f; l.out = Math.min(comp().dur, l.out + ui.f); shift(l, 0); if (ui.f) for (const p of Object.values(l.pr)) p.k.forEach((k) => (k.t += ui.f)); });
Object.assign(A, {
  prop(p) { if (!sel()) return; ui.prop = p; ui.focus = p in R ? p : ui.focus; ui.sheet = 'prop'; draw(); },
  loop(x) { act('Change expression', () => { propAt(ui.prop).p.expr = x || null; }, false); }, propreset() { act('Reset property', () => { const p = propAt(ui.prop).p; Object.assign(p, { v: copy(val({ v: p.v, k: p.k }, ui.f)), k: [], expr: null, link: null }); }, 'Keyframes and expression removed'); },
  linkto(l, p) { act('Follow a value', () => { propAt(ui.prop).p.link = { l: +l, p }; ui.sheet = 'prop'; }, false); }, unlink() { act('Stop following', () => { const p = propAt(ui.prop).p; p.v = copy(val(p, ui.f)); p.link = null; }, false); },
  straight() { act('Straighten path', () => sel().pr.pos.k.forEach((k) => delete k.bend)); }, orient() { act('Turn along path', () => { const l = sel(); l.orient = !l.orient; }, sel().orient ? 'Stopped turning' : 'The layer turns along its path (in the app)'); },
  textpath(id) { act('Text on a path', () => { sel().path = +id || null; }, false); }, countup() { act('Count up', () => { const p = sel().pr.num, v = val(p, ui.f) || 1000; p.k = [key(ui.f, 0, EASE.soft), key(ui.f + 45, v)]; }, 'Press play to see it count'); },
  penedit(m) { const l = sel(); if (!m && l.shape !== 'path') act('Turn into a path', () => topath(l), false); ui.pen = { l: l.id, m: m ? +m : 0, at: 0 }; ui.panel = null; draw(); }, pennew() { ui.sheet = null; act('Draw a path', () => insert(layer('shape', 'Path', comp(), { shape: 'path', stroke: '#f0a36a', in: ui.f, pr: { sw_: prop(Math.round(comp().w / 90)) } })), 'Tap to place points. Drag to curve'); ui.panel = null; ui.pen = { l: ui.sel, m: 0, at: -1 }; draw(); },
  penmask() { act('Draw a mask', () => { const id = uid++; sel().masks.push({ id, shape: 'path', on: true, inv: false, mode: 'Add', p: { x: prop(0), y: prop(0), w: prop(0), h: prop(0), feather: prop(0), exp: prop(0), op: prop(100), path: prop([]) } }); ui.pen = { l: ui.sel, m: id, at: -1 }; }, 'Tap around the part to keep'); ui.panel = null; draw(); },
  pendone() { const t = penTarget(); if (t && val(t.p, ui.f).length < 2 && !t.p.k.length) act('Remove empty path', () => { if (t.m) t.l.masks = t.l.masks.filter((m) => m !== t.m); else { comp().layers = comp().layers.filter((l) => l !== t.l); ui.sel = null; } }, 'A path needs two points'); else ui.panel = t?.m ? 'mask' : 'shape'; ui.pen = null; draw(); },
  penclose() { act('Close path', () => { const l = penTarget().l; l.closed = !l.closed; }, false); }, penhelp() { say('Tap to add. Drag a point to move it'); },
  pensmooth() { const t = penTarget(), i = ui.pen.at, q = copy(val(t.p, ui.f)); if (!q[i]) return say('Tap a point first'); act('Curve or corner', () => { const a = q[i], n = q[(i + 1) % q.length], b = q[(i - 1 + q.length) % q.length]; [a[2], a[3]] = a[2] || a[3] ? [0, 0] : [(n[0] - b[0]) / 5 || 40, (n[1] - b[1]) / 5]; setVal(t.p, ui.f, q); }, false); },
  pendel() { const t = penTarget(), i = ui.pen.at, q = copy(val(t.p, ui.f)); if (!q[i]) return say('Tap a point first'); act('Delete point', () => { q.splice(i, 1); setVal(t.p, ui.f, q); for (const k of t.p.k) if (k.v.length > q.length) k.v.splice(i, 1); ui.pen.at = Math.min(i, q.length - 1); }, false); },
  pathkey(p) { const l = sel(); if (p === 'path' && l.shape !== 'path') { act('Keyframe the path', () => { topath(l); toggleKey(l.pr.path, ui.f); }, 'Path keyframe added'); return; } A.key(p); },
  morph(s) { act('Morph shape', () => { const l = sel(), w = val(l.pr.w, ui.f), h = val(l.pr.h, ui.f), a = l.shape === 'path' ? resample(val(l.pr.path, ui.f), l.closed) : outline(l.shape, w, h, 40, Math.round(val(l.pr.points, ui.f))), size = l.shape === 'path' ? half(l, comp(), ui.f).map((n) => n * 2) : [w, h]; l.shape = 'path'; l.closed = true; l.pr.path = prop(a, [key(ui.f, a, EASE.soft), key(ui.f + comp().fps, outline(s, size[0], size[1]))]); }, 'Press play to see it change'); },
  cammode(m) { ui.camMode = m; drawWork(); say(`Drag in the preview to ${m}`); }, lens(mm) { act('Change lens', () => { const l = sel(); l.lens = +mm; setVal(l.pr.zoom, ui.f, Math.round((LENS.find((q) => q[0] === +mm)[1] / 139) * 100)); }, `${mm} mm lens`); },
  camnull() { act('Move camera with a null', () => { const c = comp(), l = sel(), p = [...val(l.pr.pos, ui.f)], n = layer('null', 'Camera control', c, { pr: { pos: prop(p) } }); c.layers.splice(c.layers.indexOf(l), 0, n); l.parent = n.id; l.pr.pos = prop([0, 0]); }, 'Move the null and the camera follows'); },
  all3d() { act('Make layers 3D', () => comp().layers.forEach((l) => { if (!['audio', 'adjust', 'camera', 'null'].includes(l.type)) l.d3 = true; })); }, spread() { act('Spread layers in depth', () => { let z = -300; for (const l of comp().layers) if (!l.parent && !['audio', 'adjust', 'camera', 'null'].includes(l.type)) { l.d3 = true; l.pr.z = prop(z); z += 300; const s = (2000 + z - 300) / 2000; l.pr.scale.v = l.pr.scale.v.map((v) => Math.round(v * Math.max(1, s))); } }, 'Now move the camera'); },
  focuson(id) { act('Focus on a layer', () => { const l = lay(+id); setVal(sel().pr.focus, ui.f, Math.round(project(comp(), ui.f, val(l.pr.pos, ui.f), val(l.pr.z, ui.f)).z)); ui.sheet = null; }); },
  manyon(id) { ui.many = new Set([+id || ui.sel]); ui.sel = null; ui.panel = null; ui.keys = []; draw(); say('Tap more layers'); }, manyoff() { ui.many = null; draw(); }, manytap(id) { id = +id; ui.many.has(id) ? ui.many.delete(id) : ui.many.add(id); if (!ui.many.size) ui.many = null; draw(); }, manyall() { ui.many = new Set(comp().layers.map((l) => l.id)); draw(); },
  many(op) {
    const L = chosen(), c = comp(), ids = new Set(L.map((l) => l.id)); if (op === 'copy') { ui.layerClip = copy(L); ui.many = null; draw(); return say(`${L.length} layers copied`); }
    const names = { group: 'Group layers', null: 'Add null parent', stagger: 'Stagger layers', dup: 'Duplicate layers', eye: 'Hide or show layers', lock: 'Lock layers', d3: 'Make layers 3D', del: 'Delete layers' };
    act(names[op], () => {
      const at = c.layers.indexOf(L[0]);
      if (op === 'group') { const n = newComp(`Group ${P.comps.length}`, c.w, c.h, c.fps, c.dur / c.fps, '#00000000'); n.layers = L; const k = layer('comp', n.name, c, { comp: n.id }); L.forEach((l) => { if (l.parent && !ids.has(l.parent)) l.parent = null; }); c.layers = c.layers.filter((l) => !ids.has(l.id)); c.layers.forEach((l) => { if (ids.has(l.parent)) l.parent = null; if (ids.has(l.matte?.id)) l.matte = null; }); c.layers.splice(Math.min(at, c.layers.length), 0, k); P.comps.push(n); ui.many = null; ui.sel = k.id; }
      if (op === 'null') { const n = layer('null', 'Group control', c); c.layers.splice(at, 0, n); L.forEach((l) => { if (!l.parent && !['audio', 'adjust'].includes(l.type)) reparent(l, n.id); }); ui.many = null; ui.sel = n.id; }
      if (op === 'stagger') { const t = Math.min(...L.map((l) => l.in)); L.forEach((l, i) => shift(l, t + i * 5 - l.in)); }
      if (op === 'dup') { const n = L.map((l) => ({ ...copy(l), id: uid++, name: l.name + ' copy' })); c.layers.splice(at, 0, ...n); ui.many = new Set(n.map((l) => l.id)); }
      if (op === 'eye') { const on = !L.every((l) => l.on); L.forEach((l) => (l.on = on)); } if (op === 'lock') { const on = !L.every((l) => l.lock); L.forEach((l) => (l.lock = on)); }
      if (op === 'd3') L.forEach((l) => { if (!['audio', 'adjust'].includes(l.type)) l.d3 = true; });
      if (op === 'del') { c.layers = c.layers.filter((l) => !ids.has(l.id)); c.layers.forEach((l) => { if (ids.has(l.parent)) l.parent = null; if (ids.has(l.matte?.id)) l.matte = null; }); ui.many = null; }
    }, op === 'del' ? 'Deleted. Undo brings them back' : undefined);
  },
  copylayer() { ui.layerClip = [copy(sel())]; say('Layer copied. Paste it in any composition'); }, pastelayer() { if (!ui.layerClip) return say('Copy a layer first'); act('Paste layers', () => { const map = {}; const n = copy(ui.layerClip).map((l) => { map[l.id] = uid; return { ...l, id: uid++ }; }); n.forEach((l) => { l.parent = map[l.parent] || (lay(l.parent) ? l.parent : null); l.matte = l.matte && map[l.matte.id] ? { ...l.matte, id: map[l.matte.id] } : null; }); [...n].reverse().forEach(insert); }); },
  layermark() { act('Add layer marker', () => { const l = sel(); l.marks.push({ t: ui.f - l.in, name: `Mark ${l.marks.length + 1}` }); }); }, layermarkdel(id, i) { act('Delete marker', () => lay(+id).marks.splice(+i, 1)); },
  mapdo(k, n) {
    const l = sel(), p = l.pr; if (k === 'hi' || k === 'pin') return act(k === 'hi' ? 'Highlight country' : 'Pin a place', () => { const a = k === 'hi' ? 'hi' : 'pins'; l[a] = l[a].includes(n) ? l[a].filter((x) => x !== n) : [...l[a], n]; }, false);
    if (k === 'fly') return act(`Fly to ${n}`, () => { const w = whereIs(n), a = val(p.at, ui.f), z = val(p.mz, ui.f), t = ui.f + Math.round(comp().fps * 1.6); for (const [q, from, to] of [[p.at, a, w.at], [p.mz, z, w.mz * 0.8]]) { setKey(q, ui.f, from, EASE.soft); setKey(q, t, to, EASE.easy); } }, `Flies to ${n}. Press play`);
    if (!whereIs(l.from || '-') || !whereIs(l.to || '-')) return say('Type two countries first'); act('Draw the route', () => { p.route = prop(100, [key(ui.f, 0, EASE.easy), key(ui.f + comp().fps * 2, 100)]); }, 'Press play to see it');
  },
  growin() { act('Build the chart', () => { sel().pr.grow = prop(100, [key(ui.f, 0, EASE.soft), key(ui.f + Math.round(comp().fps * 1.5), 100)]); }, 'Press play to see it'); },
  scenes(k) { ui.scenes = k; drawOver(); },
  scene(i) { const [, name, build, group] = SCENES[+i]; ui.page = null; act(`Add ${name.toLowerCase()}`, () => { const c = comp(); if (!group) { const L = build(c); inserted(L); L.forEach(insert); ui.panel = L[0].type in PANELS ? L[0].type : null; return; } const n = newComp(name, c.w, c.h, c.fps, c.dur / c.fps, '#00000000'); n.layers = build(n); P.comps.push(n); insert(layer('comp', name, c, { comp: n.id, in: ui.f })); ui.panel = null; }, group ? `${name} added. Tap Open to edit it` : undefined); },
  preset(n) { const l = sel(); if (!l || ['audio', 'camera', 'light'].includes(l.type)) { ui.page = null; draw(); return say('Select a visible layer first'); } ui.sub = null; const go = { 'Fade In': () => { l.pr.op = grow(0, val(l.pr.op, ui.f), ui.f, ui.f + 15); }, 'Soft Wiggle': () => { l.pr.pos.expr = 'wiggle(1.2, 30)'; }, Pulse: () => { l.pr.scale = prop(val(l.pr.scale, ui.f), [key(ui.f, val(l.pr.scale, ui.f)), key(ui.f + 12, val(l.pr.scale, ui.f).map((v) => v * 1.12))]); l.pr.scale.expr = 'loopOut("pingpong")'; }, 'Spin Slow': () => { l.pr.rot.expr = 'time * 45'; }, Typewriter: () => { if (l.pr.reveal) l.pr.reveal = prop(100, [key(ui.f, 0, EASE.linear), key(ui.f + 45, 100)]); } }[n]; act(`Apply ${n}`, () => go?.(), go ? `Applied ${n}` : `Applies ${n} in the real engine`); },
  presets(cat) { ui.panel = 'effects'; ui.sub = 'browse'; ui.cat = 'Animation presets'; ui.query = ''; draw(); void cat; },
  exsw(k) { ui.ex[k] = ui.ex[k] === false; drawOver(); },
});
const setKey = (p, t, v, e) => { p.k = p.k.filter((k) => k.t !== t); p.k.push(key(t, copy(v), e)); p.k.sort((a, b) => a.t - b.t); };
function topath(l) { const w = val(l.pr.w, ui.f), h = val(l.pr.h, ui.f), c = 0.2761; l.pr.path = prop((l.shape === 'ellipse' ? [[0, -h / 2, w * c, 0], [w / 2, 0, 0, h * c], [0, h / 2, -w * c, 0], [-w / 2, 0, 0, -h * c]] : l.shape === 'rect' ? [[-w / 2, -h / 2, 0, 0], [w / 2, -h / 2, 0, 0], [w / 2, h / 2, 0, 0], [-w / 2, h / 2, 0, 0]] : outline(l.shape, w, h, Math.round(val(l.pr.points, ui.f)) * (l.shape === 'star' ? 2 : 1), Math.round(val(l.pr.points, ui.f)))).map((p) => p.map(Math.round))); l.shape = 'path'; l.closed = true; }
function resample(q, closed) { const s = polyline({ shape: 'path', closed, pr: { path: prop(q) } }, 0), len = s.map((p, i) => (i ? Math.hypot(p[0] - s[i - 1][0], p[1] - s[i - 1][1]) : 0)), all = len.reduce((a, b) => a + b, 0); if (s.length < 2 || !all) return outline('ellipse', 40, 40); const out = []; let i = 1, d = 0; for (let n = 0; n < 40; n++) { const t = (n / 40) * all; while (i < s.length - 1 && d + len[i] < t) d += len[i++]; const u = len[i] ? clamp((t - d) / len[i], 0, 1) : 0; out.push([Math.round(lerp(s[i - 1][0], s[i][0], u)), Math.round(lerp(s[i - 1][1], s[i][1], u)), 0, 0]); } return out; }
/** Shows one of the bigger tools with something in it, for the guide beside the phone. */
function demo(k) {
  A.editor(); ui.many = ui.pen = null; if (k === 'pen') { A.pennew(); edit('Draw a path', () => { sel().pr.path = prop([[-300, 200, 60, -120], [0, -220, 160, 0], [300, 200, 60, 120]]); }); ui.pen.at = 1; return draw(); }
  if (k === 'camera') { act('Add camera', () => { const c = comp(); let l = c.layers.find((q) => q.type === 'camera'); if (!l) { l = layer('camera', 'Camera 1', c); c.layers.unshift(l); } ui.sel = l.id; }, false); ui.panel = 'camera'; return draw(); }
  const was = comp().layers.find((l) => l.type === k); if (was) { ui.sel = was.id; ui.panel = k; draw(); } else { ui.sel = null; A.scene(k === 'map' ? 2 : 4); }
}
boot();
