'use strict';
// Shared paths and helpers of the extension's tests.

const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..', '..', '..');
const EXT = path.resolve(__dirname, '..');

function repo(...parts) {
  return path.join(ROOT, ...parts);
}

function read(...parts) {
  return fs.readFileSync(repo(...parts), 'utf8');
}

// Every .tmxl file below the given repository directories.
function tmxlFiles(...dirs) {
  const out = [];
  const walk = (d) => {
    for (const e of fs.readdirSync(d, { withFileTypes: true })) {
      const p = path.join(d, e.name);
      if (e.isDirectory()) walk(p);
      else if (e.name.endsWith('.tmxl')) out.push(p);
    }
  };
  for (const d of dirs) walk(repo(d));
  return out.sort();
}

// Puts text with a `|` cursor marker into the index as an open document and returns the cursor position; from skips a prefix, such as a real file, that may hold a `|` of its own.
function probe(index, file, textWithCursor, from = 0) {
  const at = textWithCursor.indexOf('|', from);
  if (at < 0) throw new Error('no cursor marker');
  const text = textWithCursor.slice(0, at) + textWithCursor.slice(at + 1);
  index.setOverlay(file, text);
  const before = text.slice(0, at);
  const line = before.split('\n').length - 1;
  const ch = at - (before.lastIndexOf('\n') + 1);
  return { line, ch };
}

// The 0-based line and column of the first occurrence of needle in a file's text.
function find(text, needle, offset = 0) {
  const k = text.indexOf(needle);
  if (k < 0) throw new Error('not found: ' + needle);
  const before = text.slice(0, k + offset);
  return { line: before.split('\n').length - 1, ch: k + offset - (before.lastIndexOf('\n') + 1) };
}

function compilerPath() {
  const exe = process.platform === 'win32' ? 'tamxlc.exe' : 'tamxlc';
  const p = repo('seed', 'target', 'release', exe);
  return fs.existsSync(p) ? p : null;
}

module.exports = { ROOT, EXT, repo, read, tmxlFiles, probe, find, compilerPath };
