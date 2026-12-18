// Figma Bridge — универсальный мост между агентом и открытым файлом Figma.
//
// Плагин ничего не знает про проекты. Он умеет ровно то, что умеет Plugin API,
// и отдаёт это агенту через небольшой набор операций:
//
//   hello       сведения о файле и список операций
//   get         прочитать свойства узла или пространства имён figma.*
//   set         записать свойства
//   call        вызвать любой метод по пути (figma.createFrame, node.resize, …)
//   create      создать узел, в том числе целым деревом с детьми
//   find        найти узлы по типу, имени, свойствам (pages: true — ещё и список страниц)
//   tree        дерево узла
//   export      PNG / JPG / SVG / PDF узла в base64
//   checkpoint  именованная версия в истории файла (точка отката)
//   select      выделить узлы и показать их
//   batch       несколько шагов подряд, с общими ссылками и откатом при ошибке
//
// Значения из JSON превращаются в значения Plugin API по «$-обёрткам»:
//   {"$rgb":"#D4AF37"}  {"$rgba":"#D4AF3780"}   → цвет
//   {"$paint":{"color":"#FFF","var":"app/bg"}}   → заливка, при "var" связана с переменной
//   {"$ref":"имя"}                               → результат прошлого шага (as: "имя")
//   {"$node":"12:34"}  {"$page":"имя"}  {"$var":"Набор::имя"}  {"$collection":"имя"}
//   {"$mode":{"collection":"App","mode":"Dark"}} → id режима
//   {"$font":["Inter","Regular"]}                → шрифт (загружается сам)
//   {"$bytes":"base64"}                          → Uint8Array

figma.showUI(__html__, { width: 300, height: 190 });

const VERSION = 2;
const STORE = {};   // ссылки, которые пережили задание (keep: true)

// То, что агенту трогать не нужно: управление самим плагином.
const BLOCKED = Object.create(null);
['closePlugin', 'showUI', 'ui', 'on', 'once', 'off', 'codegen', 'parameters', 'payments',
 'clientStorage', 'constructor', '__proto__', 'prototype'].forEach(k => { BLOCKED[k] = 1; });

// ── вспомогательное ─────────────────────────────────────────────
function hexToRgba(h) {
  h = String(h).replace('#', '');
  if (h.length === 3) h = h.split('').map(c => c + c).join('');
  const n = i => parseInt(h.slice(i, i + 2), 16) / 255;
  return { r: n(0), g: n(2), b: n(4), a: h.length >= 8 ? n(6) : 1 };
}
const rgbOf = c => ({ r: c.r, g: c.g, b: c.b });

async function ensureFont(f) { await figma.loadFontAsync(f); }

async function fontsOfText(n) {
  // у текстового СТИЛЯ тоже type === 'TEXT', но characters нет — это не узел
  if (n.type !== 'TEXT' || typeof n.characters !== 'string') return;
  const list = n.characters.length ? n.getRangeAllFontNames(0, n.characters.length) : [n.fontName];
  for (const f of list) if (f && f.family) await ensureFont(f);
}

function isNode(v) {
  // Стили (текст, заливка, эффект) тоже имеют id, type и name, но узлами не являются;
  // у настоящих узлов есть признак removed.
  return v && typeof v === 'object' && typeof v.id === 'string' && typeof v.type === 'string'
    && 'name' in v && 'removed' in v;
}

const HOST_KEYS = ['id', 'name', 'key', 'description', 'type', 'remote', 'modes', 'defaultModeId',
  'variableIds', 'variableCollectionId', 'resolvedType', 'valuesByMode', 'scopes', 'hiddenFromPublishing',
  'fontName', 'fontSize', 'lineHeight', 'letterSpacing', 'textCase', 'textDecoration', 'effects', 'paints',
  'boundVariables', 'consumers', 'documentationLinks', 'created_at', 'label'];

