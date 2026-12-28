#!/usr/bin/env node
/* Drives the prototype with real touches: every gesture must do its job, every button must do
   something, and nothing may throw. Needs Playwright:
   node design/mobile/tools/check_touch.js [photo video audio ...]
   ONLY=844x390 runs the gestures of one size. */
const path = require('path');
const { chromium } = require('playwright');
const MAP = require('../surface-map.json').actions;
const PAGE = 'file://' + path.join(__dirname, '..', 'index.html');
const wait = (ms) => new Promise((ok) => setTimeout(ok, ms));
const fails = [], errors = [];
let passed = 0;
const check = (name, ok, got) => { if (ok) passed++; else fails.push(`${name}: ${JSON.stringify(got)}`); };

async function open(browser, width, height) {
  const ctx = await browser.newContext({ viewport: { width, height }, hasTouch: true, isMobile: true });
  const p = await ctx.newPage();
  p.on('pageerror', (e) => errors.push(e.message));
  await p.goto(PAGE); await wait(400);
  const cdp = await ctx.newCDPSession(p);
  const send = (type, pts) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: pts.map(([x, y], id) => ({ x, y, id })) });
  /** Moves one finger, or two, from the first place to the last. */
  p.touch = async (from, to, { hold = 0, steps = 10 } = {}) => {
    await send('touchStart', from.slice(0, 1)); if (from[1]) await send('touchStart', from);
    if (hold) await wait(hold);
    for (let i = 1; i <= steps; i++) { await send('touchMove', from.map((a, n) => a.map((v, k) => v + ((to[n][k] - v) * i) / steps))); await wait(8); }
    await send('touchEnd', []); await wait(320);
  };
  p.tap = async (x, y) => { await send('touchStart', [[x, y]]); await send('touchEnd', []); await wait(320); };
  p.mid = (sel) => p.evaluate((s) => { const r = document.querySelector(s).getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2, r.width, r.height]; }, sel);
  return p;
}

