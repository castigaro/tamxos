'use strict';
// Editor features over the index: symbols, completion, hover, definition and signature help.

const path = require('path');
const { lex, KEYWORDS, KEYWORD_SET } = require('./lexer');
const { parseType, typeToString, lineText, procAt, asmBodyAt, Cursor } = require('./parser');
const B = require('./builtins');

const T_U64 = { k: 'name', name: 'u64' };
const T_U8 = { k: 'name', name: 'u8' };
const T_BOOL = { k: 'name', name: 'bool' };
const T_STR = { k: 'name', name: 'str' };

const STR_FIELDS = [
  { kind: 'field', name: 'len', parent: 'str', typeText: 'u64', type: T_U64, doc: 'The length of the string in bytes.', builtin: true },
  { kind: 'field', name: 'bytes', parent: 'str', typeText: '[u8; 0]', type: { k: 'array', of: T_U8, len: '0' }, doc: 'The bytes of the string; `s.bytes[i]` is not bounds-checked, `&s.bytes[0]` points at the first byte.', builtin: true },
];

const COMPARISONS = new Set(['==', '!=', '<', '<=', '>', '>=']);
const PROC_KINDS = new Set(['proc', 'asm proc', 'handler']);

// Wraps a token slice in a cursor that ends with an eof token.
function cursorOver(toks, start = 0) {
  const list = toks.slice(start);
  list.push({ t: 'eof', v: '', line: 0, col: 0, end: 0 });
  return new Cursor(list);
}

// Lexes the start of a line up to a column and tells whether that column lies in a comment or a string.
function prefixState(lineStr, ch, line = 0) {
  const lx = lex(lineStr.slice(0, ch));
  const toks = lx.toks.filter((t) => t.t !== 'nl' && t.t !== 'eof');
  for (const t of toks) t.line = line;
  const last = toks[toks.length - 1];
  return {
    toks,
    inComment: lx.comments.length > 0,
    inString: !!last && (last.t === 'str' || last.t === 'char') && last.unterminated,
    last,
  };
}

function wordAt(lineStr, ch) {
  let s = ch;
  let e = ch;
  while (s > 0 && /[A-Za-z0-9_]/.test(lineStr[s - 1])) s--;
  while (e < lineStr.length && /[A-Za-z0-9_]/.test(lineStr[e])) e++;
  if (s === e) return null;
  const word = lineStr.slice(s, e);
  if (/^[0-9]/.test(word)) return null;
  return { word, start: s, end: e };
}

function makeCtx(index, file, line) {
  const info = index.info(file);
  if (!info) return null;
  return { index, file, info, vis: index.visible(file), proc: procAt(info, line), line, depth: 0 };
}

// The local, loop variable, case binding or parameter of the current procedure that a name refers to at a position.
function findLocal(ctx, name, line, col) {
  const p = ctx.proc;
  if (!p) return null;
  let best = null;
  for (const l of p.locals || []) {
    if (l.name !== name) continue;
    if (l.line < line || (l.line === line && l.col < col)) {
      if (!best || l.line > best.line || (l.line === best.line && l.col > best.col)) best = l;
    }
  }
  return best || (p.params || []).find((q) => q.name === name) || null;
}

function globalValue(ctx, name) {
  const l = ctx.vis.values.get(name);
  return l && l.length ? l[0] : null;
}

function globalType(ctx, name) {
  const l = ctx.vis.types.get(name);
  return l && l.length ? l[0] : null;
}

function stripSecret(t) {
  while (t && t.k === 'secret') t = t.of;
  return t;
}

// The record or union a type names, directly or through one pointer.
function compoundOf(ctx, t) {
  t = stripSecret(t);
  if (t && t.k === 'ptr') t = stripSecret(t.to);
  if (!t || t.k !== 'name') return null;
  const d = globalType(ctx, t.name);
  return d && (d.kind === 'record' || d.kind === 'union') ? d : null;
}

function isStr(t) {
  t = stripSecret(t);
  if (t && t.k === 'ptr') t = stripSecret(t.to);
  return !!t && t.k === 'name' && t.name === 'str';
}

// The fields that `x.` offers for a value of type t.
function fieldsOf(ctx, t) {
  if (isStr(t)) return STR_FIELDS;
  const r = compoundOf(ctx, t);
  return r && r.kind === 'record' ? r.fields : [];
}

function unionCase(ctx, caseName) {
  for (const list of ctx.vis.types.values()) {
    for (const d of list) {
      if (d.kind !== 'union') continue;
      const c = d.cases.find((x) => x.name === caseName);
      if (c) return c;
    }
  }
  return null;
}

function closeOf(toks, k, end) {
  let d = 0;
  for (let j = k; j < end; j++) {
    const v = toks[j].t === 'punct' ? toks[j].v : '';
    if (v === '(' || v === '[') d++;
    else if (v === ')' || v === ']') {
      d--;
      if (d === 0) return j;
    }
  }
  return -1;
}

function openerOf(toks, k) {
  let d = 0;
  for (let j = k; j >= 0; j--) {
    const v = toks[j].t === 'punct' ? toks[j].v : '';
    if (v === ')' || v === ']') d++;
    else if (v === '(' || v === '[') {
      d--;
      if (d === 0) return j;
    }
  }
  return -1;
}