// ── сериализация ответа ──────────────────────────────────────────
function ser(v, depth) {
  depth = depth == null ? 4 : depth;
  if (v === figma.mixed) return '$mixed';
  if (v == null || typeof v === 'number' || typeof v === 'string' || typeof v === 'boolean') return v;
  if (typeof v === 'function' || typeof v === 'symbol') return undefined;
  if (v instanceof Uint8Array) return { $bytes: figma.base64Encode(v) };
  if (Array.isArray(v)) return v.map(x => ser(x, depth - 1));
  if (isNode(v)) return { id: v.id, type: v.type, name: v.name };
  if (typeof v.modeId === 'string' && typeof v.name === 'string') return { modeId: v.modeId, name: v.name };
  // Объекты Plugin API (наборы переменных, переменные, стили, версии): свойства лежат на
  // прототипе и Object.keys их не видит, поэтому отдаём известные поля явно.
  const proto = Object.getPrototypeOf(v);
  const plain = proto === Object.prototype || proto === null;   // свой результат, а не объект API
  if (!plain && typeof v.id === 'string' && (typeof v.name === 'string' || typeof v.key === 'string')) {
    const o = {};
    for (const k of HOST_KEYS) {
      if (k in v) { const s = ser(v[k], depth - 1); if (s !== undefined) o[k] = s; }
    }
    return o;
  }
  if (depth <= 0) return '…';
  const o = {};
  for (const k of Object.keys(v)) {
    const s = ser(v[k], depth - 1);
    if (s !== undefined) o[k] = s;
  }
  return o;
}

// ── контекст задания ────────────────────────────────────────────
function newCtx() { return { reg: {}, created: [], vars: null, cols: null }; }

async function localVars(ctx) {
  if (!ctx.vars) {
    ctx.vars = {};
    ctx.cols = {};
    const cols = await figma.variables.getLocalVariableCollectionsAsync();
    const byId = {};
    for (const c of cols) { ctx.cols[c.name] = c; byId[c.id] = c; }
    // Имя переменной уникально только внутри набора, поэтому адресуем «Набор::имя»;
    // короткое имя тоже работает, если оно одно на весь файл.
    const seen = {};
    for (const v of await figma.variables.getLocalVariablesAsync()) {
      const col = byId[v.variableCollectionId];
      if (col) ctx.vars[col.name + '::' + v.name] = v;
      seen[v.name] = (seen[v.name] || 0) + 1;
      ctx.vars[v.name] = v;
    }
    for (const k in seen) if (seen[k] > 1) delete ctx.vars[k];   // неоднозначные короткие имена
  }
  return ctx;
}

function refGet(ctx, name) {
  const parts = String(name).split('.');
  let cur = parts[0] in ctx.reg ? ctx.reg[parts[0]] : STORE[parts[0]];
  if (cur === undefined) throw new Error('нет ссылки: ' + parts[0]);
  for (const p of parts.slice(1)) cur = cur[p];
  return cur;
}

async function nodeById(id) {
  const n = figma.getNodeByIdAsync ? await figma.getNodeByIdAsync(id) : figma.getNodeById(id);
  if (!n) throw new Error('нет узла ' + id);
  return n;
}

// ── JSON → значения Plugin API ──────────────────────────────────
async function dec(v, ctx) {
  if (Array.isArray(v)) { const o = []; for (const x of v) o.push(await dec(x, ctx)); return o; }
  if (v == null || typeof v !== 'object') return v;
  if ('$rgb' in v) return rgbOf(hexToRgba(v.$rgb));
  if ('$rgba' in v) return hexToRgba(v.$rgba);
  if ('$ref' in v) return refGet(ctx, v.$ref);
  if ('$node' in v) return nodeById(v.$node);
  if ('$page' in v) {
    const pg = figma.root.children.find(x => x.name === v.$page);
    if (!pg) throw new Error('нет страницы ' + v.$page);
    return pg;
  }
  if ('$bytes' in v) return figma.base64Decode(v.$bytes);
  if ('$font' in v) { const f = { family: v.$font[0], style: v.$font[1] }; await ensureFont(f); return f; }
  if ('$var' in v) {
    await localVars(ctx);
    const x = ctx.vars[v.$var];
    if (!x) throw new Error('нет переменной ' + v.$var);
    return x;
  }
  if ('$collection' in v) {
    await localVars(ctx);
    const c = ctx.cols[v.$collection];
    if (!c) throw new Error('нет набора переменных ' + v.$collection);
    return c;
  }
  if ('$mode' in v) {
    await localVars(ctx);
    const c = ctx.cols[v.$mode.collection];
    const m = c && c.modes.find(x => x.name === v.$mode.mode);
    if (!m) throw new Error('нет режима ' + JSON.stringify(v.$mode));
    return m.modeId;
  }
  if ('$paint' in v) return decPaint(v.$paint, ctx);
  const o = {};
  for (const k of Object.keys(v)) o[k] = await dec(v[k], ctx);
  return o;
}

