'use strict';
// Activates extension.js against a small stand-in for the vscode module and drives its providers and the checker.

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');
const Module = require('module');
const { repo, read, compilerPath, ROOT } = require('./helpers');

class Position {
  constructor(line, character) {
    this.line = line;
    this.character = character;
  }
}

class Range {
  constructor(a, b, c, d) {
    this.start = new Position(a, b);
    this.end = new Position(c, d);
  }

  contains(r) {
    const le = (p, q) => p.line < q.line || (p.line === q.line && p.character <= q.character);
    return le(this.start, r.start) && le(r.end, this.end);
  }

  union(r) {
    const lt = (p, q) => p.line < q.line || (p.line === q.line && p.character < q.character);
    const s = lt(r.start, this.start) ? r.start : this.start;
    const e = lt(this.end, r.end) ? r.end : this.end;
    return new Range(s.line, s.character, e.line, e.character);
  }
}

function makeVscode(state) {
  const event = (list) => (fn) => {
    list.push(fn);
    return { dispose() {} };
  };
  const kinds = (names) => Object.fromEntries(names.map((n, i) => [n, i]));
  return {
    Position,
    Range,
    CompletionItemKind: kinds(['Text', 'Function', 'Struct', 'Enum', 'TypeParameter', 'Variable', 'Constant', 'Field', 'EnumMember', 'Keyword', 'Module', 'Event', 'File', 'Folder']),
    SymbolKind: kinds(['Function', 'Struct', 'Enum', 'TypeParameter', 'Variable', 'Constant', 'Field', 'EnumMember', 'Event', 'Array']),
    DiagnosticSeverity: { Error: 0, Warning: 1 },
    Uri: { file: (p) => ({ scheme: 'file', fsPath: path.resolve(p), toString: () => 'file://' + path.resolve(p).toLowerCase() }) },
    CompletionItem: class { constructor(label, kind) { this.label = label; this.kind = kind; } },
    MarkdownString: class {
      constructor(v) { this.value = v || ''; }
      appendCodeblock(code, lang) { this.value += '\n```' + lang + '\n' + code + '\n```\n'; return this; }
      appendMarkdown(t) { this.value += t; return this; }
    },
    Hover: class { constructor(contents, range) { this.contents = contents; this.range = range; } },
    Location: class { constructor(uri, range) { this.uri = uri; this.range = range; } },
    SignatureHelp: class {},
    SignatureInformation: class { constructor(label, doc) { this.label = label; this.documentation = doc; this.parameters = []; } },
    ParameterInformation: class { constructor(label) { this.label = label; } },
    DocumentSymbol: class { constructor(name, detail, kind, range, sel) { Object.assign(this, { name, detail, kind, range, selectionRange: sel, children: [] }); } },
    SymbolInformation: class { constructor(name, kind, container, location) { Object.assign(this, { name, kind, containerName: container, location }); } },
    Diagnostic: class { constructor(range, message, severity) { Object.assign(this, { range, message, severity }); } },
    workspace: {
      textDocuments: state.docs,
      workspaceFolders: [{ uri: { fsPath: ROOT } }],
      getWorkspaceFolder: () => ({ uri: { fsPath: ROOT } }),
      getConfiguration: () => ({ get: (k, d) => (k in state.config ? state.config[k] : d) }),
      onDidOpenTextDocument: event(state.on.open),
      onDidChangeTextDocument: event(state.on.change),
      onDidSaveTextDocument: event(state.on.save),
      onDidCloseTextDocument: event(state.on.close),
      findFiles: async () => [repo('kernel/arch/x86/ctx.tmxl'), repo('kernel/pci.tmxl')].map((p) => ({ fsPath: p })),
      createFileSystemWatcher: () => ({ onDidCreate() {}, onDidDelete() {}, dispose() {} }),
    },
    window: {
      createOutputChannel: () => ({ lines: state.output, appendLine: (l) => state.output.push(l), show() {}, dispose() {} }),
      activeTextEditor: null,
      showInformationMessage() {},
    },
    languages: {
      createDiagnosticCollection: () => ({ set: (uri, list) => state.diags.set(uri.fsPath.toLowerCase(), list), dispose() {} }),
      registerCompletionItemProvider: (sel, p) => { state.providers.completion = p; return { dispose() {} }; },
      registerHoverProvider: (sel, p) => { state.providers.hover = p; return { dispose() {} }; },
      registerDefinitionProvider: (sel, p) => { state.providers.definition = p; return { dispose() {} }; },
      registerSignatureHelpProvider: (sel, p) => { state.providers.signature = p; return { dispose() {} }; },
      registerDocumentSymbolProvider: (sel, p) => { state.providers.symbols = p; return { dispose() {} }; },
      registerWorkspaceSymbolProvider: (p) => { state.providers.workspace = p; return { dispose() {} }; },
    },
    commands: { registerCommand: (id, fn) => { state.commands[id] = fn; return { dispose() {} }; } },
  };
}

function doc(file, text) {
  return {
    languageId: 'tamxl',
    uri: { scheme: 'file', fsPath: file },
    text,
    isDirty: false,
    getText() { return this.text; },
  };
}

function loadExtension(state) {
  const vscode = makeVscode(state);
  const resolve = Module._resolveFilename;
  Module._resolveFilename = function (request, ...rest) {
    return request === 'vscode' ? 'vscode' : resolve.call(this, request, ...rest);
  };
  require.cache.vscode = { id: 'vscode', filename: 'vscode', loaded: true, exports: vscode };
  try {
    const p = require.resolve('../extension.js');
    delete require.cache[p];
    return require(p);
  } finally {
    Module._resolveFilename = resolve;
  }
}