// Parses a postfix chain at toks[i, end): a base followed by field, index, call and dereference segments.
function parseChain(toks, i, end) {
  if (i < 0 || i >= end) return null;
  const t = toks[i];
  let base = null;
  if (t.t === 'kw' && t.v === 'arena' && i + 2 < end && toks[i + 1].v === '.' && toks[i + 2].t === 'ident') {
    base = { arena: toks[i + 2].v, tok: t, args: [] };
    i += 3;
    if (i < end && toks[i].v === '(') {
      const c = closeOf(toks, i, end);
      base.args = toks.slice(i + 1, c < 0 ? end : c);
      i = c < 0 ? end : c + 1;
    }
  } else if (t.t === 'ident') {
    base = { name: t.v, tok: t };
    i++;
  } else if (t.t === 'punct' && t.v === '(') {
    const c = closeOf(toks, i, end);
    if (c < 0) return null;
    base = { paren: toks.slice(i + 1, c), tok: t };
    i = c + 1;
  } else if (t.t === 'str') {
    base = { lit: 'str', tok: t };
    i++;
  } else {
    return null;
  }
  const segs = [];
  while (i < end) {
    const s = toks[i];
    if (s.t !== 'punct') break;
    if (s.v === '.' && i + 1 < end && toks[i + 1].t === 'ident') {
      segs.push({ field: toks[i + 1].v, tok: toks[i + 1] });
      i += 2;
    } else if (s.v === '[' || s.v === '(') {
      const c = closeOf(toks, i, end);
      segs.push(s.v === '[' ? { index: true } : { call: true });
      if (c < 0) {
        i = end;
        break;
      }
      i = c + 1;
    } else if (s.v === '^') {
      segs.push({ deref: true });
      i++;
    } else {
      break;
    }
  }
  return { base, segs, end: i };
}

// Index of the first token of the postfix chain that ends just before toks[end], or -1.
function chainStart(toks, end) {
  let j = end - 1;
  let start = -1;
  while (j >= 0) {
    const t = toks[j];
    if (t.t === 'ident' || (t.t === 'kw' && t.v === 'arena')) {
      start = j;
      j--;
      if (j >= 0 && toks[j].t === 'punct' && toks[j].v === '.') {
        j--;
        continue;
      }
      break;
    }
    if (t.t === 'punct' && (t.v === ')' || t.v === ']')) {
      const o = openerOf(toks, j);
      if (o < 0) break;
      start = o;
      j = o - 1;
      const p = toks[j];
      if (p && (p.t === 'ident' || (p.t === 'punct' && (p.v === ')' || p.v === ']' || p.v === '^')) || (p.t === 'kw' && p.v === 'arena'))) continue;
      break;
    }
    if (t.t === 'punct' && t.v === '^') {
      start = j;
      j--;
      continue;
    }
    if (t.t === 'str') {
      start = j;
      break;
    }
    break;
  }
  return start;
}

function at(tok) {
  return { line: tok ? tok.line : 0, col: tok ? tok.col : 0 };
}

// The type of a local or parameter: declared, or inferred from its initializer.
function localType(ctx, l) {
  if (l.type) return l.type;
  if (l.kind === 'caseBind' || l.kind === 'isBind') {
    const c = unionCase(ctx, l.caseName);
    return c ? c.type : null;
  }
  if (l.init && l.init.length) {
    const t = inferExpr(ctx, l.init, { line: l.line, col: l.col });
    if (t) return t;
  }
  return l.kind === 'for' ? T_U64 : null;
}

// A rough type of an expression: enough to find records behind bindings such as `c = arena.new(cells)`.
function inferExpr(ctx, toks, pos) {
  if (!toks.length || ctx.depth > 12) return null;
  ctx.depth++;
  try {
    let d = 0;
    let lastAs = -1;
    for (let k = 0; k < toks.length; k++) {
      const t = toks[k];
      if (t.t === 'punct' && (t.v === '(' || t.v === '[')) d++;
      else if (t.t === 'punct' && (t.v === ')' || t.v === ']')) d--;
      if (d !== 0) continue;
      if (t.t === 'punct' && COMPARISONS.has(t.v)) return T_BOOL;
      if (t.t === 'kw' && (t.v === 'and' || t.v === 'or' || t.v === 'not' || t.v === 'is')) return T_BOOL;
      if (t.t === 'kw' && t.v === 'as') lastAs = k;
    }
    if (lastAs >= 0) return parseType(cursorOver(toks, lastAs + 1));
    const t0 = toks[0];
    if (t0.t === 'kw') {
      if (t0.v === 'trust') return parseType(cursorOver(toks, 1));
      if (t0.v === 'true' || t0.v === 'false') return T_BOOL;
      if (t0.v === 'sizeof') return T_U64;
      if (t0.v === 'embed') return T_STR;
    }
    if (t0.t === 'num' || t0.t === 'char') return T_U64;
    if (t0.t === 'punct' && (t0.v === '-' || t0.v === '~')) return inferExpr(ctx, toks.slice(1), pos);
    if (t0.t === 'punct' && t0.v === '&') {
      const v = typeOfChain(ctx, parseChain(toks, 1, toks.length), pos);
      return v && v.type ? { k: 'ptr', space: v.space || 'mem', to: v.type } : null;
    }
    const v = typeOfChain(ctx, parseChain(toks, 0, toks.length), pos);
    return v && v.type ? v.type : null;
  } finally {
    ctx.depth--;
  }
}