async function decPaint(p, ctx) {
  let paint;
  if (p.gradient) {
    const g = p.gradient, a = (g.angle || 0) * Math.PI / 180, c = Math.cos(a), s = Math.sin(a);
    paint = {
      type: g.type || 'GRADIENT_LINEAR',
      gradientTransform: [[c, s, (1 - c - s) / 2], [-s, c, (1 + s - c) / 2]],
      gradientStops: g.stops.map(x => ({ position: x.pos, color: hexToRgba(x.color) })),
    };
  } else if (p.image) {
    paint = { type: 'IMAGE', scaleMode: p.scaleMode || 'FILL', imageHash: p.image };
  } else {
    const c = hexToRgba(p.color || '#000000');
    paint = { type: 'SOLID', color: rgbOf(c), opacity: p.opacity != null ? p.opacity : c.a };
  }
  if (p.visible === false) paint.visible = false;
  if (p.var) {
    await localVars(ctx);
    const variable = ctx.vars[p.var];
    if (!variable) throw new Error('нет переменной ' + p.var);
    paint = figma.variables.setBoundVariableForPaint(paint, 'color', variable);
  }
  return paint;
}

// ── разбор адреса ───────────────────────────────────────────────
// «figma.variables», «$ref.prop», «id:12:34», «page», «root», «page:Имя»
async function target(t, ctx) {
  if (t && typeof t === 'object') return dec(t, ctx);
  t = String(t);
  let base, rest = '';
  if (t.indexOf('id:') === 0) {
    const m = t.slice(3).match(/^([^.]+)(\..*)?$/);
    base = await nodeById(m[1]); rest = m[2] || '';
  } else if (t.indexOf('page:') === 0) {
    const m = t.slice(5).match(/^(.*?)(\.[a-zA-Z_].*)?$/);
    base = figma.root.children.find(p => p.name === m[1]);
    if (!base) throw new Error('нет страницы ' + m[1]);
    rest = m[2] || '';
  } else {
    const i = t.indexOf('.');
    const head = i < 0 ? t : t.slice(0, i);
    rest = i < 0 ? '' : t.slice(i);
    if (head === 'figma') base = figma;
    else if (head === 'root') base = figma.root;
    else if (head === 'page') base = figma.currentPage;
    else if (head.charAt(0) === '$') base = refGet(ctx, head.slice(1));
    else throw new Error('не понял адрес: ' + t);
  }
  if (!rest) return base;
  for (const k of rest.split('.').filter(Boolean)) {
    if (BLOCKED[k]) throw new Error('это трогать нельзя: ' + k);
    base = base[k];
    if (base === undefined) throw new Error('нет свойства ' + k + ' в ' + t);
  }
  return base;
}

function keep(ctx, name, value, store) {
  if (!name) return;
  ctx.reg[name] = value;
  if (store) STORE[name] = value;
}

// ── запись свойств ──────────────────────────────────────────────
// Шрифт и текст — первыми и с загрузкой: иначе Figma отказывает.
async function applyProps(node, props, ctx) {
  const keys = Object.keys(props || {});
  const order = k => (k === 'fontName' ? 0 : k === 'characters' ? 1 : k === 'textStyleId' ? 2 : 3);
  keys.sort((a, b) => order(a) - order(b));
  if (node.type === 'TEXT' && typeof node.characters === 'string') await fontsOfText(node);
  for (const k of keys) {
    if (BLOCKED[k]) throw new Error('это трогать нельзя: ' + k);
    const val = await dec(props[k], ctx);
    if (k === 'textStyleId' && node.setTextStyleIdAsync) { await node.setTextStyleIdAsync(val); continue; }
    if (k === 'fillStyleId' && node.setFillStyleIdAsync) { await node.setFillStyleIdAsync(val); continue; }
    if (k === 'effectStyleId' && node.setEffectStyleIdAsync) { await node.setEffectStyleIdAsync(val); continue; }
    node[k] = val;
  }
}

// ── операции ────────────────────────────────────────────────────
const OPS = {};

OPS.hello = async function () {
  return {
    version: VERSION,
    file: { name: figma.root.name, pages: figma.root.children.map(p => p.name),
            currentPage: figma.currentPage.name, editorType: figma.editorType },
    ops: Object.keys(OPS),
  };
};

