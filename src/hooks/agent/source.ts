import type {
  AgentDialect,
  AgentSource,
  CodeSpan,
} from '../../types/hooks/agent.js';
import type { SourceToken } from '../../types/hooks/regex.js';
import type { LanguageId } from '../../types/scan.js';
import { CLOSER_OF, CLOSERS } from '../regex/lexer.js';
import { readSource } from '../regex/source.js';

const BLANKED = /[^\n]/g;

const CALLEE =
  /^[A-Za-z_$][\w$]{0,128}(?:\s{0,16}\.\s{0,16}[A-Za-z_$][\w$]{0,128}){0,8}\s{0,16}\(/;

const CALLEE_LENGTH = 1200;

const SPACE = /\s/;

/** Where the bracket opened at `open` closes, or -1 when it never does */
export const closingOf = (text: string, open: number): number => {
  const expected: string[] = [];

  for (let index = open; index < text.length; index += 1) {
    const char = text[index];
    const closer = CLOSER_OF.get(char);

    if (closer !== undefined) {
      expected.push(closer);
      continue;
    }

    if (!CLOSERS.has(char)) continue;
    if (expected.pop() !== char) return -1;
    if (expected.length === 0) return index;
  }

  return -1;
};

/** The inside of the bracket opened at `open`, or null when it never closes */
export const bracketFrom = (text: string, open: number): CodeSpan | null => {
  const close = closingOf(text, open);

  if (close === -1) return null;

  return {
    from: open + 1,
    to: close,
    kind: text[open] === '{' ? 'members' : 'arguments',
  };
};

export const trimmedSpan = (
  text: string,
  from: number,
  to: number,
  kind: CodeSpan['kind']
): CodeSpan => {
  let start = from;
  let end = to;

  while (start < end && SPACE.test(text[start])) start += 1;
  while (end > start && SPACE.test(text[end - 1])) end -= 1;

  return { from: start, to: end, kind };
};

/** Each item a bracket's body separates with a comma of its own */
export const itemsOf = (text: string, span: CodeSpan): CodeSpan[] => {
  const items: CodeSpan[] = [];
  let start = span.from;
  let depth = 0;

  for (let index = span.from; index < span.to; index += 1) {
    const char = text[index];

    if (CLOSER_OF.has(char)) depth += 1;
    else if (CLOSERS.has(char)) depth -= 1;
    else if (char === ',' && depth === 0) {
      items.push(trimmedSpan(text, start, index, span.kind));
      start = index + 1;
    }
  }

  items.push(trimmedSpan(text, start, span.to, span.kind));

  return items.filter((item) => item.to > item.from);
};

/** Where the value written at `at` opens its bracket: an object or dictionary literal, or a call's arguments */
const openingAt = (text: string, at: number): number => {
  if (text[at] === '{') return at;

  const callee = CALLEE.exec(text.slice(at, at + CALLEE_LENGTH));

  return callee === null ? -1 : at + callee[0].length - 1;
};

/** The inside of the one literal or call a value is, or null when the value is anything else */
export const bracketedIn = (text: string, span: CodeSpan): CodeSpan | null => {
  const open = openingAt(text, span.from);
  const inner = open === -1 ? null : bracketFrom(text, open);

  return inner !== null && inner.to === span.to - 1 ? inner : null;
};

const withSlashLiteralsBlanked = (
  bare: string,
  tokens: readonly SourceToken[]
): string => {
  const slashes = tokens.filter((token) => token.kind === 'slash');

  if (slashes.length === 0) return bare;

  const pieces: string[] = [];
  let from = 0;

  for (const { open, end } of slashes) {
    pieces.push(
      bare.slice(from, open + 1),
      bare.slice(open + 1, end).replace(BLANKED, ' ')
    );
    from = end;
  }

  pieces.push(bare.slice(from));

  return pieces.join('');
};

const declarationsOf = (
  bare: string,
  pattern: RegExp
): ReadonlyMap<string, readonly CodeSpan[]> => {
  const declarations = new Map<string, CodeSpan[]>();

  for (const match of bare.matchAll(pattern)) {
    const open = openingAt(bare, match.index + match[0].length);
    const value = open === -1 ? null : bracketFrom(bare, open);

    if (value === null) continue;

    declarations.set(match[1], [...(declarations.get(match[1]) ?? []), value]);
  }

  return declarations;
};

export const readAgentSource = (
  content: string,
  language: LanguageId,
  dialect: AgentDialect
): AgentSource => {
  const { code, bare, tokens } = readSource(content, language);
  const structure = withSlashLiteralsBlanked(bare, tokens);

  return {
    code,
    bare: structure,
    declarations: declarationsOf(structure, dialect.declarations),
  };
};
