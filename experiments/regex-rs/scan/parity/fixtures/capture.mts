// Stands in for the regex hook modules the tests import, recording each scan, snippet, and argument list they pass.
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';

const records: unknown[] = [];
let current = '';
export const setFile = (name: string): void => {
  current = name;
};

process.on('beforeExit', () => {
  writeFileSync(
    join(process.env.PARITY_WORK ?? '.', 'captured.json'),
    JSON.stringify(records, null, 1)
  );
});

const NOTHING = {
  unsafe: [],
  undetermined: [],
  unconfirmed: [],
  dynamic: [],
  staticWrap: [],
  skipped: { git: 0, configs: 0 },
};

export const scan = async (
  root: string,
  targets: string[],
  repetitionLimit?: number
) => {
  records.push({
    kind: 'scan',
    from: current,
    root,
    targets,
    repetitionLimit: repetitionLimit ?? null,
  });
  return NOTHING;
};
export const readSource = (text: string, language: string) => {
  records.push({ kind: 'snippet', from: current, text, language });
  return { language, text, code: text, bare: text, tokens: [] };
};
export const extractPatterns = () => ({
  proven: [],
  bound: [],
  names: [],
  matching: new Map(),
});
export const regexUsage = () => ({
  dynamic: false,
  staticWrap: false,
  receivers: [],
  reaching: [],
});
export const parseArgs = (args: string[]) => {
  records.push({ kind: 'args', from: current, args });
  return {};
};
export const run = async (args: string[]) => {
  records.push({ kind: 'run', from: current, cwd: cwd(), args });
  return { output: '', hasFinding: false };
};
