'use strict';
// Tokenizer for TamXL that follows the seed lexer and keeps positions, comments and asm bodies.

const KEYWORDS = [
  'use', 'proc', 'asm', 'record', 'static', 'const', 'var', 'in', 'trust', 'as',
  'if', 'then', 'elif', 'else', 'while', 'do', 'loop', 'for', 'break', 'continue',
  'return', 'end', 'and', 'or', 'not', 'xor', 'true', 'false', 'embed', 'align',
  'sizeof', 'handler', 'secret', 'union', 'match', 'case', 'is', 'type', 'arena',
];
const KEYWORD_SET = new Set(KEYWORDS);

// Longest first, as the seed matches them: the compound assignments and `..=` before the operators they start with.
const PUNCTS = [
  '<<=', '>>=', '..=', '->', '<-', '..', '==', '!=', '<=', '>=', '<<', '>>', '+=', '-=', '*=', '/=', '%=', '&=', '|=',
  '+', '-', '*', '/', '%', '&', '|', '~', '^', '@', '(', ')', '[', ']', ',', ':', ';', '.', '=', '<', '>',
];

// The compound assignments; `xor=` comes from the word `xor` followed directly by `=` and no second `=`.
const COMPOUND = new Set(['+=', '-=', '*=', '/=', '%=', '&=', '|=', 'xor=', '<<=', '>>=']);

// Keywords that start a top-level declaration when they are the first token of a line.
const DECL_STARTS = new Set(['use', 'proc', 'asm', 'record', 'union', 'const', 'static', 'type', 'handler']);

const ESCAPES = { n: '\n', r: '\r', t: '\t', '0': '\0', '\\': '\\', "'": "'", '"': '"' };

// A floating-point literal as the compiler scans it: a point needs a digit after it, an exponent a digit, a hexadecimal one a point or p.
const FLOAT_RE = /^(?:0x[0-9A-Fa-f_]*(?:\.[0-9A-Fa-f][0-9A-Fa-f_]*)?[pP][+-]?[0-9]*|0x[0-9A-Fa-f_]*\.[0-9A-Fa-f][0-9A-Fa-f_]*|[0-9][0-9_]*\.[0-9][0-9_]*(?:[eE][+-]?[0-9]+)?|[0-9][0-9_]*[eE][+-]?[0-9]+)/;

function isDigit(c) {
  return c >= '0' && c <= '9';
}

function isAlpha(c) {
  return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c === '_';
}

function isAlnum(c) {
  return isAlpha(c) || isDigit(c);
}

// Decodes the escapes of a quoted literal body; unknown escapes keep the character.
function unescape(body) {
  let out = '';
  for (let i = 0; i < body.length; i++) {
    const c = body[i];
    if (c !== '\\' || i + 1 >= body.length) {
      out += c;
      continue;
    }
    const e = body[i + 1];
    if (e === 'x' && /^[0-9A-Fa-f]{2}$/.test(body.slice(i + 2, i + 4))) {
      out += String.fromCharCode(parseInt(body.slice(i + 2, i + 4), 16));
      i += 3;
    } else {
      out += ESCAPES[e] !== undefined ? ESCAPES[e] : e;
      i += 1;
    }
  }
  return out;
}

/**
 * Splits TamXL source into tokens.
 * Token: { t: 'ident'|'kw'|'num'|'str'|'char'|'punct'|'asm'|'nl'|'bad'|'eof', v, line, col, end, off, endOff, bol }.
 * Lines and columns are 0-based; newlines inside ( ) and [ ] are dropped as in the seed.
 */
