'use strict';
// Index of TamXL declarations: a file, every file it reaches through use, and the open documents.

const fs = require('fs');
const path = require('path');
const { parse } = require('./parser');

const VALUE_KINDS = new Set(['proc', 'asm proc', 'handler', 'static', 'const', 'arena']);
const TYPE_KINDS = new Set(['record', 'union', 'type']);
// The files that define the arch_* names, for x86 and for host tests; a program uses one of them (M85).
const PROVIDERS = ['arch/x86/arch.tmxl', 'arch/test/arch.tmxl'];
const ROOT = 'arch/x86/root.tmxl';
const KERNEL = 'arch/x86/kernel.tmxl';
const NEEDS_KERNEL = ['smp.tmxl', 'proc.tmxl', 'tamxl/run.tmxl'];

class Index {
  constructor(options = {}) {
    this.fs = options.fs || fs;
    this.statInterval = options.statInterval === undefined ? 1000 : options.statInterval;
    this.platform = options.platform || process.platform;
    this.entries = new Map();
    this.known = new Map();
    this.epoch = 0;
    this.memo = new Map();
  }

  key(p) {
    const r = path.resolve(p);
    return this.platform === 'win32' ? r.toLowerCase() : r;
  }

  entry(p) {
    const k = this.key(p);
    let e = this.entries.get(k);
    if (!e) {
      e = { path: path.resolve(p), overlay: null, overlayInfo: null, info: undefined, mtime: null, checkedAt: 0 };
      this.entries.set(k, e);
    }
    return e;
  }

  // Makes the text of an open document take the place of the file on disk.
  setOverlay(p, text) {
    const e = this.entry(p);
    if (e.overlay === text) return;
    e.overlay = text;
    e.overlayInfo = null;
    this.epoch++;
  }

  clearOverlay(p) {
    const e = this.entries.get(this.key(p));
    if (e && e.overlay !== null) {
      e.overlay = null;
      e.overlayInfo = null;
      e.checkedAt = 0;
      this.epoch++;
    }
  }

  hasOverlay(p) {
    const e = this.entries.get(this.key(p));
    return !!e && e.overlay !== null;
  }

  overlayPaths() {
    return [...this.entries.values()].filter((e) => e.overlay !== null).map((e) => e.path);
  }

  // Registers workspace files for workspace symbols.
  addKnown(paths) {
    for (const p of paths) this.known.set(this.key(p), path.resolve(p));
  }

  removeKnown(p) {
    this.known.delete(this.key(p));
  }

  // Parsed declarations of a file, from its open document or from disk; null when it cannot be read.
  info(p) {
    const e = this.entry(p);
    if (e.overlay !== null) {
      if (!e.overlayInfo) e.overlayInfo = parse(e.overlay, e.path);
      return e.overlayInfo;
    }
    const now = Date.now();
    if (e.info !== undefined && now - e.checkedAt < this.statInterval) return e.info;
    e.checkedAt = now;
    let st = null;
    try {
      st = this.fs.statSync(e.path);
    } catch (err) {
      st = null;
    }
    if (!st || !st.isFile()) {
      if (e.info !== null) {
        e.info = null;
        e.mtime = null;
        this.epoch++;
      }
      return null;
    }
    const mtime = st.mtimeMs + ':' + st.size;
    if (e.info && e.mtime === mtime) return e.info;
    let text;
    try {
      text = this.fs.readFileSync(e.path, 'utf8');
    } catch (err) {
      e.info = null;
      return null;
    }
    e.info = parse(text, e.path);
    e.mtime = mtime;
    this.epoch++;
    return e.info;
  }

  resolveUse(from, rel) {
    return path.resolve(path.dirname(from), rel);
  }

