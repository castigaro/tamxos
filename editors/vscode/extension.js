'use strict';
// VS Code entry point of the TamXL extension: connects the index, the editor features and tamxlc check to the editor.

const vscode = require('vscode');
const fs = require('fs');
const path = require('path');
const cp = require('child_process');
const { Index } = require('./lib/index');
const features = require('./lib/features');
const diagnostics = require('./lib/diagnostics');

const LANG = 'tamxl';
const SELECTOR = { language: LANG, scheme: 'file' };
const CHECK_TIMEOUT_MS = 30000;
const RUN_TIMEOUT_MS = 30000;

const CK = vscode.CompletionItemKind;
const COMPLETION_KIND = {
  function: CK.Function, struct: CK.Struct, enum: CK.Enum, typeParameter: CK.TypeParameter, variable: CK.Variable,
  constant: CK.Constant, field: CK.Field, enumMember: CK.EnumMember, keyword: CK.Keyword, module: CK.Module,
  event: CK.Event, file: CK.File, folder: CK.Folder, text: CK.Text,
};

const SK = vscode.SymbolKind;
const SYMBOL_KIND = {
  function: SK.Function, struct: SK.Struct, enum: SK.Enum, typeParameter: SK.TypeParameter, variable: SK.Variable,
  constant: SK.Constant, field: SK.Field, enumMember: SK.EnumMember, event: SK.Event, array: SK.Array,
};

function isTamxl(doc) {
  return doc.languageId === LANG && doc.uri.scheme === 'file';
}

// Runs tamxlc check for files and keeps the diagnostics of every checked root apart.
class Checker {
  constructor(index, output, collection) {
    this.index = index;
    this.output = output;
    this.collection = collection;
    this.timers = new Map();
    this.running = new Map();
    this.results = new Map();
    this.hinted = new Set();
  }

  config(uri) {
    return vscode.workspace.getConfiguration('tamxl', uri);
  }

  schedule(doc, delay) {
    if (!this.config(doc.uri).get('checkOnSave', true)) return;
    const key = this.index.key(doc.uri.fsPath);
    clearTimeout(this.timers.get(key));
    this.timers.set(key, setTimeout(() => {
      this.timers.delete(key);
      this.check(doc.uri);
    }, delay));
  }

  compiler(uri) {
    const own = vscode.workspace.getWorkspaceFolder(uri);
    const folders = [];
    for (const f of [own, ...(vscode.workspace.workspaceFolders || [])]) {
      if (f && !folders.includes(f.uri.fsPath)) folders.push(f.uri.fsPath);
    }
    const setting = String(this.config(uri).get('compilerPath') || '').trim();
    const candidates = diagnostics.compilerCandidates({ setting, folders, file: uri.fsPath });
    for (const c of candidates) {
      try {
        if (fs.statSync(c).isFile()) return { path: c, candidates };
      } catch (err) {
        // Not there; try the next candidate.
      }
    }
    return { path: null, candidates };
  }

  // Resolves the compiler or leaves one quiet note in the output channel per set of looked-up paths.
  compilerOrHint(uri) {
    const comp = this.compiler(uri);
    if (comp.path) return comp.path;
    const id = comp.candidates.join('|');
    if (!this.hinted.has(id)) {
      this.hinted.add(id);
      const more = comp.candidates.length > 1 ? ' and ' + (comp.candidates.length - 1) + ' other places' : '';
      this.output.appendLine('No tamxlc found at ' + (comp.candidates[0] || '(nowhere)') + more + '; TamXL diagnostics stay off.');
      this.output.appendLine('Build it with "cd seed && cargo build --release" or set tamxl.compilerPath.');
    }
    return null;
  }

  args(uri, command) {
    const args = [command];
    if (this.config(uri).get('checkRestricted', false)) args.push('--restricted');
    args.push(uri.fsPath);
    const prov = this.index.provider(uri.fsPath);
    if (prov) args.push(prov);
    return args;
  }

  rootFor(uri) {
    const folder = vscode.workspace.getWorkspaceFolder(uri);
    return folder ? folder.uri.fsPath : path.dirname(uri.fsPath);
  }

  check(uri) {
    const compiler = this.compilerOrHint(uri);
    if (!compiler) return;
    const file = uri.fsPath;
    const key = this.index.key(file);
    const prev = this.running.get(key);
    if (prev) prev.kill();
    const cwd = this.rootFor(uri);
    const child = cp.execFile(compiler, this.args(uri, 'check'), { cwd, timeout: CHECK_TIMEOUT_MS, windowsHide: true, maxBuffer: 4 << 20 }, (err, stdout, stderr) => {
      if (this.running.get(key) !== child) return;
      this.running.delete(key);
      if (err && typeof err.code === 'string') {
        this.output.appendLine('tamxlc could not start: ' + err.message);
        return;
      }
      if (err && err.killed) {
        this.output.appendLine('tamxlc check ' + file + ' stopped after ' + CHECK_TIMEOUT_MS / 1000 + ' s.');
        return;
      }
      const text = String(stderr) + '\n' + String(stdout);
      const entries = diagnostics.parseCheckOutput(text, cwd);
      if (err && !entries.length) this.output.appendLine('tamxlc check ' + file + ' exited with ' + err.code + ':\n' + text.trim());
      this.publish(key, file, entries);
    });
    this.running.set(key, child);
  }

