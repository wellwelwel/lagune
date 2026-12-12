import type {
  CallMatch,
  CallOpener,
  CallSite,
  MethodCall,
  RegexCall,
} from '../../types/hooks/regex.js';
import type { LanguageId } from '../../types/scan.js';
import { deepFreeze } from '../../core/collections.js';
import {
  CLOSER_OF,
  CLOSERS,
  isIdentifierChar,
  QUOTES,
  readLiteral,
  skipSpace,
} from './lexer.js';

const REGEX_CALLS: readonly RegexCall[] = deepFreeze([
  {
    name: 'new RegExp',
    argumentIndex: 0,
    hasLiteralForm: true,
    languages: ['javascript'],
  },
  {
    name: 'RegExp',
    argumentIndex: 0,
    hasLiteralForm: true,
    languages: ['javascript'],
  },
  {
    name: 'RegExp',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['dart'],
  },
  {
    name: 're.compile',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['python'],
  },
  {
    name: 're.match',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['python'],
  },
  {
    name: 're.search',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['python'],
  },
  {
    name: 're.sub',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['python'],
    matching: 'none',
  },
  {
    name: 're.findall',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['python'],
  },
  {
    name: 're.fullmatch',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['python'],
    matching: 'whole',
  },
  {
    name: 're.split',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['python'],
    matching: 'none',
  },
  {
    name: 're.finditer',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['python'],
  },
  {
    name: 're.subn',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['python'],
    matching: 'none',
  },
  {
    name: 're_path',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['python'],
  },
  {
    name: 'regex.compile',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['python'],
  },
  {
    name: 'Pattern.compile',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['java', 'kotlin', 'scala'],
  },
  {
    name: 'Pattern.matches',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['java', 'kotlin', 'scala'],
    matching: 'whole',
  },
  {
    name: 'new Regex',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['csharp', 'scala'],
  },
  {
    name: 'Regex.Match',
    argumentIndex: 1,
    hasLiteralForm: false,
    languages: ['csharp'],
  },
  {
    name: 'Regex.Matches',
    argumentIndex: 1,
    hasLiteralForm: false,
    languages: ['csharp'],
  },
  {
    name: 'Regex.IsMatch',
    argumentIndex: 1,
    hasLiteralForm: false,
    languages: ['csharp'],
  },
  {
    name: 'Regex.Replace',
    argumentIndex: 1,
    hasLiteralForm: false,
    languages: ['csharp'],
  },
  {
    name: 'Regex.Split',
    argumentIndex: 1,
    hasLiteralForm: false,
    languages: ['csharp'],
  },
  {
    name: 'Regex',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['csharp', 'kotlin', 'julia'],
  },
  {
    name: 'regexp.Compile',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['go'],
  },
  {
    name: 'regexp.MustCompile',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['go'],
  },
  {
    name: 'regexp.MatchString',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['go'],
  },
  {
    name: 'regexp.Match',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['go'],
  },
  {
    name: 'regexp.CompilePOSIX',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['go'],
  },
  {
    name: 'regexp.MustCompilePOSIX',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['go'],
  },
  {
    name: 'Regexp.new',
    argumentIndex: 0,
    hasLiteralForm: true,
    languages: ['ruby'],
  },
  {
    name: 'Regexp.compile',
    argumentIndex: 0,
    hasLiteralForm: true,
    languages: ['ruby'],
  },
  {
    name: 'preg_match_all',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['php'],
  },
  {
    name: 'preg_match',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['php'],
  },
  {
    name: 'preg_replace',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['php'],
    matching: 'none',
  },
  {
    name: 'preg_split',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['php'],
    matching: 'none',
  },
  {
    name: 'preg_replace_callback',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['php'],
    matching: 'none',
  },
  {
    name: 'preg_grep',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['php'],
  },
  {
    name: 'Regex::new',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['rust'],
  },
  {
    name: 'RegexBuilder::new',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['rust'],
  },
  {
    name: 'std::regex',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['cpp'],
    opener: 'declarator',
  },
  {
    name: 'NSRegularExpression',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['swift', 'objc'],
  },
  {
    name: 'regularExpressionWithPattern',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['swift', 'objc'],
    opener: 'colon',
  },
  {
    name: '[regex]::Match',
    argumentIndex: 1,
    hasLiteralForm: false,
    languages: ['powershell'],
  },
  {
    name: '[regex]::Matches',
    argumentIndex: 1,
    hasLiteralForm: false,
    languages: ['powershell'],
  },
  {
    name: '[regex]::IsMatch',
    argumentIndex: 1,
    hasLiteralForm: false,
    languages: ['powershell'],
  },
  {
    name: '[regex]::Replace',
    argumentIndex: 1,
    hasLiteralForm: false,
    languages: ['powershell'],
  },
  {
    name: 'Regex.compile',
    argumentIndex: 0,
    hasLiteralForm: true,
    languages: ['elixir'],
  },
  {
    name: 'Regex.compile!',
    argumentIndex: 0,
    hasLiteralForm: true,
    languages: ['elixir'],
  },
  { name: 'grepl', argumentIndex: 0, hasLiteralForm: false, languages: ['r'] },
  { name: 'grep', argumentIndex: 0, hasLiteralForm: false, languages: ['r'] },
  { name: 'gsub', argumentIndex: 0, hasLiteralForm: false, languages: ['r'] },
  { name: 'sub', argumentIndex: 0, hasLiteralForm: false, languages: ['r'] },
  {
    name: 'gregexpr',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['r'],
  },
  {
    name: 'regexpr',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['r'],
  },
  {
    name: 'regexec',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['r'],
  },
  {
    name: 're-pattern',
    argumentIndex: 0,
    hasLiteralForm: true,
    languages: ['clojure'],
    opener: 'space',
  },
  {
    name: 'Regex.new',
    argumentIndex: 0,
    hasLiteralForm: true,
    languages: ['crystal'],
  },
  {
    name: 'nre.re',
    argumentIndex: 0,
    hasLiteralForm: true,
    languages: ['nim'],
  },
  {
    name: 'regex.regex_opt',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['vlang'],
  },
  {
    name: 'regex',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['dlang'],
  },
  {
    name: 'regcomp',
    argumentIndex: 1,
    hasLiteralForm: false,
    languages: ['c', 'cpp'],
  },
  {
    name: 'pcre_compile',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['c', 'cpp'],
  },
  {
    name: 'pcre2_compile',
    argumentIndex: 0,
    hasLiteralForm: false,
    languages: ['c', 'cpp'],
  },
]);

