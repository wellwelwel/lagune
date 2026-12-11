import type { LanguageId } from '../../types/scan.js';

const LINEAR_BY_DEFAULT: ReadonlySet<LanguageId> = new Set(['go', 'rust']);

const BACKTRACKING_LIBRARY: Partial<Record<LanguageId, RegExp>> = {
  go: /\bregexp2\b/,
  rust: /\b(?:fancy_regex|pcre2|onig)\b/,
};

/** Go's `regexp` and Rust's `regex` never backtrack, so no pattern they run can hang, unless the file brings a backtracking library */
export const runsOnLinearEngine = (
  language: LanguageId,
  text: string
): boolean =>
  LINEAR_BY_DEFAULT.has(language) &&
  !(BACKTRACKING_LIBRARY[language]?.test(text) ?? false);
