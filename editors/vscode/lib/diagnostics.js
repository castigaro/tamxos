'use strict';
// Reads the error lines of `tamxlc check` and places them on the right file, line and word.

const path = require('path');
const { lineText } = require('./parser');

/**
 * Parses compiler output into entries: { file, line, message, asmProc?, asmLine?, missing?, noLine? }.
 * Lines are 1-based as the compiler prints them; 0 means the compiler gave none.
 */
function parseCheckOutput(output, cwd) {
  const abs = (p) => path.resolve(cwd || '.', p);
  const out = [];
  for (const raw of String(output).split(/\r?\n/)) {
    const line = raw.trimEnd();
    if (!line.startsWith('error: ')) continue;
    let m;
    if ((m = /^error: cannot read (.+?): (.*)$/.exec(line))) {
      out.push({ file: null, line: 0, missing: abs(m[1]), message: 'cannot read ' + m[1] + ': ' + m[2] });
    } else if ((m = /^error: (.+?):(\d+) \(asm proc ([^)]*)\):(\d+): (.*)$/.exec(line))) {
      out.push({ file: abs(m[1]), line: +m[2], asmProc: m[3], asmLine: +m[4], message: m[5] + ' (asm proc ' + m[3] + ')' });
    } else if ((m = /^error: (.+?):line (\d+): (.*)$/.exec(line))) {
      out.push({ file: abs(m[1]), line: +m[2], message: m[3] });
    } else if ((m = /^error: (.+?):(\d+): (.*)$/.exec(line))) {
      out.push({ file: abs(m[1]), line: +m[2], message: m[3] });
    } else if ((m = /^error: (.+?\.tmxl):(?!\d)(.*)$/.exec(line))) {
      out.push({ file: abs(m[1]), line: 0, noLine: true, message: m[2].trim() });
    } else {
      out.push({ file: null, line: 0, message: line.slice('error: '.length) });
    }
  }
  return out;
}

function escapeRegExp(s) {
  return s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

// The columns a message points at on a line: a quoted name when it occurs there, else the whole code.
function rangeOnLine(text, message) {
  const code = text.replace(/--.*$/, '').trimEnd();
  const first = code.length - code.trimStart().length;
  const names = [...String(message).matchAll(/'([^']+)'/g)].map((m) => m[1]);
  for (const n of names) {
    const re = /^[A-Za-z_]\w*$/.test(n) ? new RegExp('\\b' + escapeRegExp(n) + '\\b') : new RegExp(escapeRegExp(n));
    const m = re.exec(code);
    if (m) return { startCol: m.index, endCol: m.index + m[0].length };
  }
  if (code.length === first) return { startCol: 0, endCol: text.length };
  return { startCol: first, endCol: code.length };
}

/**
 * Places a parsed entry: { file, line (0-based), startCol, endCol, message }.
 * The index supplies the files' text and asm bodies; root is the checked file.
 */
function locate(entry, { index, root }) {
  if (entry.missing) {
    const want = index.key(entry.missing);
    for (const info of index.reachable(root)) {
      for (const u of info.uses) {
        if (index.key(index.resolveUse(info.file, u.path)) === want) {
          return { file: info.file, line: u.line, startCol: u.col, endCol: u.end, message: entry.message };
        }
      }
    }
    return { file: path.resolve(root), line: 0, startCol: 0, endCol: 0, message: entry.message };
  }
  const file = entry.file || path.resolve(root);
  const info = index.info(file);
  let line = entry.line ? entry.line - 1 : 0;
  if (info) {
    if (entry.asmProc !== undefined) {
      line = entry.line - 1 + entry.asmLine;
    } else if (entry.noLine && /asm proc without/.test(entry.message)) {
      const open = info.asmBodies.find((b) => !b.terminated);
      line = open ? open.headerLine : 0;
    }
    line = Math.max(0, Math.min(line, info.lineStarts.length - 1));
    const text = lineText(info, line);
    if (!text.trim() && line > 0 && entry.line) {
      for (let l = line; l > 0; l--) {
        if (lineText(info, l).trim()) {
          line = l;
          break;
        }
      }
    }
    return Object.assign({ file, line, message: entry.message }, rangeOnLine(lineText(info, line), entry.message));
  }
  return { file, line, startCol: 0, endCol: 0, message: entry.message };
}

/**
 * Paths where the compiler may live, in the order they are tried.
 * setting: tamxl.compilerPath; folders: workspace folders, the file's own first; file: the checked file.
 */
function compilerCandidates({ setting, folders = [], file, platform = process.platform }) {
  const exe = platform === 'win32' ? 'tamxlc.exe' : 'tamxlc';
  const out = [];
  const add = (p) => {
    const r = path.resolve(p);
    if (!out.includes(r)) out.push(r);
  };
  if (setting) {
    for (const folder of folders.length ? folders : [path.dirname(file || '.')]) {
      const s = setting.replace(/\$\{workspaceFolder\}/g, folder);
      add(path.isAbsolute(s) ? s : path.join(folder, s));
    }
    return out;
  }
  for (const folder of folders) add(path.join(folder, 'seed', 'target', 'release', exe));
  if (file) {
    let d = path.dirname(path.resolve(file));
    for (;;) {
      add(path.join(d, 'seed', 'target', 'release', exe));
      const up = path.dirname(d);
      if (up === d) break;
      d = up;
    }
  }
  return out;
}

module.exports = { parseCheckOutput, rangeOnLine, locate, compilerCandidates };