// Resolves a chain to what it denotes: { type }, { proc }, { typeDecl }, { ns }, { intrinsic }, { arenaDecl } or { unionLit }.
function typeOfChain(ctx, chain, pos) {
  if (!chain || ctx.depth > 12) return null;
  ctx.depth++;
  try {
    let v = chainBase(ctx, chain.base, pos);
    for (const s of chain.segs) {
      if (!v) return null;
      v = applySegment(ctx, v, s);
    }
    return v;
  } finally {
    ctx.depth--;
  }
}

function chainBase(ctx, base, pos) {
  if (base.arena) {
    if (base.arena === 'used') return { type: T_U64 };
    if (base.arena === 'new') {
      const a = base.args.length && base.args[0].t === 'ident' ? globalValue(ctx, base.args[0].v) : null;
      if (a && a.kind === 'arena' && a.type && a.type.k === 'array') return { type: { k: 'ptr', space: a.name, to: a.type.of } };
    }
    return null;
  }
  if (base.lit === 'str') return { type: T_STR };
  if (base.paren) {
    const t = inferExpr(ctx, base.paren, pos);
    return t ? { type: t } : null;
  }
  const name = base.name;
  const l = findLocal(ctx, name, pos.line, pos.col);
  if (l) {
    const t = localType(ctx, l);
    return t ? { type: t, decl: l } : { decl: l };
  }
  const g = globalValue(ctx, name);
  if (g) {
    if (g.kind === 'const' || g.kind === 'static') return { type: g.type, decl: g };
    if (g.kind === 'arena') return { arenaDecl: g, decl: g };
    if (PROC_KINDS.has(g.kind)) return { proc: g, decl: g };
  }
  if (name === 'cpu' || name === 'mem' || name === 'sys' || name === 'atomic') return { ns: name };
  const td = globalType(ctx, name);
  if (td) return { typeDecl: td, decl: td };
  return null;
}

function applySegment(ctx, v, s) {
  if (s.field) {
    if (v.ns) {
      const x = B.INTRINSICS.filter((i) => i.ns === v.ns && i.name === s.field);
      return x.length ? { intrinsic: x } : null;
    }
    if (v.typeDecl && v.typeDecl.kind === 'union') {
      const c = v.typeDecl.cases.find((x) => x.name === s.field);
      return c ? { unionLit: v.typeDecl, decl: c } : null;
    }
    if (v.type) {
      const f = fieldsOf(ctx, v.type).find((x) => x.name === s.field);
      return f ? { type: f.type, decl: f } : null;
    }
    return null;
  }
  if (s.index) {
    if (v.arenaDecl) {
      const at = v.arenaDecl.type;
      return at && at.k === 'array' ? { type: at.of, space: v.arenaDecl.name } : null;
    }
    const t = stripSecret(v.type);
    if (t && t.k === 'array') return { type: t.of };
    if (t && t.k === 'ptr') return { type: t.to, space: t.space };
    return null;
  }
  if (s.call) {
    if (v.proc) return v.proc.result ? { type: v.proc.result } : null;
    if (v.intrinsic) {
      const r = v.intrinsic[0].result;
      return r && r !== 'A@T' ? { type: parseType(cursorOver(lex(r).toks)) } : null;
    }
    if (v.unionLit) return { type: { k: 'name', name: v.unionLit.name } };
    const t = stripSecret(v.type);
    if (t && t.k === 'proc') return t.result ? { type: t.result } : null;
    return null;
  }
  if (s.deref) {
    const t = stripSecret(v.type);
    return t && t.k === 'ptr' ? { type: t.to } : null;
  }
  return null;
}

// The chain that ends just before toks[end], resolved.
function resolveChainBefore(ctx, toks, end) {
  const s = chainStart(toks, end);
  if (s < 0) return null;
  if (toks[s].t === 'kw' && toks[s].v === 'arena' && s === end - 1) return { arenaNs: true };
  const chain = parseChain(toks, s, end);
  if (!chain || chain.end !== end) return null;
  return typeOfChain(ctx, chain, at(chain.base.tok));
}

const KIND_OF = {
  proc: 'function', 'asm proc': 'function', handler: 'event', record: 'struct', union: 'enum', type: 'typeParameter',
  static: 'variable', const: 'constant', arena: 'module', field: 'field', case: 'enumMember', param: 'variable',
  var: 'variable', bind: 'variable', for: 'variable', caseBind: 'variable', isBind: 'variable', intrinsic: 'function', keyword: 'keyword',
  builtinType: 'typeParameter', context: 'keyword', space: 'keyword', namespace: 'module', lifetime: 'module',
  file: 'file', folder: 'folder',
};