async function until(cond, ms = 15000) {
  const t0 = Date.now();
  while (!cond()) {
    if (Date.now() - t0 > ms) throw new Error('timed out');
    await new Promise((r) => setTimeout(r, 25));
  }
}

test('activation registers the providers, which answer on a real file', async () => {
  const file = repo('docs/course/examples/16-list.tmxl');
  const d = doc(file, read('docs/course/examples/16-list.tmxl'));
  const state = { docs: [d], on: { open: [], change: [], save: [], close: [] }, providers: {}, commands: {}, config: { checkOnSave: false }, output: [], diags: new Map() };
  const ext = loadExtension(state);
  const subs = [];
  ext.activate({ subscriptions: subs });
  assert.ok(subs.length >= 10);
  const lines = d.text.split('\n');
  const ln = lines.findIndex((l) => l.includes('c.value <- v'));
  const items = state.providers.completion.provideCompletionItems(d, new Position(ln, lines[ln].indexOf('c.') + 2));
  assert.deepEqual(items.map((i) => i.label), ['value', 'next']);
  const h = state.providers.hover.provideHover(d, new Position(ln, lines[ln].indexOf('value') + 1));
  assert.match(h.contents.value, /```tamxl\nvalue : u64\n```/);
  const callLn = lines.findIndex((l) => l.includes('c = push(head'));
  const defs = state.providers.definition.provideDefinition(d, new Position(callLn, lines[callLn].indexOf('push') + 1));
  assert.equal(defs[0].range.start.line, lines.findIndex((l) => l.startsWith('proc push')));
  const sig = state.providers.signature.provideSignatureHelp(d, new Position(callLn, lines[callLn].indexOf('i * 10')));
  assert.equal(sig.signatures[0].label, 'push(head: cells@Cell, v: u64) -> cells@Cell in work');
  assert.equal(sig.activeParameter, 1);
  const syms = state.providers.symbols.provideDocumentSymbols(d);
  assert.deepEqual(syms.map((s) => s.name), ['Cell', 'cells', 'push', 'sum', 'build', 'kmain']);
  assert.deepEqual(syms[0].children.map((s) => s.name), ['value', 'next']);
  const ws = await state.providers.workspace.provideWorkspaceSymbols('IrqFr');
  assert.ok(ws.some((s) => s.name === 'IrqFrame' && s.containerName === 'ctx.tmxl'));
  d.text = d.text.replace('proc sum(', 'proc total(');
  state.on.change.forEach((fn) => fn({ document: d }));
  assert.ok(state.providers.symbols.provideDocumentSymbols(d).some((s) => s.name === 'total'));
  for (const s of subs) s.dispose();
});

test('saving a broken file publishes the compiler error on the right file; fixing it clears it', { skip: !compilerPath() && 'tamxlc is not built' }, async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'tamxl-ext-'));
  try {
    const lib = path.join(dir, 'lib.tmxl');
    const main = path.join(dir, 'main.tmxl');
    fs.writeFileSync(lib, 'proc helper() -> u64 in any\n    return missing_name\nend\n');
    fs.writeFileSync(main, 'use "lib.tmxl"\n\nproc kmain(u: u64) -> u64 in boot\n    return helper()\nend\n');
    const d = doc(main, fs.readFileSync(main, 'utf8'));
    const state = { docs: [], on: { open: [], change: [], save: [], close: [] }, providers: {}, commands: {}, config: {}, output: [], diags: new Map() };
    const ext = loadExtension(state);
    const subs = [];
    ext.activate({ subscriptions: subs });
    state.docs.push(d);
    state.on.open.forEach((fn) => fn(d));
    await until(() => state.diags.has(lib.toLowerCase()));
    const [diag] = state.diags.get(lib.toLowerCase());
    assert.equal(diag.message, "unknown name 'missing_name'");
    assert.deepEqual([diag.range.start.line, diag.range.start.character, diag.range.end.character], [1, 11, 23]);
    assert.equal(diag.source, 'tamxlc');
    fs.writeFileSync(lib, 'proc helper() -> u64 in any\n    return 3\nend\n');
    state.on.save.forEach((fn) => fn(d));
    await until(() => state.diags.get(lib.toLowerCase()).length === 0);
    assert.deepEqual(state.output, []);
    for (const s of subs) s.dispose();
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('without a compiler the checker stays quiet apart from one hint', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'tamxl-nocomp-'));
  try {
    const file = path.join(dir, 'a.tmxl');
    fs.writeFileSync(file, 'proc kmain(u: u64) -> u64 in boot\n    return x\nend\n');
    const d = doc(file, fs.readFileSync(file, 'utf8'));
    const state = { docs: [], on: { open: [], change: [], save: [], close: [] }, providers: {}, commands: {}, config: { compilerPath: path.join(dir, 'nothing', 'tamxlc.exe') }, output: [], diags: new Map() };
    const ext = loadExtension(state);
    const subs = [];
    ext.activate({ subscriptions: subs });
    state.on.open.forEach((fn) => fn(d));
    state.on.save.forEach((fn) => fn(d));
    await new Promise((r) => setTimeout(r, 700));
    state.on.save.forEach((fn) => fn(d));
    await new Promise((r) => setTimeout(r, 300));
    assert.equal(state.diags.size, 0);
    assert.equal(state.output.length, 2);
    assert.match(state.output[0], /^No tamxlc found at .*nothing/);
    for (const s of subs) s.dispose();
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
