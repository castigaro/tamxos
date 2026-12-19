'use strict';
// Declaration parser for TamXL: top-level declarations, record fields, union cases and procedure locals.

const { lex, DECL_STARTS } = require('./lexer');

class Cursor {
  constructor(toks, i = 0) {
    this.toks = toks;
    this.i = i;
  }

  peek(k = 0) {
    return this.toks[Math.min(this.i + k, this.toks.length - 1)];
  }

  next() {
    const t = this.toks[this.i];
    if (this.i < this.toks.length - 1) this.i++;
    return t;
  }

  punct(v, k = 0) {
    const t = this.peek(k);
    return t.t === 'punct' && t.v === v;
  }

  kw(v, k = 0) {
    const t = this.peek(k);
    return t.t === 'kw' && t.v === v;
  }

  ident(k = 0) {
    return this.peek(k).t === 'ident';
  }

  eof() {
    return this.peek().t === 'eof';
  }

  last() {
    return this.toks[Math.max(0, this.i - 1)];
  }

  // True when the token at offset k is a keyword that starts a top-level declaration at the start of a line.
  declStart(k = 0) {
    const t = this.peek(k);
    if (!t.bol || t.t !== 'kw') return false;
    if (DECL_STARTS.has(t.v)) return true;
    return t.v === 'arena' && this.peek(k + 1).t === 'ident';
  }

  // Stops before the newline that ends the statement, or before a declaration that starts a line.
  skipToNl() {
    while (!this.eof() && this.peek().t !== 'nl' && !this.declStart()) this.next();
  }
}

// Joins tokens [a, b) into source-like text, keeping a space where the source had one.
function joinTokens(toks, a, b) {
  let s = '';
  let prev = null;
  for (let k = a; k < b; k++) {
    const t = toks[k];
    if (!t || t.t === 'nl' || t.t === 'asm' || t.t === 'eof') continue;
    if (prev) {
      const crossed = t.line !== prev.line;
      const tight = crossed && (prev.v === '(' || prev.v === '[' || t.v === ')' || t.v === ']' || t.v === ',');
      if (!tight && (crossed || t.col > prev.end)) s += ' ';
    }
    s += t.v;
    prev = t;
  }
  return s;
}

/**
 * Parses a type at the cursor.
 * Node: { k: 'ptr', space, to } | { k: 'secret', of } | { k: 'array', of, len } | { k: 'proc', params, result, ctx } | { k: 'name', name }.
 */
function parseType(cur, depth = 0) {
  if (depth > 32) return null;
  const t = cur.peek();
  if (t.t === 'punct' && t.v === '@') {
    cur.next();
    return { k: 'ptr', space: 'mem', to: parseType(cur, depth + 1) };
  }
  if (t.t === 'kw' && t.v === 'secret') {
    cur.next();
    if (cur.punct('@')) {
      cur.next();
      return { k: 'ptr', space: 'mem', to: { k: 'secret', of: parseType(cur, depth + 1) } };
    }
    return { k: 'secret', of: parseType(cur, depth + 1) };
  }
  if (t.t === 'punct' && t.v === '[') {
    cur.next();
    const of = parseType(cur, depth + 1);
    let len = '';
    if (cur.punct(';')) {
      cur.next();
      const s = cur.i;
      let d = 0;
      while (!cur.eof() && cur.peek().t !== 'nl' && !(d === 0 && cur.punct(']'))) {
        const v = cur.peek().v;
        if (v === '(' || v === '[') d++;
        else if (v === ')' || v === ']') d--;
        cur.next();
      }
      len = joinTokens(cur.toks, s, cur.i);
    }
    if (cur.punct(']')) cur.next();
    return { k: 'array', of, len };
  }
  if (t.t === 'kw' && t.v === 'proc') {
    cur.next();
    const params = [];
    if (cur.punct('(')) {
      cur.next();
      while (!cur.eof() && !cur.punct(')') && cur.peek().t !== 'nl') {
        const before = cur.i;
        const p = parseType(cur, depth + 1);
        if (p) params.push(p);
        if (cur.punct(',')) cur.next();
        else if (cur.i === before) cur.next();
      }
      if (cur.punct(')')) cur.next();
    }
    let result = null;
    let ctx = null;
    if (cur.punct('->')) {
      cur.next();
      result = parseType(cur, depth + 1);
    }
    if (cur.kw('in') && cur.ident(1)) {
      cur.next();
      ctx = cur.next().v;
    }
    return { k: 'proc', params, result, ctx };
  }
  if (t.t === 'ident') {
    cur.next();
    if (cur.punct('@')) {
      cur.next();
      return { k: 'ptr', space: t.v, to: parseType(cur, depth + 1) };
    }
    return { k: 'name', name: t.v };
  }
  return null;
}