function lex(text) {
  const toks = [];
  const comments = [];
  const asmBodies = [];
  const n = text.length;
  let i = 0;
  let line = 0;
  let lineStart = 0;
  let depth = 0;
  let atLineStart = true;
  let lineHasCode = false;
  let asmHeader = false;
  let asmHeaderLine = 0;

  const push = (tok) => {
    toks.push(tok);
    return tok;
  };

  while (i < n) {
    const c = text[i];
    if (c === '\n') {
      push({ t: 'nl', v: '\n', line, col: i - lineStart, end: i - lineStart + 1, off: i, endOff: i + 1, bol: false, depth: asmHeader ? 0 : depth });
      i++;
      line++;
      lineStart = i;
      atLineStart = true;
      lineHasCode = false;
      if (asmHeader) {
        asmHeader = false;
        depth = 0;
        const bodyStart = line;
        const bodyOff = i;
        let found = false;
        while (i <= n) {
          let j = text.indexOf('\n', i);
          if (j < 0) j = n;
          const raw = text.slice(i, j);
          if (raw.trim() === 'end') {
            const col = raw.indexOf('end');
            push({ t: 'asm', v: text.slice(bodyOff, i), line: bodyStart, col: 0, end: 0, endLine: line - 1, off: bodyOff, endOff: i, bol: true, headerLine: asmHeaderLine });
            push({ t: 'kw', v: 'end', line, col, end: col + 3, off: i + col, endOff: i + col + 3, bol: true });
            asmBodies.push({ headerLine: asmHeaderLine, startLine: bodyStart, endLine: line, terminated: true });
            push({ t: 'nl', v: '\n', line, col: j - i, end: j - i + 1, off: j, endOff: j + 1, bol: false, depth: 0 });
            i = j + 1;
            line++;
            lineStart = i;
            found = true;
            break;
          }
          if (j >= n) {
            i = n;
            break;
          }
          i = j + 1;
          line++;
          lineStart = i;
        }
        if (!found) {
          push({ t: 'asm', v: text.slice(bodyOff), line: bodyStart, col: 0, end: 0, endLine: line, off: bodyOff, endOff: n, bol: true, headerLine: asmHeaderLine, unterminated: true });
          asmBodies.push({ headerLine: asmHeaderLine, startLine: bodyStart, endLine: line, terminated: false });
          i = n;
        }
      }
      continue;
    }
    if (c === ' ' || c === '\t' || c === '\r') {
      i++;
      continue;
    }
    if (c === '-' && text[i + 1] === '-') {
      let j = text.indexOf('\n', i);
      if (j < 0) j = n;
      comments.push({ line, col: i - lineStart, text: text.slice(i + 2, j).replace(/\r$/, ''), own: !lineHasCode });
      i = j;
      continue;
    }
    const bol = atLineStart;
    atLineStart = false;
    lineHasCode = true;
    const col = i - lineStart;
    const start = i;
    if (isDigit(c)) {
      const fl = FLOAT_RE.exec(text.slice(i, i + 4096));
      if (fl) i += fl[0].length;
      while (i < n && isAlnum(text[i])) i++;
      push({ t: 'num', v: text.slice(start, i), line, col, end: col + i - start, off: start, endOff: i, bol });
    } else if (isAlpha(c)) {
      while (i < n && isAlnum(text[i])) i++;
      const word = text.slice(start, i);
      if (word === 'xor' && text[i] === '=' && text[i + 1] !== '=') {
        i++;
        push({ t: 'punct', v: 'xor=', line, col, end: col + 4, off: start, endOff: i, bol });
        continue;
      }
      const kw = KEYWORD_SET.has(word);
      if (kw && bol) {
        if (DECL_STARTS.has(word) || (word === 'arena' && /^[ \t]+[A-Za-z_]/.test(text.slice(i, i + 64)))) depth = 0;
        if (word === 'asm') {
          asmHeader = true;
          asmHeaderLine = line;
        }
      }
      push({ t: kw ? 'kw' : 'ident', v: word, line, col, end: col + i - start, off: start, endOff: i, bol });
    } else if (c === '"' || c === "'") {
      i++;
      let closed = false;
      while (i < n && text[i] !== '\n') {
        if (text[i] === '\\') {
          i += text[i + 1] === '\n' || i + 1 >= n ? 1 : 2;
          continue;
        }
        if (text[i] === c) {
          i++;
          closed = true;
          break;
        }
        i++;
      }
      let rawEnd = i;
      if (!closed && text[rawEnd - 1] === '\r') rawEnd--;
      const raw = text.slice(start, rawEnd);
      const body = closed ? raw.slice(1, -1) : raw.slice(1);
      push({ t: c === '"' ? 'str' : 'char', v: raw, value: unescape(body), line, col, end: col + rawEnd - start, off: start, endOff: rawEnd, bol, unterminated: !closed });
    } else {
      let p = null;
      for (const cand of PUNCTS) {
        if (text.startsWith(cand, i)) {
          p = cand;
          break;
        }
      }
      if (p) {
        if (p === '(' || p === '[') depth++;
        else if ((p === ')' || p === ']') && depth > 0) depth--;
        i += p.length;
        push({ t: 'punct', v: p, line, col, end: col + p.length, off: start, endOff: i, bol });
        continue;
      }
      i++;
      push({ t: 'bad', v: c, line, col, end: col + 1, off: start, endOff: i, bol });
    }
  }
  push({ t: 'nl', v: '', line, col: i - lineStart, end: i - lineStart, off: n, endOff: n, bol: false, depth: 0 });
  push({ t: 'eof', v: '', line, col: i - lineStart, end: i - lineStart, off: n, endOff: n, bol: false });
  return { toks: dropInnerNewlines(toks), comments, asmBodies };
}

// Removes newline tokens that the seed drops because they lie inside parentheses or brackets.
function dropInnerNewlines(toks) {
  return toks.filter((t) => t.t !== 'nl' || !t.depth);
}

module.exports = { lex, unescape, KEYWORDS, KEYWORD_SET, PUNCTS, COMPOUND, DECL_STARTS, isAlpha, isAlnum, isDigit };
