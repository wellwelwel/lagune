import type {
  HostReading,
  OriginFlaw,
  OriginReading,
} from '../../types/hooks/cors.js';

const SCHEME = /[a-z][a-z0-9?()|*+.-]{0,20}:\\?\/\\?\//i;

const SKELETON_SCHEME = /[a-z][a-z0-9?()|*+.-]{0,20}:\/\//gi;

const GREEDY_BEFORE_HOST =
  /[a-z][a-z0-9?()|*+.-]{0,20}:\\?\/\\?\/[^/\n]{0,200}(?:\.\+|\.\*|\.\{\d{0,4},\})[^/\n]{0,200}\\\./i;

const ORIGIN_START =
  /^(?:\\A|\(\?[a-z]{1,6}\)|\(\?:|[\^(#/~!@%{]){0,8}[a-z][a-z0-9?()|*+.-]{0,20}:\\?\/\\?\//i;

const BLANK = /\s/;

/** Spring's port list for an allowed-origin glob, as in `https://*.example.com:[8080,8081]`, whose dots match only a dot */
const PORT_LIST = /:\[(?:\*|\d+(?:,\d+)*)\]$/;

const REGEX_EVIDENCE = /^\^|\$$|\\.|[()[\]|]|\.[*+?]/;

const ESCAPE = /\\(.)/g;

const CHARACTER_CLASS = /\[[^[\]]*\]/g;

const AUTHORITY_END_CLASS = /^\[[/?#:]+\]$/;

const QUANTIFIER_BRACES = /\{\d*(?:,\d*)?\}/g;

const OPTIONAL_BRACES = /^\{0*(?:,\d*)?\}$/;

const LOOKAROUND = /\(\?<?[=!][^()]*\)/g;

const LOOKAHEAD = '(?=';

const GROUP_PREFIX = /^\?(?::|P?<[^>]*>)/;

const ESCAPE_SKELETON: ReadonlyMap<string, string> = new Map([
  ['/', '/'],
  ['z', '$'],
  ['Z', '$'],
]);

const NESTING: ReadonlyMap<string, number> = new Map([
  ['(', 1],
  [')', -1],
]);

const HOST_END = new Set(['/', ':', '$']);

const OPTIONAL = new Set(['?', '*']);

const LABEL = /[a-z0-9]{2,}/i;

const LABEL_DOT = /[a-z0-9]\.(?![*+?])|[)_+*?]\.(?=[a-z0-9])/i;

const OPTIONAL_GROUP = /\([^()]*\)[?*]/g;

/** An origin is the whole `scheme://host[:port]`. A pattern that lets text follow its host, or lets a dot stand for any character, admits a host an attacker can register */
const FLAWS: readonly OriginFlaw[] = [
  {
    reason: 'greedy wildcard before the host',
    isIn: ({ source }) => GREEDY_BEFORE_HOST.test(source),
  },
  {
    reason: 'host open at the end',
    isIn: ({ hosts, wholeValue }) =>
      !wholeValue &&
      hosts.some(
        ({ host, bounded }) =>
          !bounded && LABEL.test(host.replace(OPTIONAL_GROUP, ''))
      ),
  },
  {
    reason: 'unescaped dot in the host',
    isIn: ({ hosts }) => hosts.some(({ host }) => LABEL_DOT.test(host)),
  },
];

const classSkeleton = (characterClass: string): string =>
  AUTHORITY_END_CLASS.test(characterClass) ? '/' : '_';

const bracesSkeleton = (braces: string): string =>
  OPTIONAL_BRACES.test(braces) ? '*' : '+';

const lookaroundSkeleton = (lookaround: string): string =>
  lookaround.startsWith(LOOKAHEAD) &&
  lookaround
    .slice(LOOKAHEAD.length, -1)
    .split('|')
    .every((branch) => HOST_END.has(branch[0]))
    ? '/'
    : '';

const skeletonOf = (source: string): string =>
  source
    .replace(
      ESCAPE,
      (_escape, char: string) => ESCAPE_SKELETON.get(char) ?? '_'
    )
    .replace(CHARACTER_CLASS, classSkeleton)
    .replace(QUANTIFIER_BRACES, bracesSkeleton)
    .replace(LOOKAROUND, lookaroundSkeleton);

const topLevelAlternatives = (skeleton: string): string[] => {
  const alternatives: string[] = [];
  let depth = 0;
  let start = 0;

  for (let index = 0; index < skeleton.length; index += 1) {
    const char = skeleton[index];

    if (char === '|' && depth === 0) {
      alternatives.push(skeleton.slice(start, index));
      start = index + 1;
      continue;
    }

    depth += NESTING.get(char) ?? 0;
  }

  alternatives.push(skeleton.slice(start));

  return alternatives;
};

const groupEnd = (alternative: string, open: number): number => {
  let depth = 0;

  for (let index = open; index < alternative.length; index += 1) {
    depth += NESTING.get(alternative[index]) ?? 0;

    if (depth === 0) return index;
  }

  return alternative.length;
};

const groupEndsHost = (
  alternative: string,
  open: number,
  close: number
): boolean =>
  !OPTIONAL.has(alternative[close + 1]) &&
  topLevelAlternatives(
    alternative.slice(open + 1, close).replace(GROUP_PREFIX, '')
  ).every((branch) => HOST_END.has(branch[0]));

const hostAfter = (alternative: string, from: number): HostReading => {
  for (let index = from; index < alternative.length; index += 1) {
    const char = alternative[index];

    if (HOST_END.has(char))
      return { host: alternative.slice(from, index), bounded: true };
    if (char === '|')
      return { host: alternative.slice(from, index), bounded: false };
    if (char !== '(') continue;

    const close = groupEnd(alternative, index);

    if (groupEndsHost(alternative, index, close))
      return { host: alternative.slice(from, index), bounded: true };

    index = close;
  }

  return { host: alternative.slice(from), bounded: false };
};

const hostsOf = (source: string): HostReading[] =>
  topLevelAlternatives(skeletonOf(source)).flatMap((alternative) => {
    const anchored = alternative.endsWith('$');

    return [...alternative.matchAll(SKELETON_SCHEME)].map((scheme) => {
      const reading = hostAfter(alternative, scheme.index + scheme[0].length);

      return anchored ? { host: reading.host, bounded: true } : reading;
    });
  });

export const hasScheme = (source: string): boolean => SCHEME.test(source);

export const readsAsOriginPattern = (source: string): boolean =>
  ORIGIN_START.test(source) &&
  !BLANK.test(source) &&
  !PORT_LIST.test(source) &&
  REGEX_EVIDENCE.test(source);

/** Each flaw is a review lead: whether the pattern gates a trust decision is undecidable from the text */
export const originPatternFlaws = (
  source: string,
  wholeValue = false
): string[] => {
  const reading: OriginReading = {
    source,
    hosts: hostsOf(source),
    wholeValue,
  };

  return FLAWS.filter(({ isIn }) => isIn(reading)).map(({ reason }) => reason);
};