  // The file and every file it reaches through use, depth first in the order the compiler reads them.
  reachable(root) {
    const out = [];
    const seen = new Set();
    const stack = [path.resolve(root)];
    while (stack.length) {
      const p = stack.pop();
      const k = this.key(p);
      if (seen.has(k)) continue;
      seen.add(k);
      const info = this.info(p);
      if (!info) continue;
      out.push(info);
      for (let u = info.uses.length - 1; u >= 0; u--) stack.push(this.resolveUse(info.file, info.uses[u].path));
    }
    return out;
  }

  // The x86 provider of the arch_* names for a file whose uses reach no provider: arch/x86/arch.tmxl in the nearest folder above that has one, its kernel.tmxl when the file reaches smp.tmxl, proc.tmxl or tamxl/run.tmxl there, or its root.tmxl when that uses the file itself, as it does main.tmxl (M85).
  provider(root, files = this.reachable(root)) {
    const slash = (f) => f.split(path.sep).join('/');
    if (files.some((f) => PROVIDERS.some((p) => slash(f.file).endsWith('/' + p)))) return null;
    const self = this.key(path.resolve(root));
    let dir = path.dirname(path.resolve(root));
    for (;;) {
      const cand = path.join(dir, ...PROVIDERS[0].split('/'));
      if (this.info(cand)) {
        const top = path.join(dir, ...ROOT.split('/'));
        const info = this.info(top);
        if (info && info.uses.some((u) => this.key(this.resolveUse(top, u.path)) === self)) return top;
        const kernel = path.join(dir, ...KERNEL.split('/'));
        const needs = new Set(NEEDS_KERNEL.map((n) => this.key(path.join(dir, n))));
        if (this.info(kernel) && files.some((f) => needs.has(this.key(f.file)))) return kernel;
        return cand;
      }
      const up = path.dirname(dir);
      if (up === dir) return null;
      dir = up;
    }
  }

  // Declarations visible from a file: its reachable files, those of its provider and the other open documents.
  visible(root) {
    const rk = this.key(root);
    const m = this.memo.get(rk);
    const now = Date.now();
    if (m && m.epoch === this.epoch && now - m.time < this.statInterval) return m;
    const files = this.reachable(root);
    const prov = this.provider(root, files);
    if (prov) {
      const have = new Set(files.map((f) => this.key(f.file)));
      for (const f of this.reachable(prov)) if (!have.has(this.key(f.file))) files.push(f);
    }
    const reached = new Set(files.map((f) => this.key(f.file)));
    for (const p of this.overlayPaths()) {
      if (reached.has(this.key(p))) continue;
      const info = this.info(p);
      if (info) files.push(info);
    }
    const values = new Map();
    const types = new Map();
    for (const f of files) {
      for (const d of f.decls) {
        const map = TYPE_KINDS.has(d.kind) ? types : VALUE_KINDS.has(d.kind) ? values : null;
        if (!map) continue;
        if (!map.has(d.name)) map.set(d.name, []);
        map.get(d.name).push(d);
      }
    }
    const lifetimes = new Map();
    for (const list of values.values()) {
      for (const d of list) {
        if (d.kind === 'arena' && d.lifetime && !lifetimes.has(d.lifetime)) lifetimes.set(d.lifetime, d);
      }
    }
    const result = { epoch: this.epoch, time: now, files, values, types, lifetimes, reachedCount: reached.size };
    this.memo.set(rk, result);
    return result;
  }

  lookupValue(root, name) {
    return this.visible(root).values.get(name) || [];
  }

  lookupType(root, name) {
    return this.visible(root).types.get(name) || [];
  }

  // Every file the index knows: workspace files, open documents and files read so far.
  allInfos() {
    const keys = new Set([...this.known.keys(), ...this.entries.keys()]);
    const out = [];
    for (const k of keys) {
      const p = this.known.get(k) || this.entries.get(k).path;
      const info = this.info(p);
      if (info) out.push(info);
    }
    return out;
  }
}

module.exports = { Index, VALUE_KINDS, TYPE_KINDS };
