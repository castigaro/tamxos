// Runs a TamXL program as WebAssembly like tamxlc run: builds the .tmxl roots with tamxlc build --target wasm32 --unrestricted (or restricted with --restricted) from the repository root, answers every service with 0, calls kmain(0) and prints result: N.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');

const FAULT_INDEX = 1n;
const FAULT_BOUNDS = 2n;
const FAULT_STACK = 3n;
const FAULT_ROUNDING = 4n;

/** The text of a fault as tamxlc run and TamXOs print it. */
export function faultText(memory, kind, at) {
  const view = new DataView(memory.buffer);
  const word = (a) => view.getBigUint64(Number(a), true);
  if (kind === FAULT_INDEX) {
    const file = word(at);
    const len = Number(word(file));
    const name = Buffer.from(memory.buffer, Number(file) + 8, Math.min(len, 256)).toString('utf8');
    return `fault: index ${BigInt.asIntN(64, word(at + 24n))} out of range ${word(at + 16n)} at ${name}:${word(at + 8n)}`;
  }
  if (kind === FAULT_BOUNDS) return `fault: bounds at 0x${at.toString(16)}`;
  if (kind === FAULT_STACK) return `fault: stack overflow at 0x${at.toString(16)}`;
  if (kind === FAULT_ROUNDING) return `fault: rounding mode ${at} is not available on wasm32`;
  return `fault: kind ${kind} at 0x${at.toString(16)}`;
}

/** Instantiates a module with every service answering 0 and runs kmain(0); the result as an unsigned 64-bit BigInt, or a thrown Error with the fault's text. */
export async function runModule(bytes, { print = false } = {}) {
  let memory = null;
  const imports = {
    tamx: {
      call: () => 0n,
      write: (p, n) => {
        if (print) process.stderr.write(Buffer.from(memory.buffer, Number(p), Number(n)));
      },
      fault: (kind, at) => {
        throw new Error(faultText(memory, kind, at));
      },
    },
  };
  const { instance } = await WebAssembly.instantiate(bytes, imports);
  memory = instance.exports.memory;
  return BigInt.asUintN(64, instance.exports.kmain(0n));
}

/** Builds the roots into a module with the repository's tamxlc; the bytes, or a thrown Error with the compiler's message. */
export function buildModule(files, { tamxlc, restricted = false, stack = 8192 } = {}) {
  const exe = tamxlc ?? process.env.TAMXLC ?? path.join(REPO, 'seed', 'target', 'release', process.platform === 'win32' ? 'tamxlc.exe' : 'tamxlc');
  if (!existsSync(exe)) throw new Error(`no tamxlc at ${exe}; build it with cargo build --release in seed/`);
  const dir = mkdtempSync(path.join(tmpdir(), 'tamx-wasm-'));
  try {
    const out = path.join(dir, 'program.wasm');
    const args = ['build', '--target', 'wasm32', ...files.map((f) => path.resolve(f)), '-o', out, '--stack', String(stack)];
    if (!restricted) args.push('--unrestricted');
    const r = spawnSync(exe, args, { cwd: REPO, encoding: 'utf8' });
    if (r.status !== 0) throw new Error((r.stderr || r.stdout || `tamxlc ended with ${r.status}`).trim().replace(/^error: /, ''));
    return readFileSync(out);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

function usage() {
  process.stderr.write('usage: node scripts/wasm/run.mjs [--restricted] [--stack <KiB>] [--print] [--tamxlc <path>] <file.tmxl>... | <file.wasm>\n');
  process.exit(2);
}

async function main() {
  const files = [];
  const opts = {};
  let print = false;
  const argv = process.argv.slice(2);
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--restricted') opts.restricted = true;
    else if (a === '--print') print = true;
    else if (a === '--stack') opts.stack = Number(argv[++i]);
    else if (a === '--tamxlc') opts.tamxlc = argv[++i];
    else if (a.startsWith('--')) usage();
    else files.push(a);
  }
  if (files.length === 0) usage();
  let bytes;
  try {
    bytes = files.length === 1 && files[0].endsWith('.wasm') ? readFileSync(files[0]) : buildModule(files, opts);
  } catch (e) {
    process.stderr.write(`error: ${e.message}\n`);
    process.exit(1);
  }
  // The program runs in a worker whose stack is large enough for the recursion that tamxlc run's 8 MiB allow.
  const worker = new Worker(fileURLToPath(import.meta.url), { workerData: { bytes, print }, resourceLimits: { stackSizeMb: 256 } });
  worker.on('message', (m) => {
    if (m.error) {
      process.stderr.write(`error: ${m.error}\n`);
      process.exitCode = 1;
      return;
    }
    const result = BigInt(m.result);
    process.stdout.write(`result: ${result}\n`);
    process.exitCode = Number(result < 100n ? result : 100n);
  });
  worker.on('error', (e) => {
    process.stderr.write(`error: ${e.message}\n`);
    process.exitCode = 1;
  });
}

if (isMainThread) {
  if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
} else {
  try {
    const result = await runModule(workerData.bytes, { print: workerData.print });
    parentPort.postMessage({ result: result.toString() });
  } catch (e) {
    const msg = e instanceof WebAssembly.RuntimeError ? `fault: ${e.message}` : e.message;
    parentPort.postMessage({ error: msg });
  }
}
