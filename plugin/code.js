// Cappy Bridge — универсальный мост между агентом и открытым файлом Figma.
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
//   spec        всё для вёрстки узла 1 к 1: лейаут, размеры, заливки, текст, токены и стили
//   selection   что выделено в Figma: id, тип, имя, размеры
//   tokens      переменные по наборам и режимам, текстовые стили, тени, стили заливок
//   export      PNG / JPG / SVG / PDF узла в base64
//   checkpoint  именованная версия в истории файла (точка отката)
//   select      выделить узлы и показать их
//   execute     JavaScript агента: async-функция с figma и помощниками $ (см. ниже),
//               при ошибке удаляет всё созданное
//   batch       несколько шагов подряд (внутреннее: им пользуется figma_build)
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

// Аккаунт Figma — только для показа; без разрешения currentuser (старый manifest) — null.
function currentUser() {
  try { const u = figma.currentUser; return u ? { id: u.id, name: u.name } : null; } catch (_) { return null; }
}

OPS.hello = async function () {
  return {
    version: VERSION,
    file: { name: figma.root.name, pages: figma.root.children.map(p => p.name),
            currentPage: figma.currentPage.name, editorType: figma.editorType },
    user: currentUser(),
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

// Поля узла для find. Некоторые геттеры Figma бросают ошибку (например, свойства сломанного
// набора компонентов) — такое поле пропускаем, а не роняем весь поиск.
function readFields(n, fields) {
  const o = {};
  for (const k of fields) {
    try { o[k] = ser(n[k]); } catch (e) { (o.$errors = o.$errors || {})[k] = String((e && e.message) || e); }
  }
  return o;
}

OPS.find = async function (a, ctx) {
  const scope = a.scope || 'page';
  const roots = scope === 'file' ? figma.root.children.slice()
    : [scope === 'page' ? figma.currentPage : await target(scope, ctx)];
  const re = a.name ? new RegExp(a.name, a.flags || 'i') : null;
  const types = a.types && a.types.length ? a.types : null;
  const limit = a.limit || 200;
  const found = [];
  let total = 0;
  const test = n => (!types || types.indexOf(n.type) >= 0) && (!re || re.test(n.name || ''))
    && (!a.where || Object.keys(a.where).every(k => JSON.stringify(ser(n[k])) === JSON.stringify(a.where[k])));
  for (const r of roots) {
    if (!r.findAll) continue;
    // По типам Figma ищет сама и намного быстрее, чем обходом с проверкой каждого узла.
    const candidates = types && r.findAllWithCriteria ? r.findAllWithCriteria({ types }).filter(test) : r.findAll(test);
    total += candidates.length;
    for (const n of candidates) {
      if (found.length >= limit) break;
      // Коротко по умолчанию: id, тип, имя (и родитель — чтобы различать одноимённые).
      // Остальное — по fields или full: true.
      const brief = { id: n.id, type: n.type, name: n.name };
      if (n.parent && n.parent.type !== 'PAGE') brief.parent = n.parent.name;
      found.push(a.fields ? Object.assign(brief, readFields(n, a.fields)) : a.full ? ser(n) : brief);
    }
  }
  const out = { count: found.length, total, nodes: found };
  if (total > found.length) {
    out.truncated = 'показано ' + found.length + ' из ' + total +
      ' — сузьте scope, name или types, либо поднимите limit';
  }
  // Список страниц — только по запросу: он есть в hello и раздувает каждый ответ.
  if (a.pages) out.pages = figma.root.children.map(p => p.name);
  return out;
};

OPS.tree = async function (a, ctx) {
  const root = a.target ? await target(a.target, ctx) : figma.currentPage;
  // brief: только id, тип, имя и начало текста — чтобы быстро понять структуру.
  const fields = a.fields || (a.brief ? [] : ['x', 'y', 'width', 'height']);
  const limit = a.limit || 2000;
  let budget = limit, cut = 0;
  const walk = (n, d) => {
    if (budget-- <= 0) { cut++; return null; }
    const o = { id: n.id, type: n.type, name: n.name };
    for (const k of fields) if (k in n) { const s = ser(n[k], 3); if (s !== undefined) o[k] = s; }
    if (n.type === 'TEXT' && !a.noText) {
      o.characters = a.brief && n.characters.length > 60 ? n.characters.slice(0, 60) + '…' : n.characters;
    }
    if ('children' in n && n.children.length) {
      // Глубже depth не идём, но говорим, сколько там детей: агент решит, раскрывать ли.
      if (d > 0) o.children = n.children.map(c => walk(c, d - 1)).filter(Boolean);
      else o.childCount = n.children.length;
    }
    return o;
  };
  const out = walk(root, a.depth == null ? 2 : a.depth);
  if (cut) out.truncated = 'узлов больше limit (' + limit + '), ' + cut + ' не показано — возьмите узел глубже как target, уменьшите depth или поднимите limit';
  return out;
};

// ── spec: всё для вёрстки узла 1 к 1 ────────────────────────────
// Отдаёт дерево с тем, что нужно коду: авто-лейаут, размеры, заливки, обводки, радиусы,
// тени, текст. Где значение привязано к переменной или стилю — отдаёт его имя рядом
// с числом (vars / style), чтобы в коде были токены, а не голые значения.
// Значения по умолчанию опускаются. Иконки (узлы только из векторов) не раскрываются:
// у них asset: "svg" — их выгружают через export.

const hex2 = x => Math.round(x * 255).toString(16).padStart(2, '0');
const hexOf = (c, a) => '#' + hex2(c.r) + hex2(c.g) + hex2(c.b) + (a != null && a < 1 ? hex2(a) : '');
const r2 = v => typeof v === 'number' ? Math.round(v * 100) / 100 : v;

async function varName(id, cache) {
  if (!id) return undefined;
  if (id in cache.vars) return cache.vars[id];
  let name = null;
  try {
    const v = await figma.variables.getVariableByIdAsync(id);
    if (v) {
      const col = await figma.variables.getVariableCollectionByIdAsync(v.variableCollectionId);
      name = (col ? col.name + '::' : '') + v.name;
    }
  } catch (_) {}
  return (cache.vars[id] = name);
}

async function styleName(id, cache) {
  if (!id || typeof id !== 'string') return undefined;
  if (id in cache.styles) return cache.styles[id];
  let name = null;
  try {
    const s = figma.getStyleByIdAsync ? await figma.getStyleByIdAsync(id) : figma.getStyleById(id);
    name = s ? s.name : null;
  } catch (_) {}
  return (cache.styles[id] = name);
}

async function specPaints(paints, cache) {
  if (!Array.isArray(paints)) return paints === figma.mixed ? '$mixed' : undefined;
  const out = [];
  for (const p of paints) {
    if (p.visible === false) continue;
    const o = { type: p.type };
    if (p.type === 'SOLID') {
      o.color = hexOf(p.color, p.opacity);
      delete o.type;
    } else if (p.type.indexOf('GRADIENT') === 0) {
      o.stops = p.gradientStops.map(s => ({ pos: r2(s.position), color: hexOf(s.color, s.color.a) }));
      o.transform = p.gradientTransform;
    } else if (p.type === 'IMAGE') {
      o.image = p.imageHash; o.scaleMode = p.scaleMode;
    }
    if (p.opacity != null && p.opacity < 1 && p.type !== 'SOLID') o.opacity = r2(p.opacity);
    if (p.blendMode && p.blendMode !== 'NORMAL') o.blend = p.blendMode;
    const bv = p.boundVariables && p.boundVariables.color;
    if (bv) o.var = await varName(bv.id, cache);
    out.push(o);
  }
  return out.length ? out : undefined;
}

async function specEffects(effects, cache) {
  const out = [];
  for (const e of effects || []) {
    if (e.visible === false) continue;
    const o = { type: e.type };
    if (e.type === 'DROP_SHADOW' || e.type === 'INNER_SHADOW') {
      o.color = hexOf(e.color, e.color.a);
      o.x = r2(e.offset.x); o.y = r2(e.offset.y); o.blur = r2(e.radius);
      if (e.spread) o.spread = r2(e.spread);
    } else {
      o.radius = r2(e.radius);
    }
    if (e.boundVariables) {
      const vs = {};
      for (const k in e.boundVariables) vs[k] = await varName(e.boundVariables[k].id, cache);
      o.vars = vs;
    }
    out.push(o);
  }
  return out.length ? out : undefined;
}

const isVectorish = n => ['VECTOR', 'BOOLEAN_OPERATION', 'STAR', 'POLYGON', 'LINE', 'ELLIPSE'].indexOf(n.type) >= 0;
function isIcon(n) {
  if (isVectorish(n) && n.type !== 'ELLIPSE') return true;
  if (!('children' in n) || !n.children.length) return false;
  if (n.type === 'TEXT' || ('layoutMode' in n && n.layoutMode !== 'NONE')) return false;
  if ('fills' in n && Array.isArray(n.fills) && n.fills.some(p => p.visible !== false && p.type === 'IMAGE')) return false;
  return n.children.every(c => isVectorish(c) || isIcon(c));
}

async function specText(n, cache) {
  const t = { chars: n.characters };
  const segs = n.getStyledTextSegments(['fontName', 'fontSize', 'fontWeight', 'lineHeight', 'letterSpacing',
    'fills', 'textCase', 'textDecoration', 'textStyleId', 'fillStyleId', 'boundVariables']);
  const one = async s => {
    const o = { font: s.fontName.family, style: s.fontName.style, weight: s.fontWeight, size: r2(s.fontSize) };
    if (s.lineHeight && s.lineHeight.unit !== 'AUTO') o.lineHeight = s.lineHeight.unit === 'PIXELS' ? r2(s.lineHeight.value) : r2(s.lineHeight.value) + '%';
    if (s.letterSpacing && s.letterSpacing.value) o.letterSpacing = s.letterSpacing.unit === 'PIXELS' ? r2(s.letterSpacing.value) : r2(s.letterSpacing.value) + '%';
    if (s.textCase && s.textCase !== 'ORIGINAL') o.case = s.textCase;
    if (s.textDecoration && s.textDecoration !== 'NONE') o.decoration = s.textDecoration;
    const fills = await specPaints(s.fills, cache);
    if (fills) o.color = fills.length === 1 && fills[0].color ? (fills[0].var ? { value: fills[0].color, var: fills[0].var } : fills[0].color) : fills;
    const ts = await styleName(s.textStyleId, cache); if (ts) o.textStyle = ts;
    const fs = await styleName(s.fillStyleId, cache); if (fs) o.fillStyle = fs;
    if (s.boundVariables) {
      const vs = {};
      for (const k in s.boundVariables) { const b = s.boundVariables[k]; vs[k] = await varName((Array.isArray(b) ? b[0] : b).id, cache); }
      if (Object.keys(vs).length) o.vars = vs;
    }
    return o;
  };
  if (segs.length === 1) Object.assign(t, await one(segs[0]));
  else { t.runs = []; for (const s of segs) t.runs.push(Object.assign({ start: s.start, end: s.end }, await one(s))); }
  // «Auto» в Figma — высота строки по метрикам шрифта; в CSS «normal» даёт другое число.
  // Отдаём фактическую высоту строки в px: высота узла / число строк.
  const autoLH = (o) => {
    if (o.lineHeight != null || !o.size) return;
    const lines = Math.max(1, Math.round(n.height / (o.size * 1.2)));
    o.lineHeight = r2(n.height / lines); o.lineHeightAuto = true;
  };
  if (t.runs) { const sizes = new Set(t.runs.map(r => r.size)); if (sizes.size === 1) t.runs.forEach(autoLH); }
  else autoLH(t);
  t.align = n.textAlignHorizontal;
  if (n.textAlignVertical !== 'TOP') t.alignV = n.textAlignVertical;
  if (n.textAutoResize !== 'NONE') t.autoResize = n.textAutoResize;
  if (n.textTruncation === 'ENDING') t.truncate = n.maxLines || true;
  return t;
}

async function specNode(n, depth, cache, parentAuto) {
  if (cache.budget-- <= 0) return { id: n.id, name: n.name, truncated: true };
  const o = { id: n.id, name: n.name, type: n.type };
  if (n.type === 'INSTANCE') {
    const mc = n.getMainComponentAsync ? await n.getMainComponentAsync() : n.mainComponent;
    if (mc) o.component = mc.parent && mc.parent.type === 'COMPONENT_SET' ? mc.parent.name + ' / ' + mc.name : mc.name;
    const props = {};
    for (const k in (n.componentProperties || {})) props[k.split('#')[0]] = n.componentProperties[k].value;
    if (Object.keys(props).length) o.props = props;
  }
  o.w = r2(n.width); o.h = r2(n.height);
  const absolute = n.layoutPositioning === 'ABSOLUTE';
  if (!parentAuto || absolute) { o.x = r2(n.x); o.y = r2(n.y); }
  if (absolute) o.absolute = true;
  if (parentAuto || ('layoutMode' in n && n.layoutMode !== 'NONE')) {
    if (n.layoutSizingHorizontal) o.sizeH = n.layoutSizingHorizontal;
    if (n.layoutSizingVertical) o.sizeV = n.layoutSizingVertical;
  }
  for (const k of ['minWidth', 'maxWidth', 'minHeight', 'maxHeight']) if (n[k] != null) o[k] = r2(n[k]);
  if (n.rotation) o.rotation = r2(n.rotation);

  const vars = {};
  if (n.boundVariables) {
    for (const k in n.boundVariables) {
      if (k === 'fills' || k === 'strokes' || k === 'effects' || k === 'textRangeFills') continue;
      const b = n.boundVariables[k];
      const name = await varName((Array.isArray(b) ? b[0] : b).id, cache);
      if (name) vars[k] = name;
    }
  }

  if ('layoutMode' in n && n.layoutMode !== 'NONE') {
    const L = { dir: n.layoutMode === 'HORIZONTAL' ? 'row' : 'column' };
    if (n.layoutWrap === 'WRAP') { L.wrap = true; if (n.counterAxisSpacing) L.rowGap = r2(n.counterAxisSpacing); }
    // По умолчанию: gap 0, justify MIN, align MIN — такие поля не отдаём.
    if (n.primaryAxisAlignItems === 'SPACE_BETWEEN') L.gap = 'auto';
    else if (n.itemSpacing) L.gap = r2(n.itemSpacing);
    const pad = [n.paddingTop, n.paddingRight, n.paddingBottom, n.paddingLeft].map(r2);
    if (pad.some(Boolean)) L.padding = pad;
    if (n.primaryAxisAlignItems !== 'MIN' && n.primaryAxisAlignItems !== 'SPACE_BETWEEN') L.justify = n.primaryAxisAlignItems;
    if (n.counterAxisAlignItems !== 'MIN') L.align = n.counterAxisAlignItems;
    if (n.itemReverseZIndex) L.reverseZ = true;
    o.layout = L;
  }
  if (parentAuto && n.layoutAlign === 'STRETCH') o.stretch = true;
  if (parentAuto && n.layoutGrow) o.grow = n.layoutGrow;

  if ('fills' in n && n.type !== 'TEXT') { const f = await specPaints(n.fills, cache); if (f) o.fills = f; }
  if ('strokes' in n) {
    const s = await specPaints(n.strokes, cache);
    if (s) {
      o.strokes = s;
      const w = n.strokeWeight;
      o.strokeWeight = w === figma.mixed ? [n.strokeTopWeight, n.strokeRightWeight, n.strokeBottomWeight, n.strokeLeftWeight].map(r2) : r2(w);
      o.strokeAlign = n.strokeAlign;
      if (n.dashPattern && n.dashPattern.length) o.dash = n.dashPattern;
      // Обводка входит в размер рамки (в коде — border, а не тень).
      if (n.strokesIncludedInLayout) o.strokesInLayout = true;
    }
  }
  if ('cornerRadius' in n) {
    if (n.cornerRadius === figma.mixed) o.radius = [n.topLeftRadius, n.topRightRadius, n.bottomRightRadius, n.bottomLeftRadius].map(r2);
    else if (n.cornerRadius) o.radius = r2(n.cornerRadius);
  }
  if ('effects' in n) { const e = await specEffects(n.effects, cache); if (e) o.effects = e; }
  if (n.opacity != null && n.opacity < 1) o.opacity = r2(n.opacity);
  if (n.blendMode && n.blendMode !== 'PASS_THROUGH' && n.blendMode !== 'NORMAL') o.blend = n.blendMode;
  if (n.clipsContent) o.clip = true;

  const styles = {};
  for (const [k, id] of [['fill', n.fillStyleId], ['stroke', n.strokeStyleId], ['effect', n.effectStyleId], ['grid', n.gridStyleId]]) {
    const s = await styleName(id, cache); if (s) styles[k] = s;
  }
  if (Object.keys(styles).length) o.style = styles;

  if (n.type === 'TEXT') o.text = await specText(n, cache);

  if (isIcon(n)) { o.asset = 'svg'; if (Object.keys(vars).length) o.vars = vars; return o; }
  if ('fills' in n && Array.isArray(n.fills) && n.fills.some(p => p.visible !== false && p.type === 'IMAGE')) o.asset = 'image';
  if (Object.keys(vars).length) o.vars = vars;

  if ('children' in n && n.children.length) {
    const kids = n.children.filter(c => cache.hidden || c.visible !== false);
    if (depth > 0) {
      const auto = 'layoutMode' in n && n.layoutMode !== 'NONE';
      o.children = [];
      for (const c of kids) o.children.push(await specNode(c, depth - 1, cache, auto));
    } else {
      o.childCount = kids.length;
    }
  }
  return o;
}

OPS.spec = async function (a, ctx) {
  const n = a.target ? await target(a.target, ctx) : null;
  if (!n) throw new Error('spec: нужен target — узел, который верстаем');
  const cache = { vars: {}, styles: {}, budget: a.limit || 800, hidden: !!a.hidden };
  const parentAuto = n.parent && 'layoutMode' in n.parent && n.parent.layoutMode !== 'NONE';
  const out = await specNode(n, a.depth == null ? 20 : a.depth, cache, parentAuto);
  if (cache.budget < 0) out.truncated = 'узлов больше limit — сузьте target или поднимите limit';
  return out;
};
OPS.spec.raw = true;

// ── selection: что выделено в Figma ─────────────────────────────
OPS.selection = async function () {
  const sel = figma.currentPage.selection;
  return {
    page: figma.currentPage.name,
    count: sel.length,
    nodes: sel.map(n => ({ id: n.id, type: n.type, name: n.name, w: r2(n.width), h: r2(n.height),
      x: r2(n.x), y: r2(n.y), parent: n.parent && n.parent.type !== 'PAGE' ? n.parent.name : null })),
  };
};
OPS.selection.raw = true;

// ── tokens: переменные и стили файла ────────────────────────────
// Значения переменных по режимам; ссылка на другую переменную — {alias: "Набор::имя"}.
const WEIGHTS = [['thin', 100], ['hairline', 100], ['extralight', 200], ['ultralight', 200], ['light', 300],
  ['regular', 400], ['normal', 400], ['book', 400], ['medium', 500], ['semibold', 600], ['demibold', 600],
  ['extrabold', 800], ['ultrabold', 800], ['bold', 700], ['black', 900], ['heavy', 900]];
function weightOf(style) {
  const s = String(style).toLowerCase().replace(/[\s_-]/g, '').replace('italic', '');
  for (const [k, w] of WEIGHTS) if (s === k) return w;
  for (const [k, w] of WEIGHTS) if (s.indexOf(k) >= 0) return w;
  return 400;
}

async function tokenValue(v, cache) {
  if (v && typeof v === 'object' && v.type === 'VARIABLE_ALIAS') return { alias: await varName(v.id, cache) };
  if (v && typeof v === 'object' && 'r' in v) return hexOf(v, v.a);
  return typeof v === 'number' ? r2(v) : v;
}

OPS.tokens = async function () {
  const cache = { vars: {}, styles: {} };
  const out = { collections: [], textStyles: [], effectStyles: [], paintStyles: [] };
  const cols = await figma.variables.getLocalVariableCollectionsAsync();
  const all = await figma.variables.getLocalVariablesAsync();
  for (const c of cols) {
    const col = { name: c.name, modes: c.modes.map(m => m.name), variables: [] };
    for (const id of c.variableIds) {
      const v = all.find(x => x.id === id);
      if (!v) continue;
      const values = {};
      for (const m of c.modes) values[m.name] = await tokenValue(v.valuesByMode[m.modeId], cache);
      const o = { name: v.name, type: v.resolvedType, values };
      if (v.scopes && v.scopes.length && v.scopes[0] !== 'ALL_SCOPES') o.scopes = v.scopes;
      if (v.description) o.description = v.description;
      col.variables.push(o);
    }
    out.collections.push(col);
  }
  for (const s of await figma.getLocalTextStylesAsync()) {
    const o = { name: s.name, font: s.fontName.family, style: s.fontName.style, weight: weightOf(s.fontName.style),
      size: r2(s.fontSize) };
    if (s.lineHeight && s.lineHeight.unit !== 'AUTO') o.lineHeight = s.lineHeight.unit === 'PIXELS' ? r2(s.lineHeight.value) : r2(s.lineHeight.value) + '%';
    if (s.letterSpacing && s.letterSpacing.value) o.letterSpacing = s.letterSpacing.unit === 'PIXELS' ? r2(s.letterSpacing.value) : r2(s.letterSpacing.value) + '%';
    if (s.textCase && s.textCase !== 'ORIGINAL') o.case = s.textCase;
    if (s.textDecoration && s.textDecoration !== 'NONE') o.decoration = s.textDecoration;
    if (s.boundVariables) {
      const vs = {};
      for (const k in s.boundVariables) { const b = s.boundVariables[k]; vs[k] = await varName((Array.isArray(b) ? b[0] : b).id, cache); }
      if (Object.keys(vs).length) o.vars = vs;
    }
    out.textStyles.push(o);
  }
  for (const s of await figma.getLocalEffectStylesAsync()) {
    out.effectStyles.push({ name: s.name, effects: await specEffects(s.effects, cache) || [] });
  }
  for (const s of await figma.getLocalPaintStylesAsync()) {
    out.paintStyles.push({ name: s.name, paints: await specPaints(s.paints, cache) || [] });
  }
  return out;
};
OPS.tokens.raw = true;

OPS.tree.raw = true;   // дерево уже собрано из ser по полям; общий ser обрезал бы глубину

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

// ── execute: код агента ─────────────────────────────────────────
// Агент присылает тело async-функции. В ней доступны figma и помощники $:
//   $.node(id)                    узел по id
//   $.find(name, scope?)          узлы по имени (строка — точное, /regexp/ — шаблон), scope — узел
//   $.paint({color|gradient|image, var?})  заливка, как {"$paint": ...}
//   $.rgb("#hex")  $.rgba("#hex8")         цвет
//   $.variable("Набор::имя")  $.collection("имя")  $.font("Inter", "Bold")
//   $.spec(узел, {depth, limit})  всё для вёрстки узла, как операция spec
//   $.selection()                 выделенные узлы
//   $.store                       объект, который живёт между вызовами
// Что вернул код — то и ответ (узлы превращаются в {id, type, name}).
const MAX_RESULT = 200000;
const EXECUTE_SECONDS = 60;   // фиксированный предел: код дольше — ошибка и откат созданного

function trackingFigma(created, state) {
  // Всё, что создано через figma.create*, запоминаем, чтобы удалить при ошибке.
  // Proxy Figma не разрешает (свойства figma неизменяемые), поэтому — наследник figma
  // со своими create* и закрытыми служебными методами.
  const wrapper = Object.create(figma);
  for (const key of Object.getOwnPropertyNames(figma).concat(Object.getOwnPropertyNames(Object.getPrototypeOf(figma)))) {
    if (BLOCKED[key]) {
      Object.defineProperty(wrapper, key, { get() { throw new Error('это трогать нельзя: ' + key); } });
    } else if (key.indexOf('create') === 0 && typeof figma[key] === 'function') {
      const original = figma[key];
      // Свойства figma только для чтения: обычным присваиванием их не перекрыть.
      Object.defineProperty(wrapper, key, { value(...args) {
        if (state.expired) throw new Error('время вышло');
        const result = original.apply(figma, args);
        if (isNode(result)) created.push(result);
        return result;
      } });
    }
  }
  return wrapper;
}

function helpers(ctx) {
  return {
    node: id => nodeById(String(id).replace(/^id:/, '')),
    find: (name, scope) => {
      const root = scope || figma.currentPage;
      const test = name instanceof RegExp ? n => name.test(n.name) : n => n.name === name;
      return root.findAll ? root.findAll(test) : [];
    },
    paint: spec => decPaint(spec, ctx),
    rgb: hex => rgbOf(hexToRgba(hex)),
    rgba: hex => hexToRgba(hex),
    variable: name => dec({ $var: name }, ctx),
    collection: name => dec({ $collection: name }, ctx),
    font: async (family, style) => { const f = { family, style: style || 'Regular' }; await ensureFont(f); return f; },
    spec: (node, options) => OPS.spec(Object.assign({}, options, { target: 'id:' + node.id }), ctx),
    selection: () => figma.currentPage.selection.slice(),
    store: STORE,
  };
}

OPS.execute = async function (a, ctx) {
  if (typeof a.code !== 'string' || !a.code.trim()) throw new Error('нужен code — тело async-функции');
  let program;
  try {
    const AsyncFunction = Object.getPrototypeOf(async function () {}).constructor;
    program = new AsyncFunction('figma', '$', a.code);
  } catch (e) {
    throw new Error('код не разобрался: ' + ((e && e.message) || e));
  }
  const created = [];
  const state = { expired: false };
  let timer;
  const deadline = new Promise((_, reject) => {
    timer = setTimeout(() => {
      // Остановить чужой код Figma не даёт: помечаем время вышедшим — дальше create* падают.
      state.expired = true;
      reject(new Error('код работал дольше ' + EXECUTE_SECONDS + ' с — остановлен'));
    }, EXECUTE_SECONDS * 1000);
  });
  let result;
  try {
    result = await Promise.race([program(trackingFigma(created, state), helpers(ctx)), deadline]);
    clearTimeout(timer);
  } catch (e) {
    clearTimeout(timer);
    for (const n of created.slice().reverse()) { try { if (!n.removed) n.remove(); } catch (_) {} }
    const where = e && e.stack ? '\n' + String(e.stack).split('\n').slice(0, 4).join('\n') : '';
    throw new Error('ошибка в коде: ' + ((e && e.message) || e) +
      (created.length ? ' (созданное удалено: ' + created.length + ')' : '') + where);
  }
  const out = ser(result, a.depth || 6);
  const size = JSON.stringify(out === undefined ? null : out).length;
  if (size > MAX_RESULT) throw new Error('ответ слишком большой (' + size + ' символов) — верните из кода меньше данных');
  return out === undefined ? null : out;
};
OPS.execute.raw = true;

// ── связь с окном плагина ───────────────────────────────────────
async function run(job) {
  const fn = OPS[job.op];
  if (!fn) throw new Error('неизвестная операция: ' + job.op + '. Доступны: ' + Object.keys(OPS).join(', '));
  const res = await fn(job.args || {}, newCtx());
  // spec отдаёт готовый JSON любой глубины — ser с ограничением глубины обрезал бы дерево.
  return fn.raw ? res : ser(res, 8);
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