const STRING_METHODS: readonly MethodCall[] = deepFreeze([
  { name: '.match', argumentIndex: 0, languages: ['javascript'] },
  { name: '.matchAll', argumentIndex: 0, languages: ['javascript'] },
  { name: '.search', argumentIndex: 0, languages: ['javascript'] },
  {
    name: '.matches',
    argumentIndex: 0,
    languages: ['java', 'kotlin', 'scala'],
    matching: 'whole',
  },
  {
    name: '.replaceAll',
    argumentIndex: 0,
    languages: ['java', 'scala'],
    matching: 'none',
  },
  {
    name: '.replaceFirst',
    argumentIndex: 0,
    languages: ['java', 'scala'],
    matching: 'none',
  },
  {
    name: '.split',
    argumentIndex: 0,
    languages: ['java', 'scala'],
    matching: 'none',
  },
]);

const RE2_RECEIVER = 'RE2::';

export const callsOf = (language: LanguageId): RegexCall[] =>
  REGEX_CALLS.filter((call) => call.languages.includes(language));

/** The string methods that compile their argument, under names many other objects also use */
export const methodsOf = (language: LanguageId): MethodCall[] =>
  STRING_METHODS.filter((method) => method.languages.includes(language));

const skipDeclarator = (text: string, from: number): number => {
  let index = skipSpace(text, from);

  while (index < text.length && isIdentifierChar(text[index])) index += 1;

  return skipSpace(text, index);
};

const firstArgument = (text: string, afterParen: number): number =>
  text[skipSpace(text, afterParen)] === ')' ? -1 : afterParen;

const isWordBoundaryMatch = (
  text: string,
  at: number,
  name: string
): boolean => {
  const before = text[at - 1] ?? '';

  if (isIdentifierChar(name[0]) && isIdentifierChar(before)) return false;

  const after = text[at + name.length] ?? '';

  return !isIdentifierChar(after);
};

const skipArguments = (
  text: string,
  afterParen: number,
  count: number
): number => {
  let index = afterParen;
  let depth = 0;
  let skipped = 0;

  while (index < text.length && skipped < count) {
    const char = text[index];

    if (QUOTES.has(char)) {
      const literal = readLiteral(text, index);

      if (literal === null) return -1;

      index = literal.end + 1;
      continue;
    }

    if (CLOSER_OF.has(char)) depth += 1;

    if (CLOSERS.has(char)) {
      if (depth === 0) return -1;

      depth -= 1;
    }

    if (char === ',' && depth === 0) skipped += 1;

    index += 1;
  }

  return skipped === count ? index : -1;
};

const argumentStart = (
  text: string,
  afterName: number,
  opener: CallOpener,
  argumentIndex: number
): number => {
  if (opener === 'colon') {
    const colon = skipSpace(text, afterName);

    return text[colon] === ':' ? colon + 1 : -1;
  }

  if (opener === 'space')
    return text[afterName] === ' ' || text[afterName] === '\t'
      ? skipSpace(text, afterName)
      : -1;

  const paren =
    opener === 'declarator'
      ? skipDeclarator(text, afterName)
      : skipSpace(text, afterName);

  if (text[paren] !== '(') return -1;

  return argumentIndex === 0
    ? firstArgument(text, paren + 1)
    : skipArguments(text, paren + 1, argumentIndex);
};

/** Lists each call the text makes to the API: where its name sits and where its pattern argument starts */
export const callMatches = (
  text: string,
  { name, argumentIndex, opener = 'paren' }: CallSite
): CallMatch[] => {
  const matches: CallMatch[] = [];

  for (
    let at = text.indexOf(name);
    at !== -1;
    at = text.indexOf(name, at + name.length)
  ) {
    if (!isWordBoundaryMatch(text, at, name)) continue;

    const start = argumentStart(text, at + name.length, opener, argumentIndex);

    if (start !== -1) matches.push({ name: at, argument: start });
  }

  return matches;
};

/** Ruby's re2 gem names its class `RE2::Regexp`, which compiles on RE2 */
export const callsRe2 = (text: string, { name }: CallMatch): boolean =>
  text.startsWith(RE2_RECEIVER, name - RE2_RECEIVER.length);