  publish(key, file, entries) {
    const located = entries.map((e) => diagnostics.locate(e, { index: this.index, root: file }));
    const before = this.results.get(key) || [];
    this.results.set(key, located);
    this.refresh([...before, ...located].map((d) => d.file));
  }

  refresh(files) {
    const open = new Map();
    for (const doc of vscode.workspace.textDocuments) {
      if (doc.uri.scheme === 'file') open.set(this.index.key(doc.uri.fsPath), doc.uri);
    }
    const done = new Set();
    for (const f of files) {
      const k = this.index.key(f);
      if (done.has(k)) continue;
      done.add(k);
      const list = [];
      const seen = new Set();
      for (const res of this.results.values()) {
        for (const d of res) {
          if (this.index.key(d.file) !== k) continue;
          const id = d.line + ':' + d.startCol + ':' + d.message;
          if (seen.has(id)) continue;
          seen.add(id);
          const diag = new vscode.Diagnostic(new vscode.Range(d.line, d.startCol, d.line, d.endCol), d.message, vscode.DiagnosticSeverity.Error);
          diag.source = 'tamxlc';
          list.push(diag);
        }
      }
      this.collection.set(open.get(k) || vscode.Uri.file(f), list);
    }
  }

  forget(file) {
    const key = this.index.key(file);
    clearTimeout(this.timers.get(key));
    this.timers.delete(key);
    const child = this.running.get(key);
    if (child) child.kill();
    this.running.delete(key);
    const before = this.results.get(key) || [];
    this.results.delete(key);
    this.refresh(before.map((d) => d.file));
  }

  // Runs kmain of the file with tamxlc run and shows the output and the result.
  run(uri) {
    const compiler = this.compilerOrHint(uri);
    this.output.show(true);
    if (!compiler) return;
    const file = uri.fsPath;
    const cwd = this.rootFor(uri);
    const args = this.args(uri, 'run');
    this.output.appendLine('> tamxlc ' + args.join(' '));
    cp.execFile(compiler, args, { cwd, timeout: RUN_TIMEOUT_MS, windowsHide: true, maxBuffer: 4 << 20 }, (err, stdout, stderr) => {
      const out = (String(stderr) + String(stdout)).trimEnd();
      if (out) this.output.appendLine(out);
      if (err && typeof err.code === 'string') this.output.appendLine('tamxlc could not start: ' + err.message);
      else if (err && err.killed) this.output.appendLine('stopped after ' + RUN_TIMEOUT_MS / 1000 + ' s');
      else this.output.appendLine('exit code ' + (err ? err.code : 0));
      this.output.appendLine('');
      this.publish(this.index.key(file), file, diagnostics.parseCheckOutput(String(stderr), cwd));
    });
  }

  dispose() {
    for (const t of this.timers.values()) clearTimeout(t);
    for (const c of this.running.values()) c.kill();
    this.timers.clear();
    this.running.clear();
  }
}

function markdown(text) {
  const md = new vscode.MarkdownString(text || '');
  md.supportHtml = false;
  return md;
}

function toDocumentSymbol(s) {
  const r = s.range;
  const sel = new vscode.Range(s.selection.line, s.selection.col, s.selection.line, s.selection.end);
  let range = new vscode.Range(r.startLine, r.startCol, r.endLine, r.endCol);
  if (!range.contains(sel)) range = range.union(sel);
  const sym = new vscode.DocumentSymbol(s.name, s.detail, SYMBOL_KIND[s.kind] || SK.Variable, range, sel);
  sym.children = s.children.map(toDocumentSymbol);
  return sym;
}

