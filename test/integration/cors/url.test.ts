import { describe, it, strict } from 'poku';
import { originPatternFlaws } from '../../../src/hooks/cors/url.js';

const GREEDY = 'greedy wildcard before the host';
const OPEN = 'host open at the end';
const DOT = 'unescaped dot in the host';

describe('originPatternFlaws names each way an attacker host slips past', () => {
  const bypassable: Array<[string, string[]]> = [
    ['^https?://.+\\.trusted\\.com', [GREEDY, OPEN]],
    ['https://.*\\.example\\.com$', [GREEDY]],
    ['^http://.+\\.internal\\.corp/', [GREEDY]],
    ['^https://.{1,}\\.trusted\\.com$', [GREEDY]],
    ['^https://.{0,}\\.trusted\\.com$', [GREEDY]],
    ['^https:\\/\\/app\\.example\\.com', [OPEN]],
    ['^https://(app|www)\\.example\\.com', [OPEN]],
    ['^(https://app\\.example\\.com|https://www\\.example\\.com)', [OPEN]],
    ['^https://app\\.example\\.com$|^https://www\\.example\\.com', [OPEN]],
    ['^https://app\\.example\\.com(:\\d+)?', [OPEN]],
    ['^https?://localhost', [OPEN]],
    ['^https://app\\.example\\.com(?:[/?#]|$)?', [OPEN]],
    ['^https:\\/\\/app.example.com$', [DOT]],
    ['^https://(app.|www.)?example\\.com$', [DOT]],
    ['^https://(app|www).example\\.com$', [DOT]],
    ['^https://[a-z0-9-]+.example\\.com$', [DOT]],
    ['^https://\\w+.example\\.com$', [DOT]],
    ['https://app.example.com', [OPEN, DOT]],
  ];

  for (const [source, flaws] of bypassable)
    it(`flags ${JSON.stringify(source)}`, () => {
      strict.deepStrictEqual(originPatternFlaws(source), flaws);
    });
});

describe('originPatternFlaws leaves sound patterns alone', () => {
  const sound = [
    '^https://app\\.example\\.com$',
    '^https://app\\.example\\.com\\z',
    '^https://(app|www)\\.example\\.com$',
    '^(https://app\\.example\\.com|https://www\\.example\\.com)$',
    '^https://([a-z0-9-]+\\.)?example\\.com(:\\d+)?$',
    '^http://localhost:\\d+',
    '^http://registry\\.npmjs\\.org(?::\\d{1,5})?(?:[/?#]|$)',
    '^https://app\\.example\\.com(?=/)',
    'https://(?=[^"]{0,500}\\.git)[^"]{0,500}',
    'https://example\\.com/.*',
    '^https?://[^/]+',
    'https?://(www\\.)?[-a-zA-Z0-9@:%._\\+~#=]{1,256}\\.[a-zA-Z0-9()]{1,6}\\b([-a-zA-Z0-9()@:%_\\+.~#?&//=]*)',
    '^(https?|ftp)://[^\\s/$.?#].[^\\s]*$',
    '(a+)+$',
    '^[a-z0-9_]{3,20}$',
  ];

  for (const source of sound)
    it(`passes ${JSON.stringify(source)}`, () => {
      strict.deepStrictEqual(originPatternFlaws(source), []);
    });
});

describe('originPatternFlaws leaves the host end to a call that matches the whole value', () => {
  const wholeValue: Array<[string, string[]]> = [
    ['https://app\\.example\\.com', []],
    ['https://app.example.com', [DOT]],
    ['https://.*\\.example\\.com', [GREEDY]],
  ];

  for (const [source, flaws] of wholeValue)
    it(`reads ${JSON.stringify(source)} matched whole`, () => {
      strict.deepStrictEqual(originPatternFlaws(source, true), flaws);
    });
});