function relFile(fromFile, toFile) {
  if (!toFile || path.resolve(fromFile) === path.resolve(toFile)) return '';
  return path.relative(path.dirname(fromFile), toFile).split(path.sep).join('/');
}

function declDetail(d) {
  switch (d.kind) {
    case 'field':
      return d.name + ' : ' + d.typeText + (d.parent ? '   (' + d.parent + ')' : '');
    case 'case':
      return d.parent + '.' + d.name + (d.typeText ? ' : ' + d.typeText : '');
    case 'param':
      return d.name + ': ' + d.typeText;
    case 'var':
      return 'var ' + d.name + (d.typeText ? ': ' + d.typeText : '');
    case 'bind':
    case 'for':
    case 'caseBind':
    case 'isBind':
      return d.name;
    default:
      return d.signature || d.name;
  }
}

function declItem(d, sortGroup, fromFile) {
  const where = relFile(fromFile, d.file);
  return {
    label: d.name,
    kind: KIND_OF[d.kind] || 'text',
    detail: declDetail(d),
    documentation: (d.doc || '') + (where ? (d.doc ? '\n\n' : '') + '*' + where + ':' + (d.line + 1) + '*' : ''),
    sortText: sortGroup + d.name,
  };
}

function simpleItem(label, kind, detail, doc, sortGroup, extra) {
  return Object.assign({ label, kind, detail: detail || '', documentation: doc || '', sortText: sortGroup + label }, extra);
}

function typeItems(ctx) {
  const items = [];
  for (const [name, doc] of Object.entries(B.BUILTIN_TYPES)) items.push(simpleItem(name, 'builtinType', 'built-in type', doc, '1'));
  for (const [name, list] of ctx.vis.types) items.push(declItem(list[0], '2', ctx.file));
  for (const [name, doc] of Object.entries(B.SPACES)) items.push(simpleItem(name + '@', 'space', 'pointer space', doc, '3', { insertText: name + '@' }));
  for (const d of ctx.vis.values.values()) {
    if (d[0].kind === 'arena') items.push(simpleItem(d[0].name + '@', 'space', 'arena pointer: ' + d[0].signature, d[0].doc, '3', { insertText: d[0].name + '@' }));
  }
  items.push(simpleItem('secret', 'keyword', 'keyword', B.KEYWORD_DOCS.secret, '4'));
  items.push(simpleItem('proc', 'keyword', 'procedure type', 'A procedure type: `proc(T1, T2) -> R in ctx`.', '4'));
  return items;
}

function contextItems(ctx) {
  const items = [];
  for (const [name, doc] of Object.entries(B.CONTEXTS)) items.push(simpleItem(name, 'context', 'context', doc, '0'));
  for (const [name, arena] of ctx.vis.lifetimes) items.push(simpleItem(name, 'lifetime', 'lifetime of arena ' + arena.name, arena.doc, '1'));
  return items;
}

function caseItems(ctx, union) {
  const unions = union ? [union] : [...ctx.vis.types.values()].map((l) => l[0]).filter((d) => d.kind === 'union');
  const items = [];
  for (const u of unions) for (const c of u.cases) items.push(declItem(c, '0', ctx.file));
  return items;
}

// The union a match or is refers to before the cursor, if it can be resolved.
function subjectUnion(ctx, toks, line) {
  let k = -1;
  for (let j = toks.length - 1; j >= 0; j--) {
    if (toks[j].t === 'kw' && toks[j].v === 'is') {
      k = j;
      break;
    }
  }
  if (k > 0) {
    const v = resolveChainBefore(ctx, toks, k);
    return v && v.type ? compoundOf(ctx, v.type) : null;
  }
  const p = ctx.proc;
  if (!p) return null;
  for (let l = line; l >= p.startLine; l--) {
    const lt = lex(lineText(ctx.info, l)).toks.filter((t) => t.t !== 'nl' && t.t !== 'eof');
    if (lt.length >= 2 && lt[0].t === 'kw' && lt[0].v === 'match') {
      const shifted = lt.map((t) => Object.assign({}, t, { line: l }));
      const v = typeOfChain(ctx, parseChain(shifted, 1, shifted.length), at(shifted[1]));
      const u = v && v.type ? compoundOf(ctx, v.type) : null;
      return u && u.kind === 'union' ? u : null;
    }
  }
  return null;
}

function useCompletions(index, file, st, line) {
  const s = st.last;
  const typed = s.v.slice(1);
  const slash = typed.lastIndexOf('/');
  const dirPart = slash >= 0 ? typed.slice(0, slash + 1) : '';
  const dir = path.resolve(path.dirname(file), dirPart);
  const range = { line, start: s.col + 1 + dirPart.length, end: s.col + s.v.length };
  let entries = [];
  try {
    entries = index.fs.readdirSync(dir, { withFileTypes: true });
  } catch (err) {
    return [];
  }
  const items = [];
  for (const e of entries) {
    if (e.isDirectory() && !e.name.startsWith('.')) items.push(simpleItem(e.name + '/', 'folder', '', '', '0', { insertText: e.name + '/', range, retrigger: true }));
    else if (e.isFile() && e.name.endsWith('.tmxl') && path.resolve(dir, e.name) !== path.resolve(file)) items.push(simpleItem(e.name, 'file', '', '', '1', { range }));
  }
  if (!typed.startsWith('/')) items.push(simpleItem('../', 'folder', '', '', '2', { insertText: '../', range, retrigger: true }));
  return items;
}

