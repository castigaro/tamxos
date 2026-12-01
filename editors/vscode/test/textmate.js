'use strict';
// A small TextMate tokenizer (begin/end, match, includes, captures) that runs the grammar on JavaScript regexes for tests.

class TextMate {
  constructor(grammar) {
    this.g = grammar;
    this.cache = new Map();
    this.resolved = new Map();
  }

  regex(src) {
    let r = this.cache.get(src);
    if (!r) {
      r = new RegExp(src, 'dg');
      this.cache.set(src, r);
    }
    return r;
  }

  // Flattens includes into the concrete match and begin rules, in order.
  rules(patterns) {
    let out = this.resolved.get(patterns);
    if (out) return out;
    out = [];
    const walk = (list, seen) => {
      for (const p of list || []) {
        if (p.include) {
          let target = null;
          if (p.include === '$self' || p.include === '$base') target = { patterns: this.g.patterns };
          else if (p.include.startsWith('#')) target = this.g.repository[p.include.slice(1)];
          if (!target) throw new Error('unknown include ' + p.include);
          if (seen.has(target)) continue;
          const next = new Set(seen).add(target);
          if (target.match || target.begin) out.push(target);
          else walk(target.patterns, next);
        } else if (p.match || p.begin) {
          out.push(p);
        } else {
          walk(p.patterns, seen);
        }
      }
    };
    walk(patterns, new Set());
    this.resolved.set(patterns, out);
    return out;
  }

  initialStack() {
    return [{ rule: null, patterns: this.g.patterns }];
  }

  /**
   * Tokenizes one line; returns the scopes of every character and the stack for the next line.
   */
  tokenizeLine(line, stack) {
    stack = stack.slice();
    const scopes = new Array(line.length);
    for (let i = 0; i < line.length; i++) scopes[i] = [];
    const base = (withContent = true) => {
      const s = [];
      stack.forEach((f, k) => {
        if (!f.rule) return;
        if (f.rule.name) s.push(f.rule.name);
        if (f.rule.contentName && (withContent || k < stack.length - 1)) s.push(f.rule.contentName);
      });
      return s;
    };
    const fill = (a, b, sc) => {
      for (let i = a; i < b; i++) scopes[i] = sc.slice();
    };
    const add = (a, b, name) => {
      for (let i = a; i < b; i++) scopes[i].push(name);
    };
    const captures = (m, caps) => {
      if (!caps) return;
      for (const [k, c] of Object.entries(caps)) {
        const ind = m.indices[+k];
        if (!ind) continue;
        const [a, b] = ind;
        if (c.name) add(a, b, c.name);
        if (c.patterns) {
          const sub = this.tokenizeWith(line.slice(a, b), c.patterns);
          for (let i = a; i < b; i++) scopes[i].push(...sub[i - a]);
        }
      }
    };
    let pos = 0;
    for (let guard = 0; guard < 10000; guard++) {
      const frame = stack[stack.length - 1];
      const rules = this.rules(frame.rule ? frame.rule.patterns : frame.patterns);
      let best = null;
      if (frame.rule && frame.rule.end) {
        const re = this.regex(frame.rule.end);
        re.lastIndex = pos;
        const m = re.exec(line);
        if (m) best = { m, kind: 'end' };
      }
      for (const r of rules) {
        const re = this.regex(r.match || r.begin);
        re.lastIndex = pos;
        const m = re.exec(line);
        if (m && (!best || m.index < best.m.index)) best = { m, kind: r.match ? 'match' : 'begin', rule: r };
      }
      if (!best) {
        fill(pos, line.length, base());
        break;
      }
      const m = best.m;
      fill(pos, m.index, base());
      const end = m.index + m[0].length;
      if (best.kind === 'end') {
        fill(m.index, end, base(false));
        captures(m, frame.rule.endCaptures || frame.rule.captures);
        stack.pop();
      } else if (best.kind === 'begin') {
        const sc = base();
        if (best.rule.name) sc.push(best.rule.name);
        fill(m.index, end, sc);
        captures(m, best.rule.beginCaptures || best.rule.captures);
        stack.push({ rule: best.rule });
      } else {
        const sc = base();
        if (best.rule.name) sc.push(best.rule.name);
        fill(m.index, end, sc);
        captures(m, best.rule.captures);
      }
      if (end === pos && best.kind === 'match') {
        if (pos >= line.length) break;
        fill(pos, pos + 1, base());
        pos++;
        continue;
      }
      pos = end;
      if (pos >= line.length && best.kind === 'match') {
        const top = stack[stack.length - 1];
        if (!top.rule) break;
      }
    }
    return { scopes, stack };
  }

  tokenizeWith(text, patterns) {
    return this.tokenizeLine(text, [{ rule: null, patterns }]).scopes;
  }

  // Tokenizes a whole source text line by line.
  tokenize(text) {
    let stack = this.initialStack();
    const lines = [];
    for (const line of text.split('\n')) {
      const r = this.tokenizeLine(line.replace(/\r$/, ''), stack);
      lines.push({ text: line, scopes: r.scopes, depth: stack.length });
      stack = r.stack;
    }
    return { lines, stack };
  }
}

module.exports = { TextMate };