async function gestures(browser, w, h) {
  const p = await open(browser, w, h), at = `${w}x${h} `, get = (f, a) => p.evaluate(f, a);
  const start = (panel = null) => get((q) => { A.editor(); const l = titleLayer(); ui.sel = l.id; ui.panel = q; ui.keys = []; ui.open = new Set(); if (q === 'transform') ui.focus = 'pos.0'; draw(); }, panel);
  const title = () => get(() => { const l = titleLayer(); return { in: l.in, out: l.out, pos: val(l.pr.pos, ui.f), scale: val(l.pr.scale, ui.f), rot: val(l.pr.rot, ui.f), k: l.pr.scale.k.map((k) => k.t) }; });
  const undo = () => get(() => A.undo());
  await get(() => { ui.snap = false; });

  await start(); let r = await p.mid('.ruler'), a = await get(() => ui.f);
  await p.touch([[r[0], r[1]]], [[r[0] + 40, r[1]]]); check(at + 'drag the ruler scrubs', (await get(() => ui.f)) !== a, a);
  r = await p.mid('.time'); a = await get(() => ui.f); await p.touch([[r[0], r[1]]], [[r[0] + 28, r[1]]]); check(at + 'drag the time steps frames', (await get(() => ui.f)) - a > 0, await get(() => ui.f));

  const bar = () => get(() => { const l = titleLayer(), t = document.querySelector(`.trk[data-t="${l.id}"]`).getBoundingClientRect(); return { y: t.y + t.height / 2, a: t.x + fx2(l.in), b: t.x + fx2(l.out), z: ui.zoom }; });
  let t0 = await title(), b = await bar(); const mx = (b.a + b.b) / 2;
  await p.touch([[mx, b.y]], [[mx + 30, b.y]]); let t1 = await title();
  check(at + 'drag a layer moves it', t1.in > t0.in && t1.out - t1.in === t0.out - t0.in && t1.k[0] - t0.k[0] === t1.in - t0.in, [t0, t1]);
  await undo(); check(at + 'undo a move', JSON.stringify(await title()) === JSON.stringify(t0), await title());
  await get(() => A.redo()); check(at + 'redo a move', JSON.stringify(await title()) === JSON.stringify(t1), await title()); await undo();
  b = await bar(); await p.touch([[b.a + 8, b.y]], [[b.a + 38, b.y]]); t1 = await title(); check(at + 'trim the start', t1.in > t0.in && t1.out === t0.out, [t0, t1]); await undo();
  b = await bar(); await p.touch([[b.b - 8, b.y]], [[b.b - 38, b.y]]); t1 = await title(); check(at + 'trim the end', t1.out < t0.out && t1.in === t0.in, [t0, t1]); await undo();
  b = await bar(); await p.touch([[b.b - 8, b.y]], [[b.a - 60, b.y]]); t1 = await title(); check(at + 'trim never turns a layer inside out', t1.out > t1.in, t1); await undo();

  let z = await get(() => ui.zoom); await p.touch([[mx - 20, b.y], [mx + 20, b.y]], [[mx - 60, b.y], [mx + 60, b.y]]); let z1 = await get(() => ui.zoom);
  check(at + 'pinch the timeline zooms', z1 > z * 1.5, [z, z1]); check(at + 'pinch leaves layers alone', JSON.stringify(await title()) === JSON.stringify(t0), await title()); await get(() => A.zoom(0.01));

  await get(() => { ui.open = new Set([ui.sel]); draw(); });
  const kf = await get(() => { const l = titleLayer(), t = document.querySelector('.trk[data-p="scale.0"]'); t.scrollIntoView({ block: 'nearest' }); const q = t.getBoundingClientRect(); return [q.x + fx2(l.pr.scale.k[1].t), q.y + q.height / 2]; });
  await p.touch([kf], [[kf[0] + 24, kf[1]]]); t1 = await title(); check(at + 'drag a keyframe', t1.k[1] > t0.k[1] && t1.k[0] === t0.k[0], [t0.k, t1.k]); await undo();

  await start(); const order = () => get(() => comp().layers.map((l) => l.id)); a = await order();
  const rows = await get(() => { document.querySelector('.tl-body').scrollTop = 0; return [...document.querySelectorAll('.tl-body .tr:not(.sub) .nb')].slice(0, 3).map((n) => { const q = n.getBoundingClientRect(); return [q.x + q.width / 2, q.y + q.height / 2]; }); });
  await p.touch([rows[0]], [rows[2]], { hold: 460 }); let o = await order(); check(at + 'hold and drag reorders', o.indexOf(a[0]) === 2, [a, o]); await undo();
  const sc = await get(() => { const e = document.querySelector('.tl-body'); e.scrollTop = 0; return e.scrollHeight - e.clientHeight; });
  if (sc > 20) { await p.touch([rows[1]], [[rows[1][0], rows[1][1] - 80]]); await wait(200); check(at + 'swipe scrolls the layers', (await get(() => document.querySelector('.tl-body').scrollTop)) > 5 && JSON.stringify(await order()) === JSON.stringify(a), sc); }

  await start(); const hs = () => get(() => { const c = document.querySelector('.stage').getBoundingClientRect(), g = (q) => [c.x + q[0], c.y + q[1]]; return { o: g(handles.o), rot: g(handles.rot), h: handles.hs.map(g) }; });
  await get(() => { titleLayer().pr.scale.k = []; draw(); }); t0 = await title();
  let g = await hs(); await p.touch([[g.o[0], g.o[1] + 8]], [[g.o[0] + 30, g.o[1] + 38]]); t1 = await title(); check(at + 'drag in the preview moves', t1.pos[0] > t0.pos[0] && t1.pos[1] > t0.pos[1], [t0.pos, t1.pos]); await undo();
  g = await hs(); const c = g.h[2]; await p.touch([c], [[c[0] + (c[0] - g.o[0]) * 0.3, c[1] + (c[1] - g.o[1]) * 0.3]]); t1 = await title(); check(at + 'corner scales', t1.scale[0] > t0.scale[0] * 1.15, [t0.scale, t1.scale]); await undo();
  g = await hs(); await p.touch([g.rot], [[g.rot[0] + 30, g.rot[1] + 4]]); t1 = await title(); check(at + 'handle rotates', t1.rot > 5, t1.rot); await undo();
  const s = await p.mid('.stage'); await p.touch([[s[0] - 20, s[1]], [s[0] + 20, s[1]]], [[s[0] - 50, s[1]], [s[0] + 50, s[1]]]);
  check(at + 'pinch the preview zooms', (await get(() => ui.view.z)) > 1.8 && JSON.stringify(await title()) === JSON.stringify(t0), await get(() => ui.view)); await get(() => { ui.view = { z: 1, x: 0, y: 0 }; draw(); });

  await start('transform'); r = await p.mid('.face'); await p.touch([[r[0], r[1]]], [[r[0] + 45, r[1]]]); t1 = await title(); check(at + 'dial changes the value', t1.pos[0] > t0.pos[0] && t1.pos[1] === t0.pos[1], [t0.pos, t1.pos]);
  check(at + 'one drag is one undo step', (await undo(), JSON.stringify((await title()).pos)) === JSON.stringify(t0.pos), await title());
  if (await get(() => ui.mode !== 'tab')) { await get(() => seek(0)); r = await p.mid('.scrub'); a = 0; await p.touch([[r[0], r[1]]], [[r[0] + 50, r[1]]]); check(at + 'layer strip scrubs', (await get(() => ui.f)) > a, a); }
  r = await p.mid('.split'); a = await p.mid('.stage'); const side = w > h && h < 600; await p.touch([[r[0], r[1]]], [side ? [r[0] + 40, r[1]] : [r[0], r[1] + 60]]); o = await p.mid('.stage'); check(at + 'divider resizes', o[side ? 2 : 3] !== a[side ? 2 : 3], [a, o]);

  await get(() => A.sheet('compset')); await get(() => A.closesheet()); await start('text'); await get(() => A.color('own.fill')); r = await p.mid('.sv');
  await p.touch([[r[0], r[1]]], [[r[0] + 40, r[1] + 20]]); check(at + 'colour field drags and stays open', await get(() => ui.sheet === 'color'), await get(() => ui.sheet)); await get(() => A.closesheet());
  await p.context().close();
}

