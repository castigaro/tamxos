# TamXL for VS Code

Editor support for TamXL (`.tmxl`), the language TamXOs is written in: syntax
highlighting in the look of the course videos, the colour theme
"TamXOs Dark", snippets, IntelliSense from a small declaration index, and
diagnostics from the real compiler, `tamxlc check`.

The extension is plain JavaScript (CommonJS) and JSON: no npm dependencies,
no build step. VS Code provides the `vscode` module at run time.

## Features

- **Highlighting** (`syntaxes/tamxl.tmLanguage.json`, scope `source.tamxl`):
  the 39 keywords, the contexts after `in` (`boot`, `irq`, `thread`, `any`, `core`)
  and arena lifetimes, `at` in a `handler` header, the built-in types
  (`u8` … `u64`, `i8` … `i64`, `bool`, `str`, `u16be`, `u32be`), pointer
  spaces (`mem@`, `port@`, `mmio@`, `phys@`, `frame@`, arena names before
  `@`), `secret`, `@` and `^`, `<-` and `->`, numbers (decimal, `0x`, `0b`,
  `_` separators; malformed ones such as `0X1F` are marked), strings and
  character literals with their escapes (unknown escapes are marked),
  comments, intrinsic calls (`cpu.…`, `mem.…`, `sys.…`, `arena.…`), names at
  their declaration, record fields and union cases. `asm proc` bodies use
  the assembler dialect: mnemonics, registers, size keywords, directives,
  labels, numbers and comments, up to the line that holds only `end`. The
  scope names are the usual TextMate ones, so other themes colour TamXL
  sensibly too.
- **Editing**: `--` line comments, brackets, auto-closing and surrounding
  pairs for `()`, `[]`, `""` and `''`, indentation after lines that open a
  block (`proc`, `asm proc`, `handler`, `record`, `union`, `if … then`,
  `elif`, `else`, `while … do`, `for … do`, `loop`, `match`,
  `case … then`) but not after one-line forms such as
  `if n == 0 then break end`, outdent on `end`, `elif`, `else` and `case`,
  folding by indentation, four spaces per level.
- **Snippets**: `kmain` (a program), `test` (a host test as in
  `kernel/tests/`, returning the number of the first failed check), `proc`,
  `procv`, `asm`, `record`, `union`, `static`, `const`, `if`, `ifelse`,
  `while`, `for`, `forr` (`..=`, `by` and `reverse`), `loop`, `match`,
  `matchv` (a `match` on values and ranges).
- **IntelliSense**, see below.
- **Diagnostics** from `tamxlc check` on open and save, see below.
- **Commands**: "TamXL: Check File with tamxlc" and "TamXL: Run File with
  tamxlc" (`tamxlc run`; the output and `result: N` appear in the "TamXL"
  output channel). Both save the file first.

## IntelliSense

The index (`lib/`) parses declarations, not whole programs. For the open
file it collects `proc`, `asm proc`, `handler`, `record` with its fields,
`union` with its cases, `static`, `const`, `type` and `arena` from the file
and from every file it reaches through `use "…"` (relative to the using
file, transitively, each file once), plus the other open `.tmxl` documents.
Open documents count with their unsaved text; files on disk are re-read
when they change.

- **Outline and breadcrumbs**: the declarations of the file, with fields
  and cases below their record or union.
- **Workspace symbols** (Ctrl+T): the declarations of every `.tmxl` file in
  the workspace (`target/`, `node_modules/` and `.git/` are skipped).
- **Completion**: keywords, built-in types, the declared names with their
  kind and signature, the parameters and locals of the current procedure;
  contexts and lifetimes after `in`; types after `:`, `->`, `@`, `as`,
  `trust` and `sizeof(`; record fields after `name.`; union cases after
  `Union.`, `is` and `case`; intrinsics with their signatures after `cpu.`,
  `mem.`, `sys.` and `arena.`; file and folder names inside `use "…"`.
- **Hover**: the declaration line (the signature; the whole layout for a
  record or union) and the comment lines directly above it, a trailing
  comment on the same line, and the file it comes from. Locals show their
  declared or inferred type, built-in types, contexts, spaces and
  intrinsics a short description.
- **Go to definition** (F12, Ctrl+click) on names, fields, cases and locals,
  and on the path of a `use "…"` line.
- **Signature help** inside a call of a procedure, of a procedure-typed
  static, field or parameter (`s.write(…)`), of an intrinsic (both forms of
  `arena.new`) and of a union literal (`Shape.Circle(…)`).

### Limits of the heuristics

- The type of `x` in `x.` is found from the declaration of `x`: a
  parameter, a `var` with a type, a static or constant, or a binding whose
  initializer is a call, an `arena.new`, `&place`, `trust T`, `… as T`, a
  literal or a chain of fields, indices and calls. Chains such as
  `a.b[i].c.` and `f(x).` work; arbitrary arithmetic does not, and a name
  bound twice is taken from its last binding above the cursor, whatever
  block it is in.
- A case binding (`case Key(code)`, `is Click(pos)`) takes the payload type
  of the first union that has a case of that name.
- Lookups follow TamXL's two namespaces (values and type names) but not
  every rule of the checker; when a name is declared twice, the first
  declaration found wins and the hover says how many there are.