const TYPE_LEADS = new Set([':', '->', '@']);
const TYPE_KW_LEADS = new Set(['as', 'trust', 'secret']);

/**
 * Completion items at a position of an indexed file.
 * Item: { label, kind, detail, documentation, sortText, insertText?, range? }.
 */
function complete(index, file, line, ch) {
  const ctx = makeCtx(index, file, line);
  if (!ctx) return [];
  if (asmBodyAt(ctx.info, line)) return [];
  const lineStr = lineText(ctx.info, line);
  const st = prefixState(lineStr, ch, line);
  if (st.inComment) return [];
  if (st.inString) {
    const first = st.toks[0];
    if (first && first.t === 'kw' && first.v === 'use' && st.toks.length === 2 && st.last.t === 'str') return useCompletions(index, file, st, line);
    return [];
  }
  let toks = st.toks;
  const tail = toks[toks.length - 1];
  if (tail && (tail.t === 'ident' || tail.t === 'kw') && tail.end === ch) toks = toks.slice(0, -1);
  const prev = toks[toks.length - 1];
  const prev2 = toks[toks.length - 2];

  if (prev && prev.t === 'punct' && prev.v === '.') {
    const v = resolveChainBefore(ctx, toks, toks.length - 1);
    if (!v) return [];
    if (v.arenaNs || v.ns) {
      const ns = v.arenaNs ? 'arena' : v.ns;
      const seen = new Set();
      return B.INTRINSICS.filter((x) => x.ns === ns && !seen.has(x.name) && seen.add(x.name)).map((x) =>
        simpleItem(x.name, 'intrinsic', B.intrinsicSignature(x), x.doc, '0'));
    }
    if (v.typeDecl && v.typeDecl.kind === 'union') return caseItems(ctx, v.typeDecl);
    if (v.type) return fieldsOf(ctx, v.type).map((f) => declItem(f, '0', file));
    return [];
  }
  if (prev && prev.t === 'kw' && prev.v === 'in') {
    const isFor = toks.length >= 3 && toks[toks.length - 3].t === 'kw' && toks[toks.length - 3].v === 'for';
    if (!isFor) return contextItems(ctx);
  }
  if (prev && ((prev.t === 'punct' && TYPE_LEADS.has(prev.v)) || (prev.t === 'kw' && TYPE_KW_LEADS.has(prev.v)) ||
      (prev.t === 'punct' && prev.v === '(' && prev2 && prev2.t === 'kw' && prev2.v === 'sizeof'))) {
    return typeItems(ctx);
  }
  if (prev && prev.t === 'kw' && (prev.v === 'case' || prev.v === 'is')) return caseItems(ctx, subjectUnion(ctx, toks, line));
  if (prev && prev.t === 'punct' && prev.v === ',' && toks[0] && toks[0].t === 'kw' && toks[0].v === 'case') return caseItems(ctx, subjectUnion(ctx, toks, line));
  if (prev && prev.t === 'kw' && prev.v === 'use') return [];

  const items = [];
  const seen = new Set();
  const add = (item) => {
    if (seen.has(item.label)) return;
    seen.add(item.label);
    items.push(item);
  };
  const p = ctx.proc;
  if (p) {
    const locals = (p.locals || []).filter((l) => l.line < line || (l.line === line && l.col < ch)).sort((a, b) => b.line - a.line);
    for (const l of locals) add(Object.assign(declItem(l, '0', file), { detail: localDetail(ctx, l) }));
    for (const q of p.params || []) add(declItem(q, '0', file));
  }
  for (const list of ctx.vis.values.values()) add(declItem(list[0], list[0].file === ctx.info.file ? '1' : '2', file));
  for (const list of ctx.vis.types.values()) add(declItem(list[0], list[0].file === ctx.info.file ? '1' : '2', file));
  for (const [name, doc] of Object.entries(B.INTRINSIC_NAMESPACES)) {
    if (name !== 'arena') add(simpleItem(name, 'namespace', 'intrinsics', doc, '3'));
  }
  for (const [name, doc] of Object.entries(B.BUILTIN_TYPES)) add(simpleItem(name, 'builtinType', 'built-in type', doc, '4'));
  for (const kw of KEYWORDS) add(simpleItem(kw, 'keyword', 'keyword', B.KEYWORD_DOCS[kw] || '', '5'));
  return items;
}

function localDetail(ctx, l) {
  if (l.kind === 'var' && l.typeText) return 'var ' + l.name + ': ' + l.typeText;
  const t = localType(ctx, l);
  const prefix = l.kind === 'var' ? 'var ' : l.kind === 'for' ? 'for ' : '';
  return prefix + l.name + (t ? ': ' + typeToString(t) : '');
}

/**
 * What the identifier at a position refers to.
 * Result: { word, start, end, kind, decl?, decls?, intrinsics?, doc? } or null.
 */