OPS.get = async function (a, ctx) {
  const n = await target(a.target, ctx);
  if (!a.props) return ser(n, a.depth);
  const out = {};
  for (const k of a.props) out[k] = ser(n[k], a.depth);
  return out;
};

OPS.set = async function (a, ctx) {
  const n = await target(a.target, ctx);
  await applyProps(n, a.props || (a.prop ? { [a.prop]: a.value } : {}), ctx);
  return { ok: true };
};

OPS.call = async function (a, ctx) {
  const obj = await target(a.target, ctx);
  if (BLOCKED[a.method]) throw new Error('это вызывать нельзя: ' + a.method);
  const fn = obj[a.method];
  if (typeof fn !== 'function') throw new Error('нет метода ' + a.method);
  const args = [];
  for (const x of (a.args || [])) args.push(await dec(x, ctx));
  const res = await fn.apply(obj, args);
  if (isNode(res) && /^create/.test(a.method)) ctx.created.push(res);
  keep(ctx, a.as, res, a.keep);
  return a.quiet ? { ok: true } : ser(res, a.depth);
};

const CREATE = { FRAME: 'createFrame', TEXT: 'createText', RECTANGLE: 'createRectangle',
  ELLIPSE: 'createEllipse', LINE: 'createLine', POLYGON: 'createPolygon', STAR: 'createStar',
  VECTOR: 'createVector', COMPONENT: 'createComponent', SECTION: 'createSection',
  SLICE: 'createSlice', PAGE: 'createPage', SVG: 'createNodeFromSvg' };

async function build(spec, parent, ctx) {
  let n;
  if (spec.type === 'INSTANCE') {
    const comp = await dec(spec.component, ctx);
    n = comp.createInstance();
  } else if (spec.type === 'SVG') {
    n = figma.createNodeFromSvg(spec.svg);
  } else {
    const make = CREATE[spec.type];
    if (!make) throw new Error('неизвестный тип узла: ' + spec.type);
    n = figma[make]();
  }
  ctx.created.push(n);
  if (spec.name) n.name = spec.name;
  if (spec.resize && n.resize) n.resize(spec.resize[0], spec.resize[1]);
  await applyProps(n, spec.props, ctx);
  if (parent) {
    if (spec.index != null && parent.insertChild) parent.insertChild(spec.index, n);
    else parent.appendChild(n);
  }
  if (spec.after) await applyProps(n, spec.after, ctx);   // то, чему нужен родитель
  if (spec.as) keep(ctx, spec.as, n, spec.keep);
  for (const c of (spec.children || [])) await build(c, n, ctx);
  if (spec.afterChildren) await applyProps(n, spec.afterChildren, ctx);
  return n;
}

OPS.create = async function (a, ctx) {
  const parent = a.parent ? await target(a.parent, ctx) : null;
  const n = await build(a, parent, ctx);
  return ser(n);
};

OPS.find = async function (a, ctx) {
  const scope = a.scope || 'page';
  const roots = scope === 'file' ? figma.root.children.slice()
    : [scope === 'page' ? figma.currentPage : await target(scope, ctx)];
  const re = a.name ? new RegExp(a.name, a.flags || 'i') : null;
  const types = a.types && a.types.length ? a.types : null;
  const limit = a.limit || 200;
  const found = [];
  const test = n => (!types || types.indexOf(n.type) >= 0) && (!re || re.test(n.name || ''))
    && (!a.where || Object.keys(a.where).every(k => JSON.stringify(ser(n[k])) === JSON.stringify(a.where[k])));
  for (const r of roots) {
    if (!r.findAll) continue;
    for (const n of r.findAll(test)) {
      if (found.length >= limit) break;
      found.push(a.fields ? Object.assign({ id: n.id, type: n.type, name: n.name },
        Object.fromEntries(a.fields.map(k => [k, ser(n[k])]))) : ser(n));
    }
  }
  const out = { count: found.length, truncated: found.length >= limit, nodes: found };
  // Список страниц — только по запросу: он есть в hello и раздувает каждый ответ.
  if (a.pages) out.pages = figma.root.children.map(p => p.name);
  return out;
};

