import type {
  AgentDialect,
  AgentSource,
  CodeSpan,
} from '../../types/hooks/agent.js';
import type { SourceToken } from '../../types/hooks/regex.js';
import type { LanguageId } from '../../types/scan.js';
import { CLOSER_OF, CLOSERS, readLiteral } from '../regex/lexer.js';
import { readSource, slashAt } from '../regex/source.js';

const BLANKED = /[^\n]/g;

const CALLEE =
  /^[A-Za-z_$][\w$]{0,128}(?:\s{0,16}\.\s{0,16}[A-Za-z_$][\w$]{0,128}){0,8}\s{0,16}\(/;

const CALLEE_LENGTH = 1200;

const SPACE = /\s/;

const TEMPLATE = '`';

const INTERPOLATION = '${';

const QUOTES = new Set(['"', "'"]);

const LINE_COMMENT = '//';

const BLOCK_COMMENT = '/*';

const BLOCK_COMMENT_END = '*/';

/** What follows a value given as an argument or an item, never as a statement */
const ITEM_FOLLOWERS: ReadonlySet<string> = new Set([',', ...CLOSERS]);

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

/** The first character past the whitespace that starts at `from`, or an empty string at the end */
export const nextCodeChar = (text: string, from: number): string => {
  let index = from;

  while (index < text.length && SPACE.test(text[index])) index += 1;

  return text[index] ?? '';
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

/** Where the JavaScript code token at `at` ends: a quoted string, a comment, or a regular expression literal, or `at` itself for anything else */
const codeTokenEnd = (text: string, at: number): number => {
  if (QUOTES.has(text[at])) return readLiteral(text, at)?.end ?? at;

  if (text.startsWith(LINE_COMMENT, at)) {
    const newline = text.indexOf('\n', at);

    return newline === -1 ? text.length : newline - 1;
  }

  if (text.startsWith(BLOCK_COMMENT, at)) {
    const close = text.indexOf(BLOCK_COMMENT_END, at + BLOCK_COMMENT.length);

    return close === -1 ? text.length : close + 1;
  }

  const slash = text[at] === '/' ? slashAt(text, at, 'javascript') : null;

  return slash === null ? at : slash.end + slash.flags.length;
};

/** The body of each outermost JavaScript template literal, past its opening backtick and up to its closing one, its interpolations included */
const templateBodies = (text: string): (readonly [number, number])[] => {
  const bodies: (readonly [number, number])[] = [];
  const interpolations: number[] = [];
  let inTemplate = false;
  let opened = 0;

  for (let index = 0; index < text.length; index += 1) {
    const char = text[index];

    if (inTemplate) {
      if (char === '\\') index += 1;
      else if (text.startsWith(INTERPOLATION, index)) {
        interpolations.push(0);
        inTemplate = false;
        index += 1;
      } else if (char === TEMPLATE) {
        inTemplate = false;
        if (interpolations.length === 0) bodies.push([opened, index]);
      }

      continue;
    }

    if (char === TEMPLATE) {
      if (interpolations.length === 0) opened = index + 1;
      inTemplate = true;
      continue;
    }

    const depth = interpolations.length - 1;

    if (depth >= 0 && char === '{') interpolations[depth] += 1;
    else if (depth >= 0 && char === '}' && interpolations[depth] > 0)
      interpolations[depth] -= 1;
    else if (depth >= 0 && char === '}') {
      interpolations.pop();
      inTemplate = true;
    } else index = codeTokenEnd(text, index);
  }

  if (inTemplate || interpolations.length > 0)
    bodies.push([opened, text.length]);

  return bodies;
};

/** JavaScript with every template literal's body blanked at the same offsets: the shared lexer reads one spanning lines as code */
export const blankTemplates = (text: string): string => {
  const bodies = templateBodies(text);

  if (bodies.length === 0) return text;

  const pieces: string[] = [];
  let from = 0;

  for (const [open, close] of bodies) {
    pieces.push(
      text.slice(from, open),
      text.slice(open, close).replace(BLANKED, ' ')
    );
    from = close;
  }

  pieces.push(text.slice(from));

  return pieces.join('');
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

/** Each declared name with every value the file gives it, leaving out a keyword argument laid on a line of its own */
const declarationsOf = (
  bare: string,
  pattern: RegExp
): ReadonlyMap<string, readonly CodeSpan[]> => {
  const declarations = new Map<string, CodeSpan[]>();

  for (const match of bare.matchAll(pattern)) {
    const from = match.index + match[0].length;
    const open = openingAt(bare, from);
    const inner = open === -1 ? null : bracketFrom(bare, open);

    if (inner === null || ITEM_FOLLOWERS.has(nextCodeChar(bare, inner.to + 1)))
      continue;

    const value: CodeSpan = { from, to: inner.to + 1, kind: inner.kind };
    const values = declarations.get(match[1]);

    if (values === undefined) declarations.set(match[1], [value]);
    else values.push(value);
  }

  return declarations;
};

const writtenNames = (
  bare: string,
  patterns: readonly RegExp[]
): ReadonlySet<string> =>
  new Set(
    patterns.flatMap((pattern) =>
      [...bare.matchAll(pattern)].map((match) => match[1])
    )
  );

export const readAgentSource = (
  content: string,
  language: LanguageId,
  dialect: AgentDialect
): AgentSource => {
  const { code, bare, tokens } = readSource(
    dialect.structural(content),
    language
  );
  const structure = withSlashLiteralsBlanked(bare, tokens);

  return {
    code,
    bare: structure,
    declarations: declarationsOf(structure, dialect.declarations),
    written: writtenNames(structure, dialect.writes),
  };
};