function symbolAt(index, file, line, ch) {
  const ctx = makeCtx(index, file, line);
  if (!ctx) return null;
  const lineStr = lineText(ctx.info, line);
  const w = wordAt(lineStr, ch);
  if (!w) return null;
  const st = prefixState(lineStr, w.start, line);
  if (st.inComment || st.inString) return null;
  if (asmBodyAt(ctx.info, line)) {
    const g = globalValue(ctx, w.word);
    return g ? Object.assign(w, { kind: 'global', decl: g, decls: ctx.vis.values.get(w.word) }) : null;
  }
  for (const d of ctx.info.decls) {
    for (const m of d.fields || d.cases || []) {
      if (m.line === line && m.col === w.start) return Object.assign(w, { kind: m.kind, decl: m });
    }
  }
  const toks = st.toks;
  const prev = toks[toks.length - 1];
  const after = lineStr.slice(w.end).trimStart();
  if (prev && prev.t === 'punct' && prev.v === '.') {
    const v = resolveChainBefore(ctx, toks, toks.length - 1);
    if (!v) return null;
    const ns = v.arenaNs ? 'arena' : v.ns;
    if (ns) {
      const x = B.INTRINSICS.filter((i) => i.ns === ns && i.name === w.word);
      return x.length ? Object.assign(w, { kind: 'intrinsic', intrinsics: x }) : null;
    }
    const r = applySegment(ctx, v, { field: w.word });
    return r && r.decl ? Object.assign(w, { kind: r.decl.kind, decl: r.decl }) : null;
  }
  if (prev && prev.t === 'kw' && (prev.v === 'case' || prev.v === 'is')) {
    const u = subjectUnion(ctx, toks, line);
    const c = u ? u.cases.find((x) => x.name === w.word) : unionCase(ctx, w.word);
    if (c) return Object.assign(w, { kind: 'case', decl: c });
  }
  if (prev && prev.t === 'punct' && prev.v === ',' && toks[0] && toks[0].t === 'kw' && toks[0].v === 'case') {
    const c = unionCase(ctx, w.word);
    if (c) return Object.assign(w, { kind: 'case', decl: c });
  }
  if (KEYWORD_SET.has(w.word)) {
    if (w.word === 'arena' && after.startsWith('.')) return Object.assign(w, { kind: 'namespace', doc: B.INTRINSIC_NAMESPACES.arena });
    return Object.assign(w, { kind: 'keyword', doc: B.KEYWORD_DOCS[w.word] || '' });
  }
  if (prev && prev.t === 'kw' && prev.v === 'in') {
    if (B.CONTEXTS[w.word]) return Object.assign(w, { kind: 'context', doc: B.CONTEXTS[w.word] });
    const a = ctx.vis.lifetimes.get(w.word);
    if (a) return Object.assign(w, { kind: 'lifetime', decl: a });
  }
  if (after.startsWith('@') && B.SPACES[w.word]) return Object.assign(w, { kind: 'space', doc: B.SPACES[w.word] });
  const l = findLocal(ctx, w.word, line, w.end);
  if (l) return Object.assign(w, { kind: l.kind, decl: l, ctx });
  const typePos = prev && ((prev.t === 'punct' && TYPE_LEADS.has(prev.v)) || (prev.t === 'kw' && TYPE_KW_LEADS.has(prev.v)) || prev.v === '[');
  const values = ctx.vis.values.get(w.word) || [];
  const types = ctx.vis.types.get(w.word) || [];
  if (B.BUILTIN_TYPES[w.word]) return Object.assign(w, { kind: 'builtinType', doc: B.BUILTIN_TYPES[w.word] });
  const order = typePos || after.startsWith('.') ? [types, values] : [values, types];
  for (const list of order) if (list.length) return Object.assign(w, { kind: 'global', decl: list[0], decls: list });
  if (B.INTRINSIC_NAMESPACES[w.word] && after.startsWith('.')) return Object.assign(w, { kind: 'namespace', doc: B.INTRINSIC_NAMESPACES[w.word] });
  if (B.CONTEXTS[w.word]) return Object.assign(w, { kind: 'context', doc: B.CONTEXTS[w.word] });
  const lt = ctx.vis.lifetimes.get(w.word);
  if (lt) return Object.assign(w, { kind: 'lifetime', decl: lt });
  return null;
}

function compoundText(d) {
  const lines = [d.kind + ' ' + d.name];
  const members = d.fields || d.cases || [];
  const width = Math.max(0, ...members.map((m) => m.name.length));
  for (const m of members.slice(0, 40)) {
    lines.push('    ' + (m.typeText ? m.name.padEnd(width) + ' : ' + m.typeText : m.name));
  }
  if (members.length > 40) lines.push('    -- ' + (members.length - 40) + ' more');
  lines.push('end');
  return lines.join('\n');
}

/**
 * Hover content at a position.
 * Result: { code, doc, range: { line, start, end } } or null; code is TamXL source text.
 */
