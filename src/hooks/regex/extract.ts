import type {
  BoundCandidate,
  BoundString,
  CallSite,
  ExtractedPatterns,
  LiteralMark,
  RegexCandidate,
  SourceGates,
  SourceReading,
  SourceToken,
} from '../../types/hooks/regex.js';
import type { LanguageId } from '../../types/scan.js';
import { boundStrings } from './bindings.js';
import { callsOf, methodsOf, patternArgumentStarts } from './calls.js';
import { decodeLiteral, staticLiteralAt } from './lexer.js';
import { readSource, slashAt, slashLiteralEnd } from './source.js';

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

const NEXT_ARGUMENT = /^\s{0,16},/;

/** A literal passed straight into a call that asks for .NET's non-backtracking engine runs in linear time */
const runsWithoutBacktracking = (text: string, after: number): boolean => {
  const rest = restOfCall(text, after);

  return NEXT_ARGUMENT.test(rest) && LINEAR_OPTION.test(rest);
};

const flagsPassed = (rest: string): string =>
  flagsOf(
    [...rest.matchAll(FLAG_CONSTANT)].flatMap((match) => {
      const flag = FLAG_OF_CONSTANT.get(match[1]);

      return flag === undefined ? [] : [flag];
    })
  );

const collectSlashLiterals = (
  { text, tokens, language }: SourceReading,
  out: Map<string, RegexCandidate>
): void => {
  for (const { kind, open, end, flags } of tokens)
    if (kind === 'slash')
      keep(
        out,
        text.slice(open + 1, end),
        flags === '' ? modifiersAfter(text, end + 1, language) : flags
      );
};

/** A bundle on a single line pairs its quotes wrong for good after one literal the scan misreads */
const collectJavaScriptLiterals = (
  { code }: SourceReading,
  out: Map<string, RegexCandidate>
): void => {
  for (let index = 0; index < code.length; index += 1) {
    if (code[index] !== '/') continue;

    const literal = slashAt(code, index, 'javascript');

    if (literal === null) continue;

    keep(out, code.slice(index + 1, literal.end), literal.flags);
    index = literal.end + literal.flags.length;
  }
};

/** PHP writes a pattern as a string that holds its own delimiters */
const collectDelimitedStrings = (
  { text, tokens }: SourceReading,
  out: Map<string, RegexCandidate>
): void => {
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

const collectCallArguments = (
  { code, language }: SourceReading,
  calls: readonly CallSite[],
  out: Map<string, RegexCandidate>
): void => {
  for (const call of calls)
    for (const start of patternArgumentStarts(code, call)) {
      const literal = staticLiteralAt(code, start, language);

      if (literal === null) continue;

      if (runsWithoutBacktracking(code, literal.next)) continue;

      keep(
        out,
        decodeLiteral(code, literal.open, literal.end, language),
        flagsPassed(restOfCall(code, literal.next))
      );
    }
};

const LITERAL_READERS: Partial<
  Record<LanguageId, typeof collectSlashLiterals>
> = { php: collectDelimitedStrings, javascript: collectJavaScriptLiterals };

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
  strings: readonly BoundString[]
): { marked: boolean; candidate: BoundCandidate }[] =>
  strings
    .filter(
      ({ token }) =>
        !token.interpolated && !runsWithoutBacktracking(text, token.end + 1)
    )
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
  const { language } = source;
  const strings = boundStrings(source);
  const quoted = quotedCandidates(source, strings);
  const proven = new Map<string, RegexCandidate>();

  (LITERAL_READERS[language] ?? collectSlashLiterals)(source, proven);
  collectCallArguments(source, callsOf(language), proven);
  collectCallArguments(source, methodsOf(language), proven);

  for (const { marked, candidate } of quoted)
    if (marked) keep(proven, candidate.source, candidate.flags);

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
  };
};

/** Pulls the distinct sources a file holds that read as a regex, compiled or only quoted, gated to its language */
export const extractSources = (
  text: string,
  language: LanguageId,
  gates: SourceGates = REGEX_GATES
): string[] => {
  const { proven, bound } = extractPatterns(readSource(text, language), gates);

  return [...new Set([...proven, ...bound].map(({ source }) => source))];
};
