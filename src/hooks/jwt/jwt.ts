import type { JwtVerdict } from '../../types/hooks/jwt.js';
import type { FileAnalysis, LanguageId } from '../../types/scan.js';
import { codeLines } from '../../core/scan/lines.js';
import { EMPTY_ANALYSIS, forDetectedLanguage } from '../../core/scan/scope.js';
import {
  disableIsStandalone,
  disableVerifyOf,
  pinOptionOf,
  pinPresentOf,
  requiresExplicitPin,
  verifyCallOf,
} from './patterns.js';

const ASYMMETRIC = /^(?:RS|ES|PS)(?:256|384|512)$/i;
const HMAC = /^HS(?:256|384|512)$/i;

/** An allowlist entry read from the token itself, such as `header.alg` or `header["alg"]` */
const TOKEN_ALGORITHM = /\.\s{0,4}alg\b|\[\s{0,4}["']alg["']/;

const WINDOW = 6;

/** A name bound by `const`, `let`, or `var`, or assigned at the start of a line, as Python, Ruby, and Go (`:=`) write it */
const DECLARATION =
  /\b(?:const|let|var)\s{1,16}([A-Za-z_$][\w$]{0,128})|^\s{0,64}([A-Za-z_$][\w$]{0,128})\s{0,16}(?::=|=(?![=>]))/;

/** An argument passed by name, spread with `**` in Python or `...` in Go */
const ARGUMENT_NAME = /^(?:\*\*\s{0,16})?([A-Za-z_$][\w$]{0,128})(?:\.\.\.)?$/;

/** A Python allowlist held in a name, and the list a declaration assigns it */
const LIST_NAME = /^([A-Za-z_]\w{0,128})$/;
const LIST_LITERAL = /=\s{0,16}[([{]([^\])}]{0,200})/;

const OPENERS = new Set(['(', '[', '{']);
const CLOSERS = new Set([')', ']', '}']);

const UNPINNED_DETAIL =
  'JWT verification with no algorithms allowlist in the call or where its options are declared: confirm what the resolved library release does with the key the call passes, or pin the accepted algorithms';
const UNSAFE_DETAIL =
  "JWT algorithms allowlist is unsafe ('none', an asymmetric algorithm mixed with HMAC, or the token's own alg): pin a single algorithm family in code";
const DISABLED_DETAIL =
  'JWT signature verification is disabled: the token is trusted without checking its signature';

const isUnsafeAllowlist = (body: string): boolean => {
  if (TOKEN_ALGORITHM.test(body)) return true;

  const algorithms = body.match(/[A-Za-z0-9]+/g) ?? [];

  if (algorithms.some((algorithm) => /^none$/i.test(algorithm))) return true;

  return (
    algorithms.some((algorithm) => ASYMMETRIC.test(algorithm)) &&
    algorithms.some((algorithm) => HMAC.test(algorithm))
  );
};

const windowFrom = (lines: readonly string[], index: number): string =>
  lines.slice(index, Math.min(lines.length, index + WINDOW)).join('\n');

const declarationsOf = (
  lines: readonly string[]
): ReadonlyMap<string, number[]> => {
  const declarations = new Map<string, number[]>();

  for (let index = 0; index < lines.length; index += 1) {
    const match = DECLARATION.exec(lines[index]);
    const name = match?.[1] ?? match?.[2];

    if (name === undefined) continue;

    declarations.set(name, [...(declarations.get(name) ?? []), index]);
  }

  return declarations;
};

/** The pin an allowlist written as an expression holds: unsafe when it reads the token's own `alg` or names a declared list that is unsafe */
const expressionPin = (
  value: string,
  lines: readonly string[],
  declarations: ReadonlyMap<string, number[]>
): 'unsafe' | 'sound' => {
  if (TOKEN_ALGORITHM.test(value)) return 'unsafe';

  const name = LIST_NAME.exec(value)?.[1];
  const lists = (name === undefined ? [] : (declarations.get(name) ?? []))
    .map((index) => LIST_LITERAL.exec(windowFrom(lines, index))?.[1])
    .filter((list) => list !== undefined);

  return lists.some(isUnsafeAllowlist) ? 'unsafe' : 'sound';
};

/** The allowlist a window pins: unsafe, sound, or none at all */
const pinIn = (
  window: string,
  language: LanguageId,
  lines: readonly string[],
  declarations: ReadonlyMap<string, number[]>
): 'unsafe' | 'sound' | null => {
  const match = pinOptionOf(language)?.exec(window) ?? null;

  if (match !== null) return isUnsafeAllowlist(match[1]) ? 'unsafe' : 'sound';

  const present = pinPresentOf(language)?.exec(window) ?? null;

  return present === null
    ? null
    : expressionPin(present[1].trim(), lines, declarations);
};

/** The arguments of the first call the window opens, split at its own commas, or none when the call does not close inside the window */
const argumentsOf = (window: string, call: RegExp): string[] => {
  const match = call.exec(window);

  if (match === null) return [];

  const items: string[] = [];
  let from = match.index + match[0].length;
  let depth = 0;

  for (let index = from; index < window.length; index += 1) {
    const char = window[index];

    if (OPENERS.has(char)) depth += 1;
    else if (CLOSERS.has(char) && depth > 0) depth -= 1;
    else if (CLOSERS.has(char))
      return [...items, window.slice(from, index)].map((item) => item.trim());
    else if (char === ',' && depth === 0) {
      items.push(window.slice(from, index));
      from = index + 1;
    }
  }

  return [];
};

/** The pin where the file declares an options name the call passes, past the token itself */
const declaredPin = (
  lines: readonly string[],
  declarations: ReadonlyMap<string, number[]>,
  window: string,
  call: RegExp,
  language: LanguageId
): 'unsafe' | 'sound' | null => {
  const names = argumentsOf(window, call)
    .slice(1)
    .map((argument) => ARGUMENT_NAME.exec(argument)?.[1])
    .filter((name) => name !== undefined);
  const pins = names
    .flatMap((name) => declarations.get(name) ?? [])
    .map((index) =>
      pinIn(windowFrom(lines, index), language, lines, declarations)
    )
    .filter((pin) => pin !== null);

  if (pins.includes('unsafe')) return 'unsafe';

  return pins.length > 0 ? 'sound' : null;
};

const verdictOf = (
  lines: readonly string[],
  declarations: ReadonlyMap<string, number[]>,
  index: number,
  language: LanguageId,
  call: RegExp,
  disable: RegExp | null
): Exclude<JwtVerdict, 'invalid'> => {
  const window = windowFrom(lines, index);

  if (disable !== null && disable.test(window)) return 'unsafe';

  const pin =
    pinIn(window, language, lines, declarations) ??
    declaredPin(lines, declarations, window, call, language);

  if (pin !== null) return pin === 'unsafe' ? 'unsafe' : 'safe';

  return requiresExplicitPin(language) ? 'unpinned' : 'safe';
};

const detailOf = (
  window: string,
  disable: RegExp | null,
  verdict: Exclude<JwtVerdict, 'invalid'>
): string | null => {
  if (verdict === 'unpinned') return UNPINNED_DETAIL;
  if (verdict === 'safe') return null;

  return disable !== null && disable.test(window)
    ? DISABLED_DETAIL
    : UNSAFE_DETAIL;
};

export const analyzeFor = (
  language: LanguageId,
  content: string
): FileAnalysis => {
  const call = verifyCallOf(language);

  if (call === null) return EMPTY_ANALYSIS;

  const disable = disableVerifyOf(language);
  const lines = codeLines(content, language);
  const declarations = declarationsOf(lines);
  const findings: string[] = [];
  const review: string[] = [];

  const add = (list: string[], detail: string): void => {
    if (!list.includes(detail)) list.push(detail);
  };

  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];

    if (call.test(line)) {
      const verdict = verdictOf(
        lines,
        declarations,
        index,
        language,
        call,
        disable
      );
      const detail = detailOf(windowFrom(lines, index), disable, verdict);

      if (detail !== null)
        add(verdict === 'unpinned' ? review : findings, detail);

      continue;
    }

    if (disableIsStandalone(language) && disable !== null && disable.test(line))
      add(findings, DISABLED_DETAIL);
  }

  return { findings, review, advisory: [] };
};

export const analyze = forDetectedLanguage(analyzeFor);

export const classify = (snippet: string, language: LanguageId): JwtVerdict => {
  const call = verifyCallOf(language);
  const disable = disableVerifyOf(language);
  const isCall = call !== null && call.test(snippet);
  const isDisable =
    disable !== null &&
    disable.test(snippet) &&
    (disableIsStandalone(language) || isCall);

  if (!isCall && !isDisable) return 'invalid';
  if (isDisable || call === null) return 'unsafe';

  const lines = codeLines(snippet, language);
  const index = lines.findIndex((line) => call.test(line));

  return verdictOf(
    lines,
    declarationsOf(lines),
    Math.max(index, 0),
    language,
    call,
    disable
  );
};