function hover(index, file, line, ch) {
  const info = index.info(file);
  if (!info) return null;
  const use = useAt(index, info, line, ch);
  if (use) {
    const exists = !!index.info(use.target);
    return { code: 'use "' + use.use.path + '"', doc: (exists ? '' : '**not found:** ') + '`' + use.target + '`', range: { line, start: use.use.col, end: use.use.end } };
  }
  const s = symbolAt(index, file, line, ch);
  if (!s) return null;
  const range = { line, start: s.start, end: s.end };
  const d = s.decl;
  let code = '';
  let doc = s.doc || '';
  switch (s.kind) {
    case 'intrinsic':
      code = s.intrinsics.map(B.intrinsicSignature).join('\n');
      doc = s.intrinsics.map((x) => x.doc).join('\n\n');
      break;
    case 'keyword':
      if (!doc) return null;
      code = s.word;
      break;
    case 'builtinType':
    case 'namespace':
      code = s.word;
      break;
    case 'context':
      code = 'in ' + s.word;
      break;
    case 'space':
      code = s.word + '@';
      break;
    case 'lifetime':
      code = 'in ' + s.word;
      doc = 'Lifetime declared by `' + d.signature + '`.' + (d.doc ? '\n\n' + d.doc : '');
      return { code, doc, range };
    case 'param':
      code = s.word + ': ' + d.typeText;
      doc = 'parameter';
      break;
    case 'var':
    case 'bind':
    case 'for':
    case 'caseBind':
    case 'isBind':
      code = localHoverCode(s.ctx || makeCtx(index, file, line), d);
      doc = 'local';
      break;
    case 'case':
      code = d.parent + '.' + d.name + (d.typeText ? ' : ' + d.typeText : '');
      doc = 'case ' + d.tag + ' of union `' + d.parent + '`' + (d.doc ? '\n\n' + d.doc : '');
      break;
    case 'field':
      code = d.name + ' : ' + d.typeText;
      doc = (d.parent ? 'field of `' + d.parent + '`' : 'field') + (d.doc ? '\n\n' + d.doc : '');
      break;
    default:
      if (d.kind === 'record' || d.kind === 'union') code = compoundText(d);
      else code = d.signature || d.name;
      doc = d.doc || '';
      if (s.decls && s.decls.length > 1) doc += (doc ? '\n\n' : '') + 'Declared ' + s.decls.length + ' times.';
  }
  const where = d && d.file ? relFile(file, d.file) : '';
  if (where) doc += (doc ? '\n\n' : '') + '*' + where + ':' + (d.line + 1) + '*';
  return { code, doc, range };
}

function localHoverCode(ctx, l) {
  if (l.kind === 'caseBind' || l.kind === 'isBind') {
    const c = ctx ? unionCase(ctx, l.caseName) : null;
    return l.name + (c && c.typeText ? ': ' + c.typeText : '') + '   -- payload of ' + l.caseName;
  }
  const t = ctx ? localType(ctx, l) : l.type;
  if (l.kind === 'var') return 'var ' + l.name + (l.typeText ? ': ' + l.typeText : t ? ': ' + typeToString(t) : '');
  if (l.kind === 'for') return 'for ' + l.name + ' in ...';
  return l.name + (t ? ': ' + typeToString(t) : '');
}

// The use line at a position, with the file it names.
function useAt(index, info, line, ch) {
  for (const u of info.uses) {
    if (u.line === line && ch >= u.col && ch <= u.end) return { use: u, target: index.resolveUse(info.file, u.path) };
  }
  return null;
}

/**
 * Definition locations for the position: [{ file, line, col, end }].
 */
function definition(index, file, line, ch) {
  const info = index.info(file);
  if (!info) return [];
  const use = useAt(index, info, line, ch);
  if (use) return index.info(use.target) ? [{ file: use.target, line: 0, col: 0, end: 0 }] : [];
  const s = symbolAt(index, file, line, ch);
  if (!s || !s.decl || s.decl.builtin) return [];
  const list = s.decls && s.decls.length ? s.decls : [s.decl];
  return list.map((d) => ({ file: d.file || file, line: d.line, col: d.col, end: d.end }));
}

function signatureOf(name, params, tail, doc) {
  let label = name + '(';
  const offsets = [];
  params.forEach((p, k) => {
    if (k) label += ', ';
    const start = label.length;
    label += p;
    offsets.push([start, label.length]);
  });
  label += ')' + tail;
  return { label, params: offsets, doc: doc || '' };
}

/**
 * Signature help inside a call at the position.
 * Result: { signatures: [{ label, params: [[start, end]], doc }], activeSignature, activeParameter } or null.
 */
