import type {
  CallArguments,
  CommentScan,
  CommentSpec,
  LanguageId,
  LineRule,
  NearRule,
  WindowRule,
} from '../../types/scan.js';

const C_STYLE: CommentSpec = { line: ['//'], block: ['/*', '*/'] };
const HASH: CommentSpec = { line: ['#'] };

const COMMENT_SPECS: Partial<Record<LanguageId, CommentSpec>> = {
  javascript: C_STYLE,
  c: C_STYLE,
  cpp: C_STYLE,
  objc: C_STYLE,
  java: C_STYLE,
  kotlin: C_STYLE,
  csharp: C_STYLE,
  go: C_STYLE,
  rust: C_STYLE,
  swift: C_STYLE,
  scala: C_STYLE,
  dart: C_STYLE,
  vlang: C_STYLE,
  dlang: C_STYLE,
  php: { line: ['//', '#'], block: ['/*', '*/'] },
  python: HASH,
  ruby: HASH,
  perl: HASH,
  elixir: HASH,
  r: HASH,
  julia: HASH,
  crystal: HASH,
  nim: HASH,
  powershell: HASH,
  clojure: { line: [';'] },
};

/** A secret in a `#` comment of an unknown file is still scanned */
const FALLBACK: CommentSpec = C_STYLE;

export const commentSpec = (language?: LanguageId | null): CommentSpec =>
  (language && COMMENT_SPECS[language]) || FALLBACK;

const LEADING_WHITESPACE = /^\s*/;

const isWholeLineComment = (line: string, spec: CommentSpec): boolean => {
  const rest = line.slice(LEADING_WHITESPACE.exec(line)![0].length);

  return spec.line.some(
    (leader) =>
      rest.startsWith(leader) && !(leader === '#' && rest.startsWith('#['))
  );
};

const scanOutsideBlock = (line: string, spec: CommentSpec): CommentScan => {
  if (isWholeLineComment(line, spec)) return { text: '', inBlock: false };
  if (spec.block === undefined) return { text: line, inBlock: false };

  const [open, close] = spec.block;
  let text = '';
  let index = 0;
  let inString = false;
  let quote = '';

  while (index < line.length) {
    const char = line[index];

    if (inString) {
      text += char;

      if (char === '\\') {
        text += line[index + 1] ?? '';
        index += 2;
        continue;
      }

      if (char === quote) inString = false;

      index += 1;
      continue;
    }

    if (spec.line.some((leader) => line.startsWith(leader, index)))
      return { text: text + line.slice(index), inBlock: false };

    if (line.startsWith(open, index)) {
      const closeAt = line.indexOf(close, index + open.length);

      if (closeAt === -1) return { text, inBlock: true };

      text += ' ';
      index = closeAt + close.length;
      continue;
    }

    if (char === '"' || char === "'" || char === '`') {
      inString = true;
      quote = char;
    }

    text += char;
    index += 1;
  }

  return { text, inBlock: false };
};

const scanLine = (
  line: string,
  spec: CommentSpec,
  inBlock: boolean
): CommentScan => {
  if (!inBlock) return scanOutsideBlock(line, spec);
  if (spec.block === undefined) return { text: line, inBlock: false };

  const closeAt = line.indexOf(spec.block[1]);

  if (closeAt === -1) return { text: '', inBlock: true };

  return scanOutsideBlock(line.slice(closeAt + spec.block[1].length), spec);
};

/** Blanks comments per language, keeping every line at its index */
export const codeLines = (
  content: string,
  language?: LanguageId | null
): string[] => {
  const spec = commentSpec(language);
  const lines = content.split('\n');
  const result: string[] = [];
  let inBlock = false;

  for (const line of lines) {
    const scanned = scanLine(line, spec, inBlock);

    result.push(scanned.text);
    inBlock = scanned.inBlock;
  }

  return result;
};

/** Every line a block comment could open, cover, or close, read generously: a marker inside a string or after a line comment still counts */
export const blockCommentReach = (
  lines: readonly string[],
  language: LanguageId | null
): boolean[] => {
  const { block } = commentSpec(language);

  if (block === undefined) return lines.map(() => false);

  const [open, close] = block;
  const reached: boolean[] = [];
  let inBlock = false;

  for (const line of lines) {
    let touched = inBlock;
    let position = 0;

    while (position <= line.length) {
      const marker = line.indexOf(inBlock ? close : open, position);

      if (marker === -1) break;

      touched = true;
      inBlock = !inBlock;
      position = marker + (inBlock ? open.length : close.length);
    }

    reached.push(touched);
  }

  return reached;
};

const CALL_WINDOW = 6;
const OPENERS = new Set(['(', '[', '{']);
const CLOSERS = new Set([')', ']', '}']);

/** The line at an index joined with the lines a call opened on it can span */
export const windowFrom = (lines: readonly string[], index: number): string =>
  lines.slice(index, Math.min(lines.length, index + CALL_WINDOW)).join('\n');

/** The arguments of the first call the window opens, split at its own commas: all of them when the call closes inside the window, or those completed before it ends */
export const argumentsOf = (window: string, call: RegExp): CallArguments => {
  const match = call.exec(window);

  if (match === null) return { items: [], closed: false };

  const items: string[] = [];
  let from = match.index + match[0].length;
  let depth = 0;

  for (let index = from; index < window.length; index += 1) {
    const char = window[index];

    if (OPENERS.has(char)) depth += 1;
    else if (CLOSERS.has(char) && depth > 0) depth -= 1;
    else if (CLOSERS.has(char))
      return {
        items: [...items, window.slice(from, index)].map((item) => item.trim()),
        closed: true,
      };
    else if (char === ',' && depth === 0) {
      items.push(window.slice(from, index));
      from = index + 1;
    }
  }

  return { items: items.map((item) => item.trim()), closed: false };
};

export const firedRules = (
  content: string,
  rules: LineRule[],
  language?: LanguageId | null
): string[] => {
  const lines = codeLines(content, language);

  return rules
    .filter((rule) => lines.some((line) => rule.regex.test(line)))
    .map((rule) => rule.detail);
};

const anyCallMissesGuard = (
  content: string,
  rule: WindowRule,
  language?: LanguageId | null
): boolean => {
  const lines = codeLines(content, language);

  for (let index = 0; index < lines.length; index += 1) {
    if (!rule.call.test(lines[index])) continue;

    const window = lines
      .slice(index, Math.min(lines.length, index + rule.window))
      .join('\n');

    if (!rule.guard.test(window)) return true;
  }

  return false;
};

export const firedWindowRules = (
  content: string,
  rules: WindowRule[],
  language?: LanguageId | null
): string[] =>
  rules
    .filter((rule) => anyCallMissesGuard(content, rule, language))
    .map((rule) => rule.detail);

const anyCallNearMarker = (
  content: string,
  rule: NearRule,
  language?: LanguageId | null
): boolean => {
  const lines = codeLines(content, language);

  return lines.some((line, index) => {
    if (!rule.call.test(line)) return false;

    const near = lines
      .slice(Math.max(0, index - rule.before), index + rule.window)
      .join('\n');

    return (
      rule.marker.test(near) &&
      (rule.unless === null || !rule.unless.test(near))
    );
  });
};

export const firedNearRules = (
  content: string,
  rules: NearRule[],
  language?: LanguageId | null
): string[] =>
  rules
    .filter((rule) => anyCallNearMarker(content, rule, language))
    .map((rule) => rule.detail);
