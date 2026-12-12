// Replaces the worker pool with an inline pass that records every reading it is asked to assess.
const REPLACEMENT = `
import { assess } from './regex.js';
export const assessReadings = async (readings, repetitionLimit) => {
  const out = new Map();
  const log = (globalThis.__laguneReadings ??= []);
  for (const [key, { source, flags }] of readings) {
    const assessment = assess(source, { flags, repetitionLimit });
    log.push({ key, source, flags, repetitionLimit, assessment });
    out.set(key, assessment);
  }
  return out;
};
`;

export async function load(url, context, nextLoad) {
  if (url.startsWith('file:') && url.endsWith('/src/hooks/regex/pool.ts'))
    return { format: 'module', source: REPLACEMENT, shortCircuit: true };
  return nextLoad(url, context);
}
