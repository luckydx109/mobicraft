#!/usr/bin/env node
/* Opens every screen of the prototype at every size and fails on anything off screen, covered,
   cut off or too small to touch. Needs Playwright:  node design/mobile/tools/check_layout.js */
const path = require('path');
const { chromium } = require('playwright');
const SIZES = [[320, 568], [360, 640], [360, 800], [390, 844], [412, 915], [640, 360], [740, 360], [844, 390], [932, 430], [800, 1280], [1280, 800]];
const PANELS = ['transform', 'effects', 'graph', 'text', 'blend', 'mask', 'parent', 'layer', 'project', 'markers', 'history'];
const STATES = {
  editor: () => { ui.sel = null; ui.panel = null; A.editor(); },
  selected: () => { ui.sel = titleLayer().id; ui.panel = null; ui.open = new Set([ui.sel]); A.editor(); },
  keyframe: () => { const l = titleLayer(); ui.sel = l.id; ui.panel = null; ui.keys = [{ l: l.id, p: 'scale.0', t: l.pr.scale.k[0].t }]; A.editor(); ui.keys = []; },
  fx2: () => { tour('effects'); if (sel().fx.length < 3) { sel().fx.push(makeFx('Glow'), makeFx('Hue/Saturation')); } draw(); },
  masks: () => { tour('mask'); if (!sel().masks.length) A.maskadd('ellipse'); },
  shape: () => { ui.sel = comp().layers.find((l) => l.type === 'shape').id; ui.panel = 'shape'; ui.sub = null; A.editor(); },
  audio: () => { ui.sel = comp().layers.find((l) => l.type === 'audio').id; ui.panel = 'audio'; A.editor(); },
  speed: () => { ui.sel = comp().layers.find((l) => l.type === 'video').id; ui.panel = 'speed'; A.editor(); },
  browse: () => { tour('effects'); ui.cat = 'Blur & Sharpen'; A.fxbrowse(); },
};
for (const k of ['map', 'chart', 'camera', 'pen']) STATES['tool ' + k] = new Function(`demo('${k}')`);
STATES['tool camera focus'] = () => { demo('camera'); sel().dof = true; draw(); };
STATES['tool counter'] = () => { tour('text'); sel().counter = true; sel().path = comp().layers.find((l) => l.type === 'shape').id; draw(); sel().counter = false; sel().path = null; };
STATES['tool gradient'] = () => { ui.panel = 'shape'; ui.sel = comp().layers.find((l) => l.type === 'shape').id; A.editor(); sel().paint = 'linear'; draw(); };
STATES['tool many'] = () => { A.editor(); A.manyon(titleLayer().id); A.manyall(); };
STATES['tool mask pen'] = () => { tour('mask'); A.penmask(); };
STATES['sheet prop'] = () => { tour('transform'); A.prop('rot'); };
STATES['sheet link'] = () => { tour('transform'); A.prop('rot'); A.sheet('link'); };
STATES['sheet focuson'] = () => { demo('camera'); A.all3d(); A.sheet('focuson'); };
STATES['sheet missing'] = () => { A.editor(); A.sheet('missing'); };
for (const p of ['templates', 'backups']) STATES['page ' + p] = new Function(`ui.sheet = null; A.page('${p}')`);
STATES['page export mov'] = () => { A.page('export'); A.ex('fmt', 'MOV (ProRes)'); };
for (const p of PANELS) STATES['panel ' + p] ??= new Function(`tour('${p}')`);
for (const s of ['add', 'shapes', 'precomps', 'comps', 'menu', 'view', 'compset', 'goto', 'proj']) STATES['sheet ' + s] = new Function(`ui.sel = null; ui.panel = null; A.editor(); A.sheet('${s}')`);
STATES['sheet num'] = () => { tour('transform'); A.num('pos.0'); };
STATES['sheet colour'] = () => { tour('text'); A.color('own.fill'); };
for (const p of ['home', 'newcomp', 'media', 'export', 'update', 'tools', 'settings']) STATES['page ' + p] = new Function(`ui.sheet = null; A.page('${p}')`);