OPS.tree = async function (a, ctx) {
  const root = a.target ? await target(a.target, ctx) : figma.currentPage;
  const fields = a.fields || ['x', 'y', 'width', 'height'];
  let budget = a.limit || 2000;
  const walk = (n, d) => {
    if (budget-- <= 0) return { id: n.id, type: n.type, name: n.name, truncated: true };
    const o = { id: n.id, type: n.type, name: n.name };
    for (const k of fields) if (k in n) { const s = ser(n[k], 3); if (s !== undefined) o[k] = s; }
    if (n.type === 'TEXT' && !a.noText) o.characters = n.characters;
    if ('children' in n && d > 0) o.children = n.children.map(c => walk(c, d - 1));
    return o;
  };
  return walk(root, a.depth == null ? 2 : a.depth);
};

OPS.export = async function (a, ctx) {
  const list = Array.isArray(a.targets) ? a.targets : [a.target];
  const out = [];
  for (const t of list) {
    const n = await target(t, ctx);
    const format = a.format || 'PNG';
    const settings = { format };
    if (format !== 'SVG' && format !== 'PDF') {
      settings.constraint = { type: 'SCALE', value: a.scale || 1 };
    }
    out.push({ id: n.id, name: n.name, format, bytes: figma.base64Encode(await n.exportAsync(settings)) });
  }
  return out;
};

OPS.checkpoint = async function (a) {
  if (!figma.saveVersionHistoryAsync) throw new Error('эта версия Figma не умеет сохранять версии');
  const v = await figma.saveVersionHistoryAsync(a.title || 'Контрольная точка', a.description || '');
  return { id: v && v.id };
};

OPS.select = async function (a, ctx) {
  const nodes = [];
  for (const t of (a.targets || [a.target])) nodes.push(await target(t, ctx));
  const page = nodes.length && nodes[0].parent && nodes[0].type !== 'PAGE'
    ? (function up(n) { while (n && n.type !== 'PAGE') n = n.parent; return n; })(nodes[0]) : null;
  if (page && figma.currentPage !== page) {
    if (figma.setCurrentPageAsync) await figma.setCurrentPageAsync(page); else figma.currentPage = page;
  }
  figma.currentPage.selection = nodes;
  if (a.show !== false) figma.viewport.scrollAndZoomIntoView(nodes);
  return { selected: nodes.length };
};

OPS.batch = async function (a, ctx) {
  const results = [];
  try {
    for (let i = 0; i < (a.steps || []).length; i++) {
      const step = a.steps[i];
      const fn = OPS[step.do || step.op];
      if (!fn || step.do === 'batch') throw new Error('шаг ' + i + ': неизвестная операция ' + (step.do || step.op));
      try { results.push(await fn(step, ctx)); }
      catch (e) { throw new Error('шаг ' + i + ' (' + (step.do || step.op) + '): ' + ((e && e.message) || e)); }
    }
  } catch (e) {
    if (a.atomic) {
      // Откат: всё, что создано этим заданием, удаляем. Правки существующих узлов
      // не откатываются — для них есть контрольная точка.
      for (const n of ctx.created.slice().reverse()) { try { if (!n.removed) n.remove(); } catch (_) {} }
    }
    throw e;
  }
  return a.quiet ? { done: results.length } : results;
};

// ── связь с окном плагина ───────────────────────────────────────
async function run(job) {
  const fn = OPS[job.op];
  if (!fn) throw new Error('неизвестная операция: ' + job.op + '. Доступны: ' + Object.keys(OPS).join(', '));
  return ser(await fn(job.args || {}, newCtx()), 8);
}

figma.ui.onmessage = async (m) => {
  if (m.type === 'job') {
    try {
      const result = await run(m);
      figma.ui.postMessage({ type: 'job-result', id: m.id, ok: true, result });
    } catch (e) {
      figma.ui.postMessage({ type: 'job-result', id: m.id, ok: false, error: String((e && e.message) || e) });
    }
  } else if (m.type === 'hello') {
    figma.ui.postMessage({ type: 'hello', info: await OPS.hello() });
  } else if (m.type === 'load') {
    const [token, url, mini] = await Promise.all([
      figma.clientStorage.getAsync('token'), figma.clientStorage.getAsync('url'),
      figma.clientStorage.getAsync('mini')]);
    figma.ui.postMessage({ type: 'loaded', token: token || '', url: url || '', mini: !!mini });
  } else if (m.type === 'save') {
    await figma.clientStorage.setAsync('token', m.token || '');
    if (m.url) await figma.clientStorage.setAsync('url', m.url);
  } else if (m.type === 'save-mini') {
    await figma.clientStorage.setAsync('mini', !!m.mini);
  } else if (m.type === 'resize') {
    figma.ui.resize(m.w, m.h);
  }
};