// Parses a type from its source text, for example "@Shell" or "[u8; 256]".
function parseTypeText(text) {
  const { toks } = lex(text);
  return parseType(new Cursor(toks));
}

function typeToString(node) {
  if (!node) return '?';
  switch (node.k) {
    case 'ptr':
      if (node.space === 'mem' && node.to && node.to.k === 'secret') return 'secret@' + typeToString(node.to.of);
      return (node.space === 'mem' ? '@' : node.space + '@') + typeToString(node.to);
    case 'secret':
      return 'secret ' + typeToString(node.of);
    case 'array':
      return '[' + typeToString(node.of) + '; ' + node.len + ']';
    case 'proc':
      return 'proc(' + node.params.map(typeToString).join(', ') + ')' + (node.result ? ' -> ' + typeToString(node.result) : '') + (node.ctx ? ' in ' + node.ctx : '');
    case 'name':
      return node.name;
    default:
      return '?';
  }
}

const BLOCK_OPENERS = new Set(['if', 'while', 'for', 'loop', 'match']);
const STATEMENT_LEADS = new Set(['then', 'do', 'else', 'loop']);
const INIT_STOPS = new Set(['end', 'else', 'elif', 'case', 'then', 'do']);

/**
 * Parses one TamXL file into its declarations.
 * Result: { file, text, decls, uses, asmBodies, comments, lineStarts }; lines and columns are 0-based.
 */
