// Usage: node --import tsx args.mts <cases.json> <results.json>, cases being argument lists; adds edge cases of its own.
// Runs the real cli.ts parseArgs on each argument list and records its request or its error message.
import { readFileSync, writeFileSync } from 'node:fs';
import { parseArgs } from '../../../../src/hooks/regex/cli.ts';

const units = (text: string): number[] =>
  Array.from({ length: text.length }, (_, index) => text.charCodeAt(index));
const cases: string[][] = JSON.parse(readFileSync(process.argv[2], 'utf8'));
const extra: string[][] = [
  [],
  ['--'],
  ['--', 'x'],
  ['-'],
  [''],
  ['-pa'],
  ['-pa', '-pb'],
  ['-xp', 'a'],
  ['-px'],
  ['--pattern=a'],
  ['--pattern='],
  ['--flags=', '-p', 'a'],
  ['--flags', '-p'],
  ['--=x'],
  ['--=a=b'],
  ['-l', '007'],
  ['-l', '9007199254740991'],
  ['-l', '9007199254740992'],
  ['-l', '0'],
  ['-l', '00000000000000000000001'],
  ['-l', '１'],
  ['-l', '5\n'],
  ['-d', 'a', '-p', 'x'],
  ['--dir=a', '--file=b', '-d', 'c'],
  ['-p', 'a', '--flags', 'i', '--flags', 'm'],
  ['--flags', 'i'],
  ['-ld', 'x'],
  ['-dl'],
  ['-xyz'],
  ['--Pattern', 'a'],
  ['--p', 'a'],
  ['-p', '-'],
  ['-p', '--'],
  ['-😀'],
  ['-é'],
  ['--__proto__'],
  ['--constructor', 'x'],
  ['--toString'],
  ['-p', 'a', 'b'],
  ['-p', 'a', '--', '-d'],
  ['-f', '-'],
  ['-l', '1', '-l', 'x'],
  ['-l', 'x', '-l', '1'],
  ['--limit', '12', '-d', '.'],
  ['-d', '', '-f', ''],
  ['-pp', 'q'],
  ['-dp'],
  ['-p'],
  ['--pattern'],
  ['--limit=', '-d', 'x'],
  ['-x', '-y'],
  ['--a=b', '--c'],
];
const out = [...cases, ...extra].map((args) => {
  try {
    const request = parseArgs(args) as any;
    return {
      args,
      ok: {
        ...request,
        patterns: request.patterns ?? null,
        targets: request.targets ?? null,
        flags: request.flags ?? null,
        repetitionLimit: request.repetitionLimit ?? null,
      },
    };
  } catch (error) {
    return { args, error: units((error as Error).message) };
  }
});
writeFileSync(process.argv[3], JSON.stringify(out, null, 1));
console.log(`${out.length} argument cases`);
