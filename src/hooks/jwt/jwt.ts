import type { JwtPin, JwtSource, JwtVerdict } from '../../types/hooks/jwt.js';
import type { FileAnalysis, LanguageId } from '../../types/scan.js';
import { codeLines, commentSpec } from '../../core/scan/lines.js';
import { EMPTY_ANALYSIS, forDetectedLanguage } from '../../core/scan/scope.js';
import {
  disableIsStandalone,
  disableVerifyOf,
  methodPinOf,
  pinOptionOf,
  pinPresentOf,
  requiresExplicitPin,
  verifyCallOf,
} from './patterns.js';

const ASYMMETRIC = /^(?:RS|ES|PS)(?:256|384|512)$/i;
const HMAC = /^HS(?:256|384|512)$/i;

/** The token's own `alg`, read from its header: `decoded.header.alg`, `header["alg"]`, `$header->alg`, or `header.get("alg")` */
const HEADER_ALGORITHM =
  /header\w{0,64}(?:\s{0,4}\([^()\n]{0,80}\))?\s{0,4}(?:(?:\.|->)\s{0,4}alg\b|\[\s{0,4}["']alg["']|\.get\(\s{0,4}["']alg["'])/i;

/** An `alg` read from a value the file does not tie to the token, such as a key or a config */
const ALGORITHM_READ =
  /(?:\.|->)\s{0,4}alg\b|\[\s{0,4}["']alg["']|\.get\(\s{0,4}["']alg["']/;

const WINDOW = 6;

/** A name bound by `const`, `let`, or `var`, or assigned at the start of a line, as Python, Ruby, and Go (`:=`) write it */
const DECLARATION =
  /\b(?:const|let|var)\s{1,16}([A-Za-z_$][\w$]{0,128})|^\s{0,64}([A-Za-z_$][\w$]{0,128})\s{0,16}(?::=|=(?![=>]))/;

/** The names an object destructuring binds, and the value it reads them from: `const { alg } = decoded.header` */
const DESTRUCTURING =
  /\b(?:const|let|var)\s{1,16}\{([^}]{1,200})\}\s{0,16}=([^;\n]{1,200})/;

/** One destructured property, renamed or not: `alg` or `alg: algorithm` */
const BINDING =
  /^([A-Za-z_$][\w$]{0,128})(?:\s{0,16}:\s{0,16}([A-Za-z_$][\w$]{0,128}))?$/;

/** An argument passed by name, spread with `**` in Python or `...` in Go */
const ARGUMENT_NAME = /^(?:\*\*\s{0,16})?([A-Za-z_$][\w$]{0,128})(?:\.\.\.)?$/;

/** A name spread into an object argument, such as `{ ...BASE, audience }` */
const SPREAD = /\.\.\.\s{0,4}([A-Za-z_$][\w$]{0,128})/g;

const NAME = /^([A-Za-z_$][\w$]{0,128})$/;

/** The list a declaration assigns, Go's `[]string{...}` included */
const LIST_LITERAL =
  /^[^=\n]{0,200}=\s{0,16}(?:\[\]string\s{0,4})?[([{]([^\])}]{0,200})/;

const OPENERS = new Set(['(', '[', '{']);
const CLOSERS = new Set([')', ']', '}']);

const QUOTES = new Set(['"', "'", '`']);

const PIN_PRECEDENCE: readonly JwtPin[] = ['unsafe', 'sound', 'unresolved'];

const UNPINNED_DETAIL =
  'JWT verification with no algorithms allowlist the file can read, in the call or in a name it declares: confirm the allowlist never comes from the token and what the resolved library release does with the key the call passes, or pin the accepted algorithms in code';
const UNSAFE_DETAIL =
  "JWT algorithms allowlist is unsafe ('none', an asymmetric algorithm mixed with HMAC, or the token's own alg): pin a single algorithm family in code";
const DISABLED_DETAIL =
  'JWT signature verification is disabled: the token is trusted without checking its signature';

const windowFrom = (lines: readonly string[], index: number): string =>
  lines.slice(index, Math.min(lines.length, index + WINDOW)).join('\n');

const lineFrom = (text: string, start: number): string => {
  const end = text.indexOf('\n', start);

  return end === -1 ? text.slice(start) : text.slice(start, end);
};

/** The arguments of the first call the window opens, split at its own commas: all of them when the call closes inside the window, or those completed before it ends */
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

  return items.map((item) => item.trim());
};

/** A line up to its trailing comment, leaving a comment leader inside a string alone */
const withoutComment = (line: string, leaders: readonly string[]): string => {
  let quote: string | null = null;

  for (let index = 0; index < line.length; index += 1) {
    const char = line[index];

    if (
      quote === null &&
      leaders.some((leader) => line.startsWith(leader, index))
    )
      return line.slice(0, index);

    if (quote === null && QUOTES.has(char)) quote = char;
    else if (char === '\\') index += 1;
    else if (char === quote) quote = null;
  }

  return line;
};

const bindingsOf = (names: string): RegExpExecArray[] =>
  names
    .split(',')
    .map((element) => BINDING.exec(element.trim()))
    .filter((binding) => binding !== null);

const boundName = (binding: RegExpExecArray): string =>
  binding[2] ?? binding[1];

const declaredNames = (line: string): string[] => {
  const destructured = DESTRUCTURING.exec(line);

  if (destructured !== null) return bindingsOf(destructured[1]).map(boundName);

  const match = DECLARATION.exec(line);

  if (match === null) return [];
  if (match[1] !== undefined) return [match[1]];

  return line.trimEnd().endsWith(',') ? [] : [match[2]];
};

const declarationsOf = (
  lines: readonly string[]
): ReadonlyMap<string, readonly number[]> => {
  const declarations = new Map<string, number[]>();

  for (let index = 0; index < lines.length; index += 1)
    for (const name of declaredNames(lines[index])) {
      const indexes = declarations.get(name);

      if (indexes === undefined) declarations.set(name, [index]);
      else indexes.push(index);
    }

  return declarations;
};

const sourceOf = (
  lines: readonly string[],
  language: LanguageId
): JwtSource => ({
  lines,
  language,
  declarations: declarationsOf(lines),
  pins: new Map(),
});

/** The declaration of a name nearest above a line, or the first below it when none is above */
const nearestDeclaration = (
  source: JwtSource,
  name: string,
  index: number
): number | undefined => {
  const indexes = source.declarations.get(name);

  if (indexes === undefined) return undefined;

  let low = 0;
  let high = indexes.length;

  while (low < high) {
    const middle = (low + high) >>> 1;

    if (indexes[middle] <= index) low = middle + 1;
    else high = middle;
  }

  return indexes[Math.max(low - 1, 0)];
};

const destructuredValue = (line: string, name: string): string | undefined => {
  const destructured = DESTRUCTURING.exec(line);

  if (destructured === null) return undefined;

  const binding = bindingsOf(destructured[1]).find(
    (candidate) => boundName(candidate) === name
  );

  return binding === undefined
    ? undefined
    : `${destructured[2].trim()}.${binding[1]}`;
};

/** The value a declaration gives a name: the property a destructuring reads, or what follows its `=` */
const declaredValue = (line: string, name: string): string =>
  destructuredValue(line, name) ?? line.slice(line.indexOf('=') + 1);

const resolvedValue = (
  source: JwtSource,
  name: string,
  index: number
): string | undefined => {
  const declaration = nearestDeclaration(source, name, index);

  return declaration === undefined
    ? undefined
    : declaredValue(source.lines[declaration], name);
};

const isUnsafeAlgorithmSet = (code: string): boolean => {
  const algorithms = code.match(/[A-Za-z0-9]+/g) ?? [];

  if (algorithms.some((algorithm) => /^none$/i.test(algorithm))) return true;

  return (
    algorithms.some((algorithm) => ASYMMETRIC.test(algorithm)) &&
    algorithms.some((algorithm) => HMAC.test(algorithm))
  );
};

/** The pin a written allowlist holds, reading each bare name in it where the file declares it */
const allowlistPin = (
  body: string,
  source: JwtSource,
  index: number
): JwtPin => {
  const { line: leaders } = commentSpec(source.language);
  const code = body
    .split('\n')
    .map((line) => withoutComment(line, leaders))
    .join('\n');
  const values = code
    .split(',')
    .map((element) => NAME.exec(element.trim())?.[1])
    .filter((name) => name !== undefined)
    .map((name) => resolvedValue(source, name, index))
    .filter((value) => value !== undefined);
  const texts = [code, ...values];

  if (texts.some((text) => HEADER_ALGORITHM.test(text))) return 'unsafe';
  if (isUnsafeAlgorithmSet(code)) return 'unsafe';

  return texts.some((text) => ALGORITHM_READ.test(text))
    ? 'unresolved'
    : 'sound';
};

/** The pin an allowlist written as an expression holds: read through the name it holds where the file declares it, and unresolved anywhere else */
const expressionPin = (
  window: string,
  present: RegExpExecArray,
  source: JwtSource,
  index: number
): JwtPin => {
  if (HEADER_ALGORITHM.test(lineFrom(window, present.index))) return 'unsafe';

  const name = NAME.exec(present[1].trim())?.[1];

  if (name === undefined) return 'unresolved';

  const declaration = nearestDeclaration(source, name, index);

  if (declaration === undefined) return 'unresolved';

  const list = LIST_LITERAL.exec(windowFrom(source.lines, declaration))?.[1];

  if (list !== undefined) return allowlistPin(list, source, declaration);

  return HEADER_ALGORITHM.test(declaredValue(source.lines[declaration], name))
    ? 'unsafe'
    : 'unresolved';
};

/** The allowlist a window pins, or none at all */
const pinIn = (
  window: string,
  source: JwtSource,
  index: number
): JwtPin | null => {
  const written = pinOptionOf(source.language)?.exec(window);

  if (written) return allowlistPin(written[1], source, index);
  if (methodPinOf(source.language)?.test(window)) return 'sound';

  const present = pinPresentOf(source.language)?.exec(window);

  return present ? expressionPin(window, present, source, index) : null;
};

const declarationPin = (source: JwtSource, index: number): JwtPin | null => {
  const known = source.pins.get(index);

  if (known !== undefined) return known;

  const pin = pinIn(windowFrom(source.lines, index), source, index);

  source.pins.set(index, pin);

  return pin;
};

const namesPassed = (argument: string): string[] => {
  const name = ARGUMENT_NAME.exec(argument)?.[1];

  return name === undefined
    ? Array.from(argument.matchAll(SPREAD), (match) => match[1])
    : [name];
};

/** The pin where the file declares a name the call passes past the token, read at the declaration nearest the call */
const declaredPin = (
  window: string,
  call: RegExp,
  source: JwtSource,
  index: number
): JwtPin | null => {
  const pins = argumentsOf(window, call)
    .slice(1)
    .flatMap(namesPassed)
    .map((name) => nearestDeclaration(source, name, index))
    .filter((declaration) => declaration !== undefined)
    .map((declaration) => declarationPin(source, declaration));

  return PIN_PRECEDENCE.find((pin) => pins.includes(pin)) ?? null;
};

const verdictOf = (
  source: JwtSource,
  index: number,
  window: string,
  call: RegExp,
  disable: RegExp | null
): Exclude<JwtVerdict, 'invalid'> => {
  if (disable !== null && disable.test(window)) return 'unsafe';

  const pin =
    pinIn(window, source, index) ?? declaredPin(window, call, source, index);

  if (pin === 'unsafe') return 'unsafe';
  if (pin === 'sound') return 'safe';

  return requiresExplicitPin(source.language, source.lines[index])
    ? 'unpinned'
    : 'safe';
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
  const findings: string[] = [];
  const review: string[] = [];
  let source: JwtSource | undefined;

  const add = (list: string[], detail: string): void => {
    if (!list.includes(detail)) list.push(detail);
  };

  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];

    if (call.test(line)) {
      source ??= sourceOf(lines, language);

      const window = windowFrom(lines, index);
      const verdict = verdictOf(source, index, window, call, disable);
      const detail = detailOf(window, disable, verdict);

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
  const index = Math.max(
    lines.findIndex((line) => call.test(line)),
    0
  );

  return verdictOf(
    sourceOf(lines, language),
    index,
    windowFrom(lines, index),
    call,
    disable
  );
};
