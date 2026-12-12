// Dumps the TypeScript Unicode data for a list of property expressions, plus the fixed sets and case tables
import { readFileSync } from 'node:fs';
import { argv, stdout } from 'node:process';
import { caseClosure, caseRepresentative, emojiComponents, propertySet, spaceSet, stringPropertySingles, wordSet } from '../../../src/hooks/regex/syntax/unicode.js';

const write = (key: string, value: unknown): void => { stdout.write(`${JSON.stringify([key, value])}\n`); };
const valid = (expression: string): boolean => { try { new RegExp(`\\p{${expression}}`, 'u'); return true; } catch { return false; } };

for (const expression of readFileSync(argv[2], 'utf8').split('\n').filter(Boolean))
  if (valid(expression)) write(`p:${expression}`, propertySet(expression));
write('space', spaceSet());
write('word iu', wordSet(true, true));
write('emoji components', emojiComponents());
for (const name of ['Basic_Emoji', 'RGI_Emoji', 'RGI_Emoji_Flag_Sequence']) write(`singles:${name}`, stringPropertySingles(name));
for (const unicode of [false, true]) {
  const limit = unicode ? 0x110000 : 0x10000;
  write(`closure all ${unicode}`, caseClosure([0, limit], unicode).length);
  const representatives: number[] = [];
  for (let point = 0; point < limit; point += 1) { const representative = caseRepresentative(point, unicode); if (representative !== point) representatives.push(point, representative); }
  write(`representatives ${unicode}`, representatives);
}