/** Presses each button of each screen from a clean start; one that changes nothing is a dead button. */
async function buttons(browser, w, h) {
  const p = await open(browser, w, h);
  const known = await p.evaluate(() => Object.keys(A)); check('every action is in surface-map.json', known.every((k) => MAP[k]) && Object.keys(MAP).every((k) => known.includes(k)), [known.filter((k) => !MAP[k]), Object.keys(MAP).filter((k) => !known.includes(k))]);
  const res = await p.evaluate(async () => {
    const dead = [], thrown = [], clean = JSON.stringify(P), keep = JSON.stringify(ui, (k, v) => (v instanceof Set ? [...v] : v)); let count = 0;
    window.open = () => null; HTMLInputElement.prototype.click = function () { window.picked = (window.picked || 0) + 1; };
    // Under a sheet, or the choice that is already made: pressing it rightly changes nothing.
    const already = (name, act, b) => ((ui.sheet || ui.page) && !b.closest('#over')) || act === 'place|centre' || act === 'gt|00' || /^setcol|^own\|color/.test(act) || (act.startsWith('parent|') && +act.slice(7) === sel()?.parent);
    const kinds = ['text', 'shape', 'video', 'audio', 'null', 'adjust'], views = {};
    for (const [n, f] of JUMP) views[n] = f;
    for (const s of ['shapes', 'precomps', 'comps', 'menu', 'view', 'compset', 'goto', 'proj']) views['sheet ' + s] = () => { A.editor(); ui.sel = null; A.sheet(s); };
    for (const k of kinds) if (comp().layers.some((l) => l.type === k)) { views['pick ' + k] = () => { A.editor(); ui.panel = null; ui.sel = comp().layers.find((l) => l.type === k).id; draw(); }; }
    for (const [k, q] of [['shape', 'shape'], ['audio', 'audio'], ['video', 'speed'], ['text', 'parent'], ['text', 'layer'], ['text', 'history'], ['text', 'markers'], ['text', 'project']]) views['panel ' + q] = () => { A.editor(); ui.sel = comp().layers.find((l) => l.type === k).id; ui.panel = q; ui.sub = null; draw(); };
    const reset = () => { const c = JSON.parse(clean); for (const k of Object.keys(P)) delete P[k]; Object.assign(P, c); const u = JSON.parse(keep); for (const k in u) ui[k] = ui[k] instanceof Set ? new Set(u[k]) : u[k]; H.undo.length = H.redo.length = 0; if (ui.playing) play(false); draw(); };
    const snap = () => app.innerHTML.replace(/ style="[^"]*"/g, '') + JSON.stringify(P) + JSON.stringify([ui.zoom, ui.f, ui.x0, ui.view, ui.sheet, ui.page, ui.panel]) + (window.picked || 0);
    for (const [name, go] of Object.entries(views)) {
      reset(); go(); const list = [...new Set([...app.querySelectorAll('[data-a]:not([disabled])')].map((b) => b.dataset.a).filter(Boolean))].slice(0, 90);
      for (const act of list) {
        reset(); go(); const b = [...app.querySelectorAll('[data-a]')].find((x) => x.dataset.a === act); if (!b || b.getAttribute('aria-pressed') === 'true' || already(name, act, b)) continue;
        if (!A[act.split('|')[0]]) { dead.push(`${name}: ${act} has no action`); continue; }
        const was = snap(); hush = 0; count++;
        try { b.click(); await Promise.resolve(); draw(); } catch (e) { thrown.push(`${name}: ${act}: ${e.message}`); }
        if (snap() === was) { await new Promise((r) => setTimeout(r, 60)); if (snap() === was) dead.push(`${name}: ${act}`); }
      }
    }
    reset(); return { dead: [...new Set(dead)], thrown, count };
  });
  console.log(`${w}x${h}: pressed ${res.count} buttons`); passed += res.count - res.dead.length - res.thrown.length;
  fails.push(...res.dead.map((d) => 'dead button, ' + d), ...res.thrown.map((d) => 'button throws, ' + d)); await p.context().close();
}