- Only the current line is read for the text before the cursor, except for
  signature help, which looks back up to 40 lines inside the procedure.
- The index sees the files a file uses and the open documents, not the
  whole program a file belongs to: a module checked through
  `kernel/main.tmxl` may call procedures it does not `use` itself, and
  those are not offered while only that module is open.
- Nothing is offered inside comments, strings and `asm proc` bodies (hover
  and go to definition still find procedures and statics named there).

## Diagnostics

On open and on save of a `.tmxl` file the extension runs
`tamxlc check <file>` in the file's directory (never on keystrokes) and
turns its error into a diagnostic. The seed reports the first error only.

- The compiler path is `tamxl.compilerPath` when set (relative paths and
  `${workspaceFolder}` resolve against the workspace folder); otherwise
  `seed/target/release/tamxlc.exe` (`tamxlc` on Linux and macOS) in the
  workspace folder, then in every folder above the file. Build it with
  `cd seed && cargo build --release`. When none exists, the extension shows
  no diagnostics and writes one quiet hint into the "TamXL" output
  channel.
- The messages `error: <file>:<N>: …` (parser and checker),
  `error: <file>:line <N>: …` (lexer), `error: <file>:<L> (asm proc
  <name>):<N>: …` (assembler, line `N` of the body), `error: <file>:asm proc
  without a closing 'end' line` and `error: cannot read <file>: …` land on
  the file and line they name. An error in a used file appears on that
  file; a file that cannot be read is reported on the `use` line that names
  it. When the message quotes a name (`unknown name 'y'`), the word is
  underlined, otherwise the line.
- A diagnostic stays until the next check of the same file; closing the file
  removes the diagnostics its check produced.

## Settings

| Setting | Default | Meaning |
| --- | --- | --- |
| `tamxl.compilerPath` | `""` | path to `tamxlc`; empty means the lookup above |
| `tamxl.checkOnSave` | `true` | run `tamxlc check` when a file is opened or saved |
| `tamxl.checkRestricted` | `false` | pass `--restricted`, the checks of `run` on TamXOs |

The extension sets `editor.tabSize` 4 and `editor.insertSpaces` for TamXL.

## The theme

"TamXOs Dark" takes the colours of the course videos
(`scripts/course-video/README.md`, "The look") and of the TamXOs desktop:

- code on black `#000000` in `#E0E0E0`; keywords and contexts such as
  `boot` orange `#FF8800`, lifetimes orange in italics; comments `#7F9F7F`;
  numbers `#8FC3FF`; strings `#E6C07B`; types, calls, fields and constants
  in the plain text colour as in the videos; declared names in white;
  pointer operators, intrinsics and asm mnemonics light orange `#FFB366`,
  pointer spaces in the secondary text colour;
- the workbench in the desktop colours: bars `#0F1A2B`, panels `#1B2A41`,
  borders `#4A5F80`, accent `#FF8800`, secondary text `#9AA8BC`, selection
  `#2A3A55`;
- the current line framed in a faint orange, like the step frame in the
  videos.

JSON, Markdown, PowerShell, Rust, TOML and HTML get matching basic colours.
Select it with Ctrl+K Ctrl+T ("Preferences: Color Theme").

## Install

From a release since 1.19.0, with its `tamxl-vscode.vsix`:

```
code --install-extension tamxl-vscode.vsix
```

From the repository, in PowerShell:

```
editors/vscode/install.ps1              # copies the extension, replacing older copies of it
editors/vscode/install.ps1 -Uninstall   # removes it
```

The script copies the extension to
`%USERPROFILE%\.vscode\extensions\tamxos.tamxl-<version>`
(`-ExtensionsDir` chooses another folder, for example the one of VS Code
Insiders). Reload VS Code afterwards ("Developer: Reload Window"). To try a
change without installing, start VS Code with
`code --extensionDevelopmentPath=editors/vscode`.

## Tests

`node --test editors/vscode/test` (Node.js 20 or later; `test/index.js`
makes the directory form work on Node 22 and later) runs the tests without
VS Code and without dependencies: the parser and the index on the kernel and the
course examples, use resolution, completion, hover, definition, signature
help and symbols, the diagnostic parser on real output of `tamxlc check`
for broken copies (skipped when the seed is not built), every regex of the
grammar compiled as JavaScript and checked for constructs that behave
differently in Oniguruma, a small TextMate tokenizer run over every source
of the repository, the theme, the manifest, the snippets, and
`extension.js` activated against a stand-in for the `vscode` module.

## Files

| Path | Content |
| --- | --- |
| `package.json` | manifest: language, grammar, theme, snippets, commands, settings |
| `extension.js` | the VS Code side: providers, the checker, commands |
| `lib/lexer.js`, `lib/parser.js` | tokenizer and declaration parser, close to the seed's lexer |
| `lib/index.js` | the declaration index with use resolution and open documents |
| `lib/features.js` | completion, hover, definition, signature help, symbols |
| `lib/diagnostics.js` | parsing and placing the compiler's messages, the compiler lookup |
| `lib/builtins.js` | built-in types, contexts, spaces and intrinsics with descriptions |
| `syntaxes/`, `themes/`, `snippets/`, `language-configuration.json` | declarative parts |
| `install.ps1` | install and uninstall |
| `test/` | the tests above |