/** Runs in the page: every visible control must be inside the free area, uncovered and big enough. */
function audit() {
  const bad = [], root = app.getBoundingClientRect(), css = getComputedStyle(app), px = (n) => { const e = document.createElement('i'); e.style.cssText = `position:absolute;width:var(${n});visibility:hidden`; app.append(e); const w = e.offsetWidth; e.remove(); return w; };
  const free = { l: root.left + px('--sl'), r: root.right - px('--sr'), t: root.top + px('--st'), b: root.bottom - px('--sb') };
  const top = app.querySelector('.over.sheet') || app.querySelector('.over.page') || app, name = (e) => `${e.tagName.toLowerCase()}.${e.className?.baseVal ?? e.className} [${e.dataset.a || e.id || ''}] "${(e.getAttribute('aria-label') || e.textContent).trim().slice(0, 28)}"`;
  const scrollers = (e) => { const out = []; for (let p = e.parentElement; p && p !== app.parentElement; p = p.parentElement) { const s = getComputedStyle(p); if (/auto|scroll/.test(s.overflowX + s.overflowY)) out.push(p); } return out; };
  for (const e of top.querySelectorAll('button, input, textarea, [role=slider], .ruler, .scrub, .graph, .split, .stage')) {
    if (e.closest('.over') !== (top === app ? null : top)) continue;
    const r = e.getBoundingClientRect(); if (!r.width || !r.height || getComputedStyle(e).visibility === 'hidden') continue;
    // Clip to scrollers: what is scrolled away is reachable, so only the visible part must fit.
    let c = { l: r.left, r: r.right, t: r.top, b: r.bottom }; const sc = scrollers(e);
    for (const s of sc) { const q = s.getBoundingClientRect(); c = { l: Math.max(c.l, q.left), r: Math.min(c.r, q.right), t: Math.max(c.t, q.top), b: Math.min(c.b, q.bottom) }; }
    if (c.r - c.l < 6 || c.b - c.t < 6) continue;
    if (c.l < free.l - 1 || c.r > free.r + 1 || c.t < free.t - 1 || c.b > free.b + 1) bad.push('off screen: ' + name(e));
    const whole = c.r - c.l > r.width - 1 && c.b - c.t > r.height - 1;
    if (!whole && !sc.some((s) => s.scrollWidth > s.clientWidth || s.scrollHeight > s.clientHeight)) bad.push('cut off: ' + name(e));
    const at = document.elementFromPoint((c.l + c.r) / 2, (c.t + c.b) / 2);
    if (whole && at && !e.contains(at) && !at.contains(e)) bad.push(`covered: ${name(e)} by ${name(at)}`);
    const small = Math.min(r.width, r.height); if (e.matches('button') && small < 34) bad.push(`small ${Math.round(r.width)}x${Math.round(r.height)}: ${name(e)}`);
  }
  // Text that runs out of its own box.
  for (const e of top.querySelectorAll('button, h2, .lb, .chip, .btn, .vb, .title, p')) { const s = getComputedStyle(e); if (e.closest('.over') !== (top === app ? null : top) || !e.offsetWidth) continue; if (e.scrollWidth > e.clientWidth + 2 && s.textOverflow !== 'ellipsis' && !e.querySelector('span, b, small')) bad.push('text overflows: ' + name(e)); }
  // Siblings in the same row must not touch each other.
  for (const row of top.querySelectorAll('.top, .trans, .pn-h, .pr, .fx-h, .dial, .nm, .sh-h, .pg-h, .pg-f, .corner')) { const k = [...row.children].filter((e) => e.offsetWidth && getComputedStyle(e).position !== 'absolute').map((e) => [e, e.getBoundingClientRect()]); for (let i = 1; i < k.length; i++) if (k[i][1].left < k[i - 1][1].right - 1 && k[i][1].top < k[i - 1][1].bottom - 1) bad.push(`overlap: ${name(k[i - 1][0])} and ${name(k[i][0])}`); const b = row.getBoundingClientRect(); if (k.length && k[k.length - 1][1].right > b.right + 1) bad.push('row too wide: ' + name(row)); }
  // The regions tile the screen: none may overlap another.
  const reg = [...app.children].filter((e) => e.id !== 'over' && e.offsetWidth && e.offsetHeight).map((e) => [e.className, e.getBoundingClientRect()]);
  for (let i = 0; i < reg.length; i++) for (let j = i + 1; j < reg.length; j++) { const [a, b] = [reg[i][1], reg[j][1]]; if (Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1) bad.push(`regions overlap: ${reg[i][0]} and ${reg[j][0]}`); }
  void css; return [...new Set(bad)];
}

(async () => {
  const browser = await chromium.launch(), url = 'file://' + path.resolve(__dirname, '..', 'index.html');
  const one = async ([w, h]) => {
    // On a touch screen the prototype fills the window, at any size.
    const page = await browser.newPage({ viewport: { width: w, height: h }, hasTouch: true, isMobile: true }), out = []; let n = 0;
    page.on('pageerror', (e) => out.push(`script error: ${e.message}`));
    await page.goto(url); await page.waitForTimeout(300);
    for (const nav of ['gesture', 'buttons']) for (const [name, fn] of Object.entries(STATES)) {
      await page.evaluate((v) => { ui.nav = v; ui.many = ui.pen = null; ui.sub = null; }, nav); await page.evaluate(fn); await page.waitForTimeout(20); n++;
      for (const b of await page.evaluate(audit)) out.push(`${w}x${h} ${nav} ${name}: ${b}`);
    }
    await page.close(); return [n, out];
  };
  const all = await Promise.all(SIZES.map(one)), bad = all.flatMap((a) => a[1]);
  console.log([...new Set(bad)].slice(0, 60).join('\n')); console.log(`${all.reduce((a, b) => a + b[0], 0)} screens at ${SIZES.length} sizes, ${bad.length} problems`);
  await browser.close(); process.exit(bad.length ? 1 : 0);
})();