function parse(text, file) {
  const { toks, comments, asmBodies } = lex(text);
  const cur = new Cursor(toks);
  const decls = [];
  const uses = [];
  const ownComments = new Map();
  const trailing = new Map();
  for (const c of comments) {
    if (c.own) ownComments.set(c.line, c);
    else trailing.set(c.line, c);
  }

  const nameOf = () => (cur.ident() ? cur.next() : null);

  const typeAt = () => {
    const s = cur.i;
    const type = parseType(cur);
    return { type, typeText: joinTokens(toks, s, cur.i) };
  };

  const parseParams = () => {
    const params = [];
    if (!cur.punct('(')) return params;
    cur.next();
    while (!cur.eof() && !cur.punct(')') && cur.peek().t !== 'nl' && !cur.declStart()) {
      if (cur.ident() && cur.punct(':', 1)) {
        const nt = cur.next();
        cur.next();
        const { type, typeText } = typeAt();
        params.push({ kind: 'param', name: nt.v, line: nt.line, col: nt.col, end: nt.end, type, typeText });
      } else {
        cur.next();
      }
    }
    if (cur.punct(')')) cur.next();
    return params;
  };

  // Collects the tokens of an initializer up to the end of its statement.
  const initFrom = (start) => {
    const c = new Cursor(toks, start);
    let d = 0;
    while (!c.eof()) {
      const t = c.peek();
      if (t.t === 'nl' || c.declStart()) break;
      if (d === 0 && t.t === 'kw' && INIT_STOPS.has(t.v)) break;
      if (t.v === '(' || t.v === '[') d++;
      else if ((t.v === ')' || t.v === ']') && t.t === 'punct') d--;
      c.next();
    }
    return toks.slice(start, c.i);
  };

  const local = (d, nt, kind, extra) => {
    d.locals.push(Object.assign({ kind, name: nt.v, line: nt.line, col: nt.col, end: nt.end, type: null, typeText: '', init: null }, extra));
  };

  const collectVar = (d) => {
    const nt = cur.peek(1);
    if (nt.t !== 'ident') return;
    const c = new Cursor(toks, cur.i + 2);
    let type = null;
    let typeText = '';
    if (c.punct(':')) {
      c.next();
      const s = c.i;
      type = parseType(c);
      typeText = joinTokens(toks, s, c.i);
    }
    let init = null;
    if (c.punct('=')) init = initFrom(c.i + 1);
    local(d, nt, 'var', { type, typeText, init });
  };

  const collectFor = (d) => {
    const nt = cur.peek(1);
    if (!cur.kw('in', 2)) return;
    const init = [];
    for (let k = cur.i + 3; k < toks.length; k++) {
      const t = toks[k];
      if (t.t === 'nl' || t.t === 'eof' || (t.t === 'punct' && (t.v === '..' || t.v === '..=')) || (t.t === 'kw' && t.v === 'do')) break;
      init.push(t);
    }
    local(d, nt, 'for', { init });
  };

  const collectCaseBinding = (d, kw) => {
    let k = cur.i + 1;
    let caseName = null;
    while (toks[k] && toks[k].t === 'ident') {
      caseName = toks[k].v;
      k++;
      if (kw === 'case' && toks[k] && toks[k].t === 'punct' && toks[k].v === ',') k++;
      else break;
    }
    if (!caseName) return;
    const open = toks[k];
    const bound = toks[k + 1];
    const close = toks[k + 2];
    if (open && open.v === '(' && bound && bound.t === 'ident' && close && close.v === ')') {
      local(d, bound, kw === 'case' ? 'caseBind' : 'isBind', { caseName });
    }
  };

  const parseBody = (d) => {
    d.locals = [];
    let depth = 0;
    let stmtStart = true;
    for (;;) {
      const t = cur.peek();
      if (t.t === 'eof') {
        d.endLine = t.line;
        d.unterminated = true;
        return;
      }
      if (cur.declStart()) {
        d.endLine = Math.max(d.line, t.line - 1);
        d.unterminated = true;
        return;
      }
      if (t.t === 'nl') {
        cur.next();
        stmtStart = true;
        continue;
      }
      if (t.t === 'kw') {
        if (BLOCK_OPENERS.has(t.v)) {
          depth++;
        } else if (t.v === 'end') {
          if (depth === 0) {
            cur.next();
            d.endLine = t.line;
            d.endCol = t.end;
            cur.skipToNl();
            return;
          }
          depth--;
        }
        if (t.v === 'var' && stmtStart) collectVar(d);
        else if (t.v === 'for' && cur.ident(1)) collectFor(d);
        else if (t.v === 'case' || t.v === 'is') collectCaseBinding(d, t.v);
        stmtStart = STATEMENT_LEADS.has(t.v);
        cur.next();
        continue;
      }
      if (t.t === 'ident' && stmtStart && cur.punct('=', 1)) {
        local(d, t, 'bind', { init: initFrom(cur.i + 2) });
      }
      stmtStart = false;
      cur.next();
    }
  };

  const parseProc = (isAsm) => {
    const kwTok = cur.next();
    const startIdx = cur.i - 1;
    if (isAsm && cur.kw('proc')) cur.next();
    const nt = nameOf();
    if (!nt) return null;
    const params = parseParams();
    let result = null;
    let resultText = '';
    if (cur.punct('->')) {
      cur.next();
      ({ type: result, typeText: resultText } = typeAt());
    }
    let context = null;
    if (cur.kw('in') && cur.ident(1)) {
      cur.next();
      context = cur.next().v;
    }
    const signature = joinTokens(toks, startIdx, cur.i);
    const d = {
      kind: isAsm ? 'asm proc' : 'proc', name: nt.v, line: nt.line, col: nt.col, end: nt.end,
      startLine: kwTok.line, startCol: kwTok.col, params, result, resultText, context, signature,
    };
    if (isAsm) {
      cur.skipToNl();
      d.locals = [];
      if (cur.peek().t === 'nl') cur.next();
      if (cur.peek().t === 'asm') {
        const a = cur.next();
        d.asm = { startLine: a.line, endLine: a.endLine };
        d.endLine = a.unterminated ? a.endLine : a.endLine + 1;
        d.unterminated = !!a.unterminated;
        if (cur.kw('end')) {
          const e = cur.next();
          d.endCol = e.end;
        }
        cur.skipToNl();
      } else {
        d.endLine = kwTok.line;
      }
    } else {
      parseBody(d);
    }
    return d;
  };

  const parseHandler = () => {
    const kwTok = cur.next();
    const startIdx = cur.i - 1;
    const nt = nameOf();
    if (!nt) return null;
    let vector = '';
    if (cur.ident() && cur.peek().v === 'at') {
      cur.next();
      const s = cur.i;
      if (cur.punct('(')) {
        let d = 0;
        do {
          const v = cur.peek().v;
          if (v === '(') d++;
          else if (v === ')') d--;
          cur.next();
        } while (d > 0 && !cur.eof() && cur.peek().t !== 'nl');
      } else if (cur.peek().t !== 'nl') {
        cur.next();
      }
      vector = joinTokens(toks, s, cur.i);
    }
    const params = parseParams();
    const signature = joinTokens(toks, startIdx, cur.i);
    const d = {
      kind: 'handler', name: nt.v, line: nt.line, col: nt.col, end: nt.end,
      startLine: kwTok.line, startCol: kwTok.col, params, result: null, resultText: '', context: 'irq', vector, signature,
    };
    parseBody(d);
    return d;
  };

  // Parses the items of a record or a union up to its end.
  const parseMembers = (d, isUnion) => {
    const list = isUnion ? d.cases : d.fields;
    for (;;) {
      const t = cur.peek();
      if (t.t === 'eof') {
        d.endLine = t.line;
        d.unterminated = true;
        return;
      }
      if (cur.declStart()) {
        d.endLine = Math.max(d.line, t.line - 1);
        d.unterminated = true;
        return;
      }
      if (t.t === 'nl') {
        cur.next();
        continue;
      }
      if (t.t === 'kw' && t.v === 'end') {
        cur.next();
        d.endLine = t.line;
        d.endCol = t.end;
        cur.skipToNl();
        return;
      }
      if (!isUnion && t.t === 'kw' && t.v === 'align') {
        cur.next();
        while (!cur.eof() && cur.peek().t !== 'nl' && !cur.kw('end') && !(cur.ident() && cur.punct(':', 1))) cur.next();
        continue;
      }
      if (t.t === 'ident' && (isUnion || cur.punct(':', 1))) {
        cur.next();
        let type = null;
        let typeText = '';
        if (cur.punct(':')) {
          cur.next();
          ({ type, typeText } = typeAt());
        }
        list.push({ kind: isUnion ? 'case' : 'field', name: t.v, parent: d.name, line: t.line, col: t.col, end: t.end, type, typeText, tag: list.length });
        continue;
      }
      cur.next();
    }
  };

  const parseRecord = (isUnion) => {
    const kwTok = cur.next();
    const nt = nameOf();
    if (!nt) return null;
    const d = { kind: isUnion ? 'union' : 'record', name: nt.v, line: nt.line, col: nt.col, end: nt.end, startLine: kwTok.line, startCol: kwTok.col };
    if (isUnion) d.cases = [];
    else d.fields = [];
    d.signature = d.kind + ' ' + d.name;
    parseMembers(d, isUnion);
    return d;
  };

  const short = (s) => (s.length > 60 ? s.slice(0, 57) + '...' : s);

  // Parses const, static, arena and type declarations, which end with their line.
  const parseSimple = (kind) => {
    const kwTok = cur.next();
    const startIdx = cur.i - 1;
    const nt = nameOf();
    if (!nt) return null;
    const d = { kind, name: nt.v, line: nt.line, col: nt.col, end: nt.end, startLine: kwTok.line, startCol: kwTok.col, type: null, typeText: '' };
    if (kind === 'type') {
      if (cur.punct('=')) {
        cur.next();
        ({ type: d.type, typeText: d.typeText } = typeAt());
      }
    } else if (cur.punct(':')) {
      cur.next();
      ({ type: d.type, typeText: d.typeText } = typeAt());
    }
    let head = joinTokens(toks, startIdx, cur.i);
    if (kind === 'arena' && cur.kw('in') && cur.ident(1)) {
      cur.next();
      d.lifetime = cur.next().v;
      head = joinTokens(toks, startIdx, cur.i);
    }
    // A static in core is one the code on the other cores may use.
    if (kind === 'static' && cur.kw('in') && cur.ident(1)) {
      cur.next();
      d.core = cur.next().v === 'core';
      head = joinTokens(toks, startIdx, cur.i);
    }
    if ((kind === 'const' || kind === 'static') && cur.punct('=')) {
      cur.next();
      const s = cur.i;
      cur.skipToNl();
      d.value = joinTokens(toks, s, cur.i);
      d.signature = head + ' = ' + short(d.value);
    } else {
      d.signature = head;
    }
    d.endLine = cur.last().line;
    cur.skipToNl();
    return d;
  };

  while (!cur.eof()) {
    const t = cur.peek();
    if (t.t === 'nl') {
      cur.next();
      continue;
    }
    const before = cur.i;
    let d = null;
    if (t.t === 'kw') {
      switch (t.v) {
        case 'use': {
          cur.next();
          const s = cur.peek();
          if (s.t === 'str') {
            cur.next();
            uses.push({ path: s.value, line: s.line, col: s.col, end: s.end });
          }
          break;
        }
        case 'proc':
          d = parseProc(false);
          break;
        case 'asm':
          d = parseProc(true);
          break;
        case 'handler':
          d = parseHandler();
          break;
        case 'record':
          d = parseRecord(false);
          break;
        case 'union':
          d = parseRecord(true);
          break;
        case 'const':
        case 'static':
        case 'type':
          d = parseSimple(t.v);
          break;
        case 'arena':
          if (cur.ident(1)) d = parseSimple('arena');
          break;
        default:
          break;
      }
    }
    if (d) decls.push(d);
    if (cur.i === before) cur.next();
    cur.skipToNl();
  }

  const docFor = (line) => {
    const lines = [];
    for (let l = line - 1; l >= 0 && ownComments.has(l); l--) lines.unshift(ownComments.get(l).text.trim());
    const tr = trailing.get(line);
    if (tr) lines.push(tr.text.trim());
    return lines.join('\n');
  };
  for (const d of decls) {
    d.file = file;
    d.doc = docFor(d.startLine !== undefined ? d.startLine : d.line);
    for (const m of d.fields || d.cases || []) {
      m.file = file;
      m.doc = docFor(m.line);
    }
    for (const p of d.params || []) p.file = file;
    for (const l of d.locals || []) l.file = file;
  }

  const lineStarts = [0];
  for (let k = 0; k < text.length; k++) if (text[k] === '\n') lineStarts.push(k + 1);

  return { file, text, decls, uses, asmBodies, comments, lineStarts };
}

// Returns the text of a 0-based line without its line break.
function lineText(info, line) {
  if (line < 0 || line >= info.lineStarts.length) return '';
  const s = info.lineStarts[line];
  const e = line + 1 < info.lineStarts.length ? info.lineStarts[line + 1] - 1 : info.text.length;
  return info.text.slice(s, e).replace(/\r$/, '');
}

// The procedure or handler whose lines include the given line.
function procAt(info, line) {
  for (const d of info.decls) {
    if ((d.kind === 'proc' || d.kind === 'asm proc' || d.kind === 'handler') && line >= d.startLine && line <= d.endLine) return d;
  }
  return null;
}

// The asm body that contains the given line, if any.
function asmBodyAt(info, line) {
  for (const a of info.asmBodies) {
    if (line >= a.startLine && line < (a.terminated ? a.endLine : a.endLine + 1)) return a;
  }
  return null;
}

module.exports = { parse, parseType, parseTypeText, typeToString, joinTokens, lineText, procAt, asmBodyAt, Cursor };