/** A bad file must be refused politely; good ones must land in the timeline. */
async function media(browser, files) {
  const p = await open(browser, 390, 844);
  await p.evaluate(() => A.page('media')); const n = await p.evaluate(() => ASSETS.length);
  await p.setInputFiles('#file', files); await wait(2500); const got = await p.evaluate(() => ASSETS.length);
  check('own files import', got === n + files.length, [n, got]);
  const before = await p.evaluate(() => comp().layers.length); await p.evaluate(() => document.querySelector('#over .btn.pri').click()); await wait(600);
  check('own files land on the timeline', (await p.evaluate(() => comp().layers.length)) === before + files.length, before);
  await p.setInputFiles('#file', { name: 'broken.png', mimeType: 'image/png', buffer: Buffer.from('not a picture') }); await wait(500);
  check('a broken file is refused', (await p.evaluate(() => ASSETS.length)) === got, null);
  if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT }); await p.context().close();
}

(async () => {
  const browser = await chromium.launch(), files = process.argv.slice(2);
  const only = process.env.ONLY, run = [[360, 640], [390, 844], [844, 390], [800, 1280]].filter((s) => !only || only === s.join('x')).map(([w, h]) => gestures(browser, w, h).catch((e) => fails.push(`${w}x${h} stopped: ${e.message.split('\n')[0]}`)));
  await Promise.all([...run, only ? null : buttons(browser, 390, 844), files.length ? media(browser, files) : null]); await browser.close();
  fails.push(...new Set(errors.map((e) => 'script error: ' + e))); fails.forEach((f) => console.log(f.slice(0, 400)));
  console.log(`${passed} passed, ${fails.length} failed`); process.exitCode = fails.length ? 1 : 0;
})();