function activate(context) {
  const index = new Index();
  const output = vscode.window.createOutputChannel('TamXL');
  const collection = vscode.languages.createDiagnosticCollection('tamxl');
  const checker = new Checker(index, output, collection);
  context.subscriptions.push(output, collection, checker);

  const sync = (doc) => {
    if (isTamxl(doc)) index.setOverlay(doc.uri.fsPath, doc.getText());
  };
  const fileOf = (doc) => {
    sync(doc);
    return doc.uri.fsPath;
  };

  for (const doc of vscode.workspace.textDocuments) {
    if (!isTamxl(doc)) continue;
    sync(doc);
    checker.schedule(doc, 500);
  }

  context.subscriptions.push(
    vscode.workspace.onDidOpenTextDocument((doc) => {
      if (!isTamxl(doc)) return;
      sync(doc);
      checker.schedule(doc, 300);
    }),
    vscode.workspace.onDidChangeTextDocument((e) => sync(e.document)),
    vscode.workspace.onDidSaveTextDocument((doc) => {
      if (!isTamxl(doc)) return;
      sync(doc);
      checker.schedule(doc, 50);
    }),
    vscode.workspace.onDidCloseTextDocument((doc) => {
      if (!isTamxl(doc)) return;
      index.clearOverlay(doc.uri.fsPath);
      checker.forget(doc.uri.fsPath);
    }),
  );

  context.subscriptions.push(vscode.languages.registerCompletionItemProvider(SELECTOR, {
    provideCompletionItems(doc, pos) {
      const items = features.complete(index, fileOf(doc), pos.line, pos.character);
      return items.map((it) => {
        const ci = new vscode.CompletionItem(it.label, COMPLETION_KIND[it.kind] !== undefined ? COMPLETION_KIND[it.kind] : CK.Text);
        ci.detail = it.detail;
        if (it.documentation) ci.documentation = markdown(it.documentation);
        ci.sortText = it.sortText;
        if (it.insertText) ci.insertText = it.insertText;
        if (it.range) ci.range = new vscode.Range(it.range.line, it.range.start, it.range.line, it.range.end);
        if (it.retrigger) ci.command = { command: 'editor.action.triggerSuggest', title: 'Suggest' };
        return ci;
      });
    },
  }, '.', '"', '/', '@'));

  context.subscriptions.push(vscode.languages.registerHoverProvider(SELECTOR, {
    provideHover(doc, pos) {
      const h = features.hover(index, fileOf(doc), pos.line, pos.character);
      if (!h) return null;
      const md = markdown();
      md.appendCodeblock(h.code, LANG);
      if (h.doc) md.appendMarkdown(h.doc);
      return new vscode.Hover(md, new vscode.Range(h.range.line, h.range.start, h.range.line, h.range.end));
    },
  }));

  context.subscriptions.push(vscode.languages.registerDefinitionProvider(SELECTOR, {
    provideDefinition(doc, pos) {
      return features.definition(index, fileOf(doc), pos.line, pos.character).map((l) =>
        new vscode.Location(vscode.Uri.file(l.file), new vscode.Range(l.line, l.col, l.line, l.end)));
    },
  }));

  context.subscriptions.push(vscode.languages.registerSignatureHelpProvider(SELECTOR, {
    provideSignatureHelp(doc, pos) {
      const s = features.signatureHelp(index, fileOf(doc), pos.line, pos.character);
      if (!s) return null;
      const help = new vscode.SignatureHelp();
      help.signatures = s.signatures.map((g) => {
        const si = new vscode.SignatureInformation(g.label, g.doc ? markdown(g.doc) : undefined);
        si.parameters = g.params.map((p) => new vscode.ParameterInformation(p));
        return si;
      });
      help.activeSignature = s.activeSignature;
      help.activeParameter = s.activeParameter;
      return help;
    },
  }, { triggerCharacters: ['(', ','], retriggerCharacters: [')'] }));

  context.subscriptions.push(vscode.languages.registerDocumentSymbolProvider(SELECTOR, {
    provideDocumentSymbols(doc) {
      const info = index.info(fileOf(doc));
      return info ? features.documentSymbols(info).map(toDocumentSymbol) : [];
    },
  }));

  let workspaceScan = null;
  const scanWorkspace = () => {
    if (!workspaceScan) {
      workspaceScan = vscode.workspace.findFiles('**/*.tmxl', '{**/node_modules/**,**/target/**,**/.git/**}', 10000).then((uris) => {
        index.addKnown(uris.map((u) => u.fsPath));
      });
      const watcher = vscode.workspace.createFileSystemWatcher('**/*.tmxl');
      watcher.onDidCreate((u) => index.addKnown([u.fsPath]));
      watcher.onDidDelete((u) => index.removeKnown(u.fsPath));
      context.subscriptions.push(watcher);
    }
    return workspaceScan;
  };

  context.subscriptions.push(vscode.languages.registerWorkspaceSymbolProvider({
    async provideWorkspaceSymbols(query) {
      await scanWorkspace();
      return features.workspaceSymbols(index, query).map((s) => new vscode.SymbolInformation(
        s.name, SYMBOL_KIND[s.kind] || SK.Variable, s.container,
        new vscode.Location(vscode.Uri.file(s.file), new vscode.Range(s.line, s.col, s.line, s.end))));
    },
  }));

  const activeTamxl = async () => {
    const ed = vscode.window.activeTextEditor;
    if (!ed || !isTamxl(ed.document)) {
      vscode.window.showInformationMessage('Open a saved .tmxl file first.');
      return null;
    }
    if (ed.document.isDirty) await ed.document.save();
    return ed.document;
  };

  context.subscriptions.push(
    vscode.commands.registerCommand('tamxl.checkFile', async () => {
      const doc = await activeTamxl();
      if (doc) checker.check(doc.uri);
    }),
    vscode.commands.registerCommand('tamxl.runFile', async () => {
      const doc = await activeTamxl();
      if (doc) checker.run(doc.uri);
    }),
  );
}

function deactivate() {}

module.exports = { activate, deactivate };