function signatureHelp(index, file, line, ch) {
  const ctx = makeCtx(index, file, line);
  if (!ctx || asmBodyAt(ctx.info, line)) return null;
  const st = prefixState(lineText(ctx.info, line), ch, line);
  if (st.inComment || st.inString) return null;
  const first = Math.max(ctx.proc ? ctx.proc.startLine : line, line - 40);
  const startOff = ctx.info.lineStarts[first];
  const endOff = ctx.info.lineStarts[line] + ch;
  const toks = lex(ctx.info.text.slice(startOff, endOff)).toks
    .filter((t) => t.t !== 'eof')
    .map((t) => Object.assign({}, t, { line: t.line + first }));
  while (toks.length && toks[toks.length - 1].t === 'nl' && toks[toks.length - 1].v === '') toks.pop();
  let depth = 0;
  let commas = 0;
  let open = -1;
  for (let j = toks.length - 1; j >= 0; j--) {
    const t = toks[j];
    if (t.t === 'nl') return null;
    if (t.t !== 'punct') continue;
    if (t.v === ')' || t.v === ']') depth++;
    else if (t.v === '(' || t.v === '[') {
      if (depth > 0) {
        depth--;
        continue;
      }
      if (t.v === '[') {
        commas = 0;
        continue;
      }
      open = j;
      break;
    } else if (t.v === ',' && depth === 0) {
      commas++;
    }
  }
  if (open < 1) return null;
  const s = chainStart(toks, open);
  if (s < 0) return null;
  let sigs = [];
  if (toks[s].t === 'kw' && toks[s].v === 'arena' && s + 3 === open && toks[s + 2].t === 'ident') {
    sigs = B.INTRINSICS.filter((x) => x.ns === 'arena' && x.name === toks[s + 2].v).map((x) =>
      signatureOf('arena.' + x.name, x.params.map((p) => p.name + ': ' + p.typeText), x.result ? ' -> ' + x.result : '', x.doc));
  } else {
    const chain = parseChain(toks, s, open);
    if (!chain || chain.end !== open) return null;
    const v = typeOfChain(ctx, chain, at(chain.base.tok));
    if (!v) return null;
    const name = toks.slice(s, open).map((t) => t.v).join('');
    if (v.proc) {
      const d = v.proc;
      sigs = [signatureOf(name, d.params.map((p) => p.name + ': ' + p.typeText), (d.resultText ? ' -> ' + d.resultText : '') + (d.context ? ' in ' + d.context : ''), d.doc)];
    } else if (v.intrinsic) {
      sigs = v.intrinsic.map((x) => signatureOf(name, x.params.map((p) => p.name + ': ' + p.typeText), x.result ? ' -> ' + x.result : '', x.doc));
    } else if (v.unionLit) {
      sigs = [signatureOf(name, v.decl.typeText ? ['payload: ' + v.decl.typeText] : [], '', v.decl.doc)];
    } else {
      const t = stripSecret(v.type);
      if (!t || t.k !== 'proc') return null;
      sigs = [signatureOf(name, t.params.map(typeToString), (t.result ? ' -> ' + typeToString(t.result) : '') + (t.ctx ? ' in ' + t.ctx : ''), v.decl && v.decl.doc)];
    }
  }
  if (!sigs.length) return null;
  let active = 0;
  if (sigs.length > 1) active = sigs.findIndex((g) => g.params.length > commas);
  if (active < 0) active = sigs.length - 1;
  return { signatures: sigs, activeSignature: active, activeParameter: commas };
}

const SYMBOL_KIND = {
  proc: 'function', 'asm proc': 'function', handler: 'event', record: 'struct', union: 'enum', type: 'typeParameter',
  static: 'variable', const: 'constant', arena: 'array', field: 'field', case: 'enumMember',
};

function lineEnd(info, line) {
  return lineText(info, line).length;
}

/**
 * Outline of a file: [{ name, kind, detail, range: { startLine, startCol, endLine, endCol }, selection: { line, col, end }, children }].
 */
function documentSymbols(info) {
  const sym = (d, children) => ({
    name: d.name,
    kind: SYMBOL_KIND[d.kind] || 'variable',
    detail: d.kind === 'field' || d.kind === 'case' ? d.typeText || '' : d.signature || '',
    range: {
      startLine: d.startLine !== undefined ? d.startLine : d.line,
      startCol: d.startCol !== undefined ? d.startCol : d.col,
      endLine: d.endLine !== undefined ? d.endLine : d.line,
      endCol: d.endLine !== undefined ? lineEnd(info, d.endLine) : lineEnd(info, d.line),
    },
    selection: { line: d.line, col: d.col, end: d.end },
    children,
  });
  return info.decls.map((d) => sym(d, (d.fields || d.cases || []).map((m) => sym(m, []))));
}

function fuzzy(query, name) {
  if (!query) return true;
  const q = query.toLowerCase();
  const n = name.toLowerCase();
  let k = 0;
  for (let i = 0; i < n.length && k < q.length; i++) if (n[i] === q[k]) k++;
  return k === q.length;
}

/**
 * Workspace symbols matching a query: [{ name, kind, detail, container, file, line, col, end }].
 */
function workspaceSymbols(index, query, limit = 2000) {
  const out = [];
  for (const info of index.allInfos()) {
    for (const d of info.decls) {
      if (!fuzzy(query, d.name)) continue;
      out.push({ name: d.name, kind: SYMBOL_KIND[d.kind] || 'variable', detail: d.signature || '', container: path.basename(info.file), file: info.file, line: d.line, col: d.col, end: d.end });
      if (out.length >= limit) return out;
    }
  }
  return out;
}

module.exports = {
  complete, hover, definition, signatureHelp, documentSymbols, workspaceSymbols, symbolAt,
  prefixState, wordAt, parseChain, chainStart, inferExpr, typeOfChain, makeCtx,
};
