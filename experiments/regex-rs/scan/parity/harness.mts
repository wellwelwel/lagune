// Runs the real TypeScript regex hook CLI (resolveTargets, scan, format) for each job, with the
// worker pool replaced by an inline pass that records every reading assessed (see hooks.mjs).
// Usage: node --import tsx --import ./register.mjs harness.mts <jobs.json>
// A job is { root, args, out }; out receives the output, the error, and the readings as UTF-16 units.
import { readFileSync, writeFileSync } from 'node:fs';
import { chdir, cwd } from 'node:process';
import { run } from '../../../../src/hooks/regex/cli.ts';

type Job = { root: string; args: string[]; out: string };
type Recorded = {
  source: string;
  flags: string;
  repetitionLimit: number | undefined;
  assessment: { verdict: string; reason?: string; scope?: string | null };
};

const holder = globalThis as { __laguneReadings?: Recorded[] };

const units = (text: string): number[] =>
  Array.from({ length: text.length }, (_, index) => text.charCodeAt(index));

const jobs: Job[] = JSON.parse(readFileSync(process.argv[2], 'utf8'));
const home = cwd();

for (const job of jobs) {
  holder.__laguneReadings = [];
  let output: string | null = null;
  let hasFinding: boolean | null = null;
  let error: string | null = null;
  const started = performance.now();

  try {
    chdir(job.root);
    const result = await run(job.args);

    output = result.output;
    hasFinding = result.hasFinding;
  } catch (thrown) {
    error = thrown instanceof Error ? thrown.message : String(thrown);
  } finally {
    chdir(home);
  }

  const readings = holder.__laguneReadings.map((entry) => ({
    source: units(entry.source),
    flags: entry.flags,
    limit: entry.repetitionLimit ?? null,
    verdict: entry.assessment.verdict,
    reason: entry.assessment.reason ?? null,
    scope: entry.assessment.scope ?? null,
  }));
  const ms = performance.now() - started;

  writeFileSync(
    job.out,
    JSON.stringify({
      output: output === null ? null : units(output),
      hasFinding,
      error: error === null ? null : units(error),
      readings,
      ms,
    })
  );

  if (output !== null)
    writeFileSync(job.out.replace(/\.json$/, '.txt'), output);

  console.error(
    `${job.root} ${job.args.join(' ')}: ${error ?? 'ok'} (${readings.length} readings, ${Math.round(ms)} ms)`
  );
}
