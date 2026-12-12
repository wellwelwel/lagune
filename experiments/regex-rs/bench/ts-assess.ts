// Runs the TypeScript assess over a JSON lines corpus of [source, flags, repetitionLimit], printing one JSON result per line
import { readFileSync } from 'node:fs';
import { argv, stdout } from 'node:process';
import { assess } from '../../../src/hooks/regex/regex.js';

const lines = readFileSync(argv[2], 'utf8').split('\n').filter((line) => line !== '');

for (const [index, line] of lines.entries()) {
  const [source, flags, repetitionLimit] = JSON.parse(line) as [string, string | null, number | null];
  const started = process.hrtime.bigint();
  const result = assess(source, { flags: flags ?? undefined, repetitionLimit: repetitionLimit ?? undefined });
  const elapsed = Number(process.hrtime.bigint() - started) / 1e6;

  stdout.write(`${JSON.stringify({ index, ...result, ms: elapsed })}\n`);
}
