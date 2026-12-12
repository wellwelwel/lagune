import type {
  BoundCandidate,
  BoundString,
  CallMatch,
  CallMatching,
  CallSite,
  ExtractedPatterns,
  LiteralMark,
  LiteralReader,
  MethodCall,
  NamesByEngine,
  RegexCandidate,
  SourceGates,
  SourceMatching,
  SourceReading,
  SourceToken,
} from '../../types/hooks/regex.js';
import type { LanguageId } from '../../types/scan.js';
import { boundStrings, calleeBefore } from './bindings.js';
import { callMatches, callsOf, callsRe2, methodsOf } from './calls.js';
import { decodeLiteral, isIdentifierChar, staticLiteralAt } from './lexer.js';
import { slashAt, slashLiteralEnd } from './source.js';

const METACHARACTERS = /[.*+?^${}()|[\]\\]/;

const REGEX_TOKENS =
  /\\[dwsbDWSB]|\[[^[\]]{1,200}\]|[*+?]|\{\d{1,9}(,\d{0,9})?\}|\|/;

const MIN_LENGTH = 3;

const MARK_REACH = 24;

const ARGUMENTS_REACH = 400;

const OPENERS = new Set(['(', '[', '{']);

const CLOSERS = new Set([')', ']', '}']);

const FLAG_CONSTANT =
  /\b(?:re|Pattern|RegexOption|RegexOptions)\.(I|IGNORECASE|M|MULTILINE|S|DOTALL|CASE_INSENSITIVE|IGNORE_CASE|DOT_MATCHES_ALL|IgnoreCase|Multiline|Singleline)\b/g;

const FLAG_OF_CONSTANT: ReadonlyMap<string, string> = new Map([
  ['I', 'i'],
  ['IGNORECASE', 'i'],
  ['CASE_INSENSITIVE', 'i'],
  ['IGNORE_CASE', 'i'],
  ['IgnoreCase', 'i'],
  ['M', 'm'],
  ['MULTILINE', 'm'],
  ['Multiline', 'm'],
  ['S', 's'],
  ['DOTALL', 's'],
  ['DOT_MATCHES_ALL', 's'],
  ['Singleline', 's'],
]);

const LINEAR_OPTION = /\bRegexOptions\.NonBacktracking\b/;

const LINEAR_CALL = /\bRegexOptions\.NonBacktracking\b|\bRE2::/;

const NEXT_ARGUMENT = /^\s{0,16},/;

const NAME_ARGUMENT = /^\s{0,16}([A-Za-z_]\w{0,63})\s{0,16}(?=[,)])/;

const NAME_REACH = 96;

