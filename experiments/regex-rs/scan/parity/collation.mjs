// Random string pairs and the sign of Node's localeCompare for each, as UTF-16 units.
// Usage: node collation.mjs <out.json>
import { writeFileSync } from 'node:fs';

const alphabet = [
  ...' !"#$%&\'()*+,-./0123456789:;<=>?@ABCXYZabcxyz[\\]^_`{|}~'.split(''),
  '\u0000',
  '\u0001',
  '\t',
  '\n',
  '\u007f',
  ' ',
  '­',
  'é',
  'É',
  'é',
  'ä',
  'Ä',
  'ß',
  'ø',
  'Ø',
  'æ',
  'ı',
  'İ',
  'ſ',
  'K',
  'ﬁ',
  'α',
  'Ω',
  'ж',
  'Ж',
  '中',
  '日',
  '한',
  'ع',
  'ש',
  '१',
  '١',
  '０',
  '９',
  '²',
  '½',
  '😀',
  '👍',
  '‍',
  '​',
  '﻿',
  ' ',
  '\ud800',
  '\udc00',
  '￿',
  '𝔄',
  '₀',
  'Ⅳ',
  'ｱ',
  'ア',
  'あ',
  'ǅ',
  'ǆ',
  'Ǆ',
];
let seed = 7;
const random = (n) => {
  seed = (seed * 1103515245 + 12345) % 2147483648;
  return seed % n;
};
const word = () =>
  Array.from(
    { length: 1 + random(6) },
    () => alphabet[random(alphabet.length)]
  ).join('');
const units = (text) =>
  Array.from({ length: text.length }, (_, i) => text.charCodeAt(i));
const cases = [];
for (let i = 0; i < 60000; i++) {
  const prefix = random(2) === 0 ? word() : '';
  const a = prefix + word();
  const b =
    random(3) === 0
      ? a.slice(0, random(a.length + 1)) + word()
      : prefix + word();
  cases.push([units(a), units(b), Math.sign(a.localeCompare(b))]);
}
writeFileSync(process.argv[2], JSON.stringify(cases));
console.log(
  cases.length,
  'pairs,',
  cases.filter((c) => c[2] === 0).length,
  'equal'
);
