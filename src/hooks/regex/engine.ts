import type { RegexEngine, RubyVersion } from '../../types/hooks/regex.js';
import type { LanguageId } from '../../types/scan.js';

const LINEAR_BY_DEFAULT: ReadonlySet<LanguageId> = new Set(['go', 'rust']);

const BACKTRACKING_LIBRARY: Partial<Record<LanguageId, RegExp>> = {
  go: /\b(?:regexp2|pcre|rubex)\b/,
  rust: /\b(?:fancy_regex|pcre2?|onig|regress)\b/,
};

const RE2_BINDING: Partial<Record<LanguageId, RegExp>> = {
  java: /\bcom\.google\.re2j\./,
  python:
    /^[ \t]{0,16}(?:import[ \t]{1,16}re2\b|from[ \t]{1,16}re2[ \t]{1,16}import\b)/m,
};

const STANDARD_LIBRARY: Partial<Record<LanguageId, RegExp>> = {
  java: /\bjava\.util\.regex\./,
  python:
    /^[ \t]{0,16}(?:import[ \t]{1,16}(?:[\w.]{1,64}[ \t]{0,16},[ \t]{0,16}){0,16}(?:re|regex)\b|from[ \t]{1,16}(?:re|regex)[ \t]{1,16}import\b)/m,
};

const VERSION_FILE = /^(?:ruby-)?(\d{1,2})\.(\d{1,3})/;

const GEMFILE_RUBY = /^[ \t]{0,16}ruby[ \t]{1,16}["'](\d{1,2})\.(\d{1,3})/m;

const NEVER_MEMOIZED = /\\[1-9]|\\[gk][<']|\(\?[~(]/;

const LOOKAROUND_OR_ATOMIC = /\(\?(?:[=!>]|<[=!])/;

const MEMOIZED_SINCE: RubyVersion = { major: 3, minor: 2 };

const LOOKAROUNDS_MEMOIZED_SINCE: RubyVersion = { major: 3, minor: 3 };

const isAtLeast = (
  { major, minor }: RubyVersion,
  wanted: RubyVersion
): boolean =>
  major > wanted.major || (major === wanted.major && minor >= wanted.minor);

const versionIn = (match: RegExpExecArray | null): RubyVersion | null =>
  match === null ? null : { major: Number(match[1]), minor: Number(match[2]) };

/** Whether a language runs on a linear-time engine unless its package brings a backtracking one */
export const isLinearByDefault = (language: LanguageId): boolean =>
  LINEAR_BY_DEFAULT.has(language);

/** The engine a file's own imports run its patterns on: linear for Go's `regexp`, Rust's `regex`, and an RE2 binding imported alone */
export const engineOf = (language: LanguageId, code: string): RegexEngine => {
  if (isLinearByDefault(language))
    return BACKTRACKING_LIBRARY[language]?.test(code) === true
      ? 'backtracking'
      : 'linear';

  return RE2_BINDING[language]?.test(code) === true &&
    STANDARD_LIBRARY[language]?.test(code) !== true
    ? 'linear'
    : 'backtracking';
};

/** The Ruby version a project pins, from its `.ruby-version` or its Gemfile's `ruby` line */
export const rubyVersionOf = (
  versionFile: string,
  gemfile: string
): RubyVersion | null =>
  versionIn(VERSION_FILE.exec(versionFile.trim())) ??
  versionIn(GEMFILE_RUBY.exec(gemfile));

/** Ruby 3.2 and later match in linear time by memoization, except through a backreference, a subexpression call, a conditional, or an absence operator, and before 3.3 a lookaround or an atomic group */
export const runsMemoized = (
  version: RubyVersion | null,
  source: string
): boolean => {
  if (
    version === null ||
    !isAtLeast(version, MEMOIZED_SINCE) ||
    NEVER_MEMOIZED.test(source)
  )
    return false;

  return (
    isAtLeast(version, LOOKAROUNDS_MEMOIZED_SINCE) ||
    !LOOKAROUND_OR_ATOMIC.test(source)
  );
};
