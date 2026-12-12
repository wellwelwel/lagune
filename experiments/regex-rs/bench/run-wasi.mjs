// Runs a WASI build of a Rust harness inside Node.js, on a worker thread as the engine runs every hook
import { readFile } from 'node:fs/promises';
import { WASI } from 'node:wasi';
import { argv } from 'node:process';
import { dirname } from 'node:path';
import { Worker, isMainThread, workerData } from 'node:worker_threads';

if (isMainThread) {
  const worker = new Worker(new URL(import.meta.url), {
    workerData: argv.slice(2),
    resourceLimits: { stackSizeMb: Number(process.env.WASI_STACK_MB ?? 64) },
  });

  worker.on('exit', (code) => (process.exitCode = code));
} else {
  const [wasmPath, ...args] = workerData;
  const directory = dirname(args[0] ?? '.');
  const wasi = new WASI({ version: 'preview1', args: ['harness', ...args], preopens: { [directory]: directory }, returnOnExit: true });
  const module = await WebAssembly.compile(await readFile(wasmPath));
  const instance = await WebAssembly.instantiate(module, wasi.getImportObject());

  process.exit(wasi.start(instance));
}
