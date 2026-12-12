// Turns the inputs the tests gave the scanner into CLI jobs for both harnesses: each scan as is,
// each snippet in a project of its own and all of them together. Usage: node jobs.mjs <work>
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';

const BASE = process.argv[2];
const EXT = {
  javascript: 'js',
  python: 'py',
  ruby: 'rb',
  go: 'go',
  php: 'php',
  rust: 'rs',
  java: 'java',
  csharp: 'cs',
  c: 'c',
  cpp: 'cpp',
  kotlin: 'kt',
  swift: 'swift',
  scala: 'scala',
  dart: 'dart',
  powershell: 'ps1',
  elixir: 'ex',
  objc: 'm',
  r: 'r',
  julia: 'jl',
  clojure: 'clj',
  crystal: 'cr',
  nim: 'nim',
  vlang: 'v',
  dlang: 'd',
  perl: 'pl',
};
const records = JSON.parse(readFileSync(join(BASE, 'captured.json'), 'utf8'));
const results = join(BASE, 'results');
rmSync(results, { recursive: true, force: true });
mkdirSync(results, { recursive: true });
rmSync(join(BASE, 'snippets'), { recursive: true, force: true });
const jobs = [];
const argSets = [];
let n = 0;
const push = (root, args) =>
  jobs.push({
    root,
    args,
    out: join(results, `${String(n++).padStart(3, '0')}.json`),
  });

for (const record of records) {
  if (record.kind === 'scan') {
    if (record.root === '/nope') continue;
    const args = record.targets.flatMap((target) => [
      '-d',
      relative(record.root, target) || '.',
    ]);
    if (record.targets.length === 1 && record.targets[0] === record.root)
      args.length = 0;
    if (record.repetitionLimit !== null)
      args.push('-l', String(record.repetitionLimit));
    push(record.root, args);
  } else if (record.kind === 'run') {
    if (!record.args.some((arg) => arg === '-p' || arg === '--pattern'))
      push(record.cwd, record.args);
  } else if (record.kind === 'args') {
    argSets.push(record.args);
  }
}

const snippets = records.filter((record) => record.kind === 'snippet');
const all = join(BASE, 'snippets', 'all');
mkdirSync(all, { recursive: true });
snippets.forEach((record, index) => {
  const dir = join(BASE, 'snippets', String(index).padStart(3, '0'));
  mkdirSync(dir, { recursive: true });
  const name = `snippet.${EXT[record.language]}`;
  writeFileSync(join(dir, name), record.text);
  writeFileSync(
    join(
      all,
      `snippet-${String(index).padStart(3, '0')}.${EXT[record.language]}`
    ),
    record.text
  );
  push(dir, []);
});
push(all, []);
push(all, ['-d', 'snippet-000.js', '-f', 'snippet-030.py']);

writeFileSync(join(BASE, 'fixture-jobs.json'), JSON.stringify(jobs, null, 1));
writeFileSync(join(BASE, 'arg-cases.json'), JSON.stringify(argSets));
console.log(`${jobs.length} jobs, ${argSets.length} arg cases`);