const INTO_RE2 = /\bRE2\s{0,8}\(\s{0,8}$/;

const RE2_REACH = 24;

const NO_NAMES: ReadonlySet<string> = new Set();

const PCRE_MODIFIERS: ReadonlyMap<string, string> = new Map([
  ['i', 'i'],
  ['m', 'm'],
  ['s', 's'],
]);

/** Ruby's `m` lets a dot match a line break, which JavaScript spells `s` */
const RUBY_MODIFIERS: ReadonlyMap<string, string> = new Map([
  ['i', 'i'],
  ['m', 's'],
]);

const LITERAL_MODIFIERS: Partial<
  Record<LanguageId, ReadonlyMap<string, string>>
> = {
  php: PCRE_MODIFIERS,
  perl: PCRE_MODIFIERS,
  elixir: PCRE_MODIFIERS,
  ruby: RUBY_MODIFIERS,
  crystal: RUBY_MODIFIERS,
};

const MODIFIER_LETTERS = /^[A-Za-z]{1,8}/;

const LITERAL_MARKS: Partial<Record<LanguageId, LiteralMark>> = {
  clojure: { before: /#$/ },
  julia: { before: /(?:^|\W)r$/ },
  nim: { before: /(?:^|\W)rex?$/ },
  elixir: { before: /~[rR]$/ },
  powershell: { before: /-[ic]?(?:not)?(?:match|replace|split)\s{1,8}$/i },
  kotlin: { after: /^\.toRegex\(/ },
  scala: { after: /^\.r\b/ },
};

const looksLikeRegex = (source: string): boolean =>
  source.length >= MIN_LENGTH &&
  METACHARACTERS.test(source) &&
  REGEX_TOKENS.test(source);

const REGEX_GATES: SourceGates = {
  proven: looksLikeRegex,
  quoted: looksLikeRegex,
  dropsLinear: true,
};

export const readingKey = ({ source, flags }: RegexCandidate): string =>
  `${flags}/${source}`;

const keep = (
  out: Map<string, RegexCandidate>,
  source: string,
  flags: string
): void => {
  out.set(readingKey({ source, flags }), { source, flags });
};

const recordMatching = (
  uses: Map<string, SourceMatching>,
  source: string,
  matching: SourceMatching
): void => {
  const previous = uses.get(source);

  uses.set(
    source,
    previous === undefined || previous === matching ? matching : 'partial'
  );
};

const isSettled = (
  entry: [string, SourceMatching]
): entry is [string, CallMatching] => entry[1] !== 'partial';

const flagsOf = (letters: readonly string[]): string =>
  [...new Set(letters)].toSorted().join('');

const modifiersAfter = (
  text: string,
  from: number,
  language: LanguageId
): string => {
  const modifiers = LITERAL_MODIFIERS[language];
  const letters = MODIFIER_LETTERS.exec(text.slice(from))?.[0] ?? '';

  if (modifiers === undefined) return '';

  return flagsOf(
    [...letters].flatMap((letter) => {
      const flag = modifiers.get(letter);

      return flag === undefined ? [] : [flag];
    })
  );
};

/** The rest of a call's arguments after the pattern, up to the parenthesis that closes the call */
const restOfCall = (code: string, from: number): string => {
  const limit = Math.min(code.length, from + ARGUMENTS_REACH);
  let depth = 0;

  for (let index = from; index < limit; index += 1) {
    const char = code[index];

    if (OPENERS.has(char)) depth += 1;
    if (!CLOSERS.has(char)) continue;
    if (depth === 0) return code.slice(from, index);

    depth -= 1;
  }

  return code.slice(from, limit);
};

/** A literal passed straight into a call that asks for .NET's non-backtracking engine runs in linear time */
const runsWithoutBacktracking = (bare: string, after: number): boolean => {
  const rest = restOfCall(bare, after);

  return NEXT_ARGUMENT.test(rest) && LINEAR_OPTION.test(rest);
};

const runsLinear = (bare: string, match: CallMatch, after: number): boolean =>
  callsRe2(bare, match) || runsWithoutBacktracking(bare, after);

const isCalleeOf = (callee: string, { name }: CallSite): boolean =>
  callee.endsWith(name) &&
  (name.startsWith('.') ||
    !isIdentifierChar(callee[callee.length - name.length - 1] ?? ''));

const opensRegexCall = (
  rest: string,
  paren: number,
  calls: readonly CallSite[]
): boolean => {
  const callee = calleeBefore(rest, paren);

  return callee !== '' && calls.some((call) => isCalleeOf(callee, call));
};

/** A call's arguments without what a nested regex call takes, since the flags given there are that call's own */
const ownArguments = (rest: string, calls: readonly CallSite[]): string => {
  const kept: string[] = [];
  let nested = 0;

  for (let index = 0; index < rest.length; index += 1) {
    const char = rest[index];

    if (nested > 0) {
      if (OPENERS.has(char)) nested += 1;
      if (CLOSERS.has(char)) nested -= 1;
      continue;
    }

    if (char === '(' && opensRegexCall(rest, index, calls)) {
      nested = 1;
      continue;
    }

    kept.push(char);
  }

  return kept.join('');
};

const flagsPassed = (rest: string): string =>
  flagsOf(
    [...rest.matchAll(FLAG_CONSTANT)].flatMap((match) => {
      const flag = FLAG_OF_CONSTANT.get(match[1]);

      return flag === undefined ? [] : [flag];
    })
  );

const collectSlashLiterals: LiteralReader = (
  { text, tokens, language },
  out
) => {
  for (const { kind, open, end, flags } of tokens)
    if (kind === 'slash')
      keep(
        out,
        text.slice(open + 1, end),
        flags === '' ? modifiersAfter(text, end + 1, language) : flags
      );
};

const passedToRe2 = (code: string, open: number): boolean =>
  INTO_RE2.test(code.slice(Math.max(0, open - RE2_REACH), open));

/** A bundle on a single line pairs its quotes wrong for good after one literal the scan misreads */
const collectJavaScriptLiterals: LiteralReader = (
  { code },
  out,
  dropsLinear
) => {
  for (let index = 0; index < code.length; index += 1) {
    if (code[index] !== '/') continue;

    const literal = slashAt(code, index, 'javascript');

    if (literal === null) continue;

    if (!dropsLinear || !passedToRe2(code, index))
      keep(out, code.slice(index + 1, literal.end), literal.flags);

    index = literal.end + literal.flags.length;
  }
};

/** PHP writes a pattern as a string that holds its own delimiters */
const collectDelimitedStrings: LiteralReader = ({ text, tokens }, out) => {
  for (const { kind, open, end } of tokens) {
    if (kind !== 'string') continue;

    for (let index = open + 1; index < end; index += 1) {
      if (text[index] !== '/') continue;

      const close = slashLiteralEnd(text, index);

      if (close === -1 || close >= end) break;

      keep(
        out,
        text.slice(index + 1, close),
        modifiersAfter(text.slice(0, end), close + 1, 'php')
      );
      index = close;
    }
  }
};

/** Keeps each literal a regex call compiles with how the call matches it, and records every literal it reads so the quoted strings never read it twice */
const collectCallArguments = (
  { code, bare, language }: SourceReading,
  calls: readonly MethodCall[],
  out: Map<string, RegexCandidate>,
  uses: Map<string, SourceMatching>,
  read: Set<number>,
  dropsLinear: boolean
): void => {
  for (const call of calls)
    for (const match of callMatches(code, call)) {
      const literal = staticLiteralAt(code, match.argument, language);

      if (literal === null) continue;

      read.add(literal.open);

      if (dropsLinear && runsLinear(bare, match, literal.next)) continue;

      const source = decodeLiteral(code, literal.open, literal.end, language);

      keep(
        out,
        source,
        flagsPassed(ownArguments(restOfCall(bare, literal.next), calls))
      );
      recordMatching(uses, source, call.matching ?? 'partial');
    }
};

/** The names each regex call compiles, by whether the call runs them on a linear-time engine */
const namesByEngine = (
  { bare }: SourceReading,
  calls: readonly CallSite[]
): NamesByEngine => {
  const linear = new Set<string>();
  const backtracking = new Set<string>();

  for (const call of calls)
    for (const match of callMatches(bare, call)) {
      const named = NAME_ARGUMENT.exec(
        bare.slice(match.argument, match.argument + NAME_REACH)
      );

      if (named === null) continue;

      const names = runsLinear(bare, match, match.argument + named[0].length)
        ? linear
        : backtracking;

      names.add(named[1]);
    }

  return { linear, backtracking };
};

const linearOnlyNames = (
  source: SourceReading,
  calls: readonly CallSite[]
): ReadonlySet<string> => {
  const { linear, backtracking } = namesByEngine(source, calls);

  return new Set([...linear].filter((name) => !backtracking.has(name)));
};

const LITERAL_READERS: Partial<Record<LanguageId, LiteralReader>> = {
  php: collectDelimitedStrings,
  javascript: collectJavaScriptLiterals,
};

const isMarkedLiteral = (
  text: string,
  { open, end }: SourceToken,
  language: LanguageId
): boolean => {
  const mark = LITERAL_MARKS[language];

  if (mark === undefined) return false;

  return (
    mark.before?.test(text.slice(Math.max(0, open - MARK_REACH), open)) ===
      true ||
    mark.after?.test(text.slice(end + 1, end + 1 + MARK_REACH)) === true
  );
};

const quotedCandidates = (
  { text, language }: SourceReading,
  strings: readonly BoundString[],
  skipped: (bound: BoundString) => boolean
): { marked: boolean; candidate: BoundCandidate }[] =>
  strings
    .filter((bound) => !bound.token.interpolated && !skipped(bound))
    .map(({ token, names, label, callee }) => ({
      marked: isMarkedLiteral(text, token, language),
      candidate: {
        source: decodeLiteral(text, token.open, token.end, language),
        flags: '',
        names,
        label,
        callee,
      },
    }));

/** Pulls the regexes a file holds, as the program holds them: the ones its code proves it compiles, and the quoted strings that only look like one, each with the names its code binds it to */
export const extractPatterns = (
  source: SourceReading,
  gates: SourceGates = REGEX_GATES
): ExtractedPatterns => {
  const { language, bare } = source;
  const { dropsLinear } = gates;
  const calls = [...callsOf(language), ...methodsOf(language)];
  const strings = boundStrings(source);
  const proven = new Map<string, RegexCandidate>();
  const uses = new Map<string, SourceMatching>();
  const read = new Set<number>();

  (LITERAL_READERS[language] ?? collectSlashLiterals)(
    source,
    proven,
    dropsLinear
  );

  for (const literal of proven.values())
    recordMatching(uses, literal.source, 'partial');

  collectCallArguments(source, calls, proven, uses, read, dropsLinear);

  const linearOnly =
    dropsLinear && LINEAR_CALL.test(bare)
      ? linearOnlyNames(source, calls)
      : NO_NAMES;
  const quoted = quotedCandidates(
    source,
    strings,
    ({ token, names }) =>
      read.has(token.open) ||
      (dropsLinear &&
        (runsWithoutBacktracking(bare, token.end + 1) ||
          names.some((name) => linearOnly.has(name))))
  );

  for (const { marked, candidate } of quoted) {
    if (!marked) continue;

    keep(proven, candidate.source, candidate.flags);
    recordMatching(uses, candidate.source, 'partial');
  }

  return {
    proven: [...proven.values()].filter(({ source }) => gates.proven(source)),
    bound: quoted
      .filter(
        ({ marked, candidate }) => !marked && gates.quoted(candidate.source)
      )
      .map(({ candidate }) => candidate),
    names: [
      ...[...new Set(strings.map(({ names }) => names))].flat(),
      ...strings.map(({ label }) => label),
    ],
    matching: new Map([...uses].filter(isSettled)),
  };
};
