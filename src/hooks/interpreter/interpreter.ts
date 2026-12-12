import type {
  GuardedCallRule,
  InterpreterVerdict,
} from '../../types/hooks/interpreter.js';
import type { FileAnalysis, LanguageId } from '../../types/scan.js';
import {
  argumentsOf,
  codeLines,
  firedRules,
  windowFrom,
} from '../../core/scan/lines.js';
import { forDetectedLanguage } from '../../core/scan/scope.js';
import { guardedCallsOf, rulesOf } from './patterns.js';

const MAX_CALL_SPAN = 2000;

const guardOf = (
  items: readonly string[],
  rule: GuardedCallRule
): string | undefined => {
  const named = items.find((item) => rule.keyword.test(item));

  return named === undefined
    ? items[rule.position]
    : named.replace(rule.keyword, '');
};

const isGuarded = (call: string, rule: GuardedCallRule): boolean => {
  const { items, closed } = argumentsOf(call, rule.call);

  if (!closed) return false;

  const guard = guardOf(items, rule);

  return guard !== undefined && rule.safe.test(guard);
};

const lineHasUnguardedCall = (
  line: string,
  window: string,
  rule: GuardedCallRule
): boolean => {
  let offset = 0;
  let match = rule.call.exec(line);

  while (match !== null) {
    const start = offset + match.index;

    if (!isGuarded(window.slice(start, start + MAX_CALL_SPAN), rule))
      return true;

    offset = start + match[0].length;
    match = rule.call.exec(line.slice(offset));
  }

  return false;
};

const anyCallUnguarded = (
  lines: readonly string[],
  rule: GuardedCallRule
): boolean =>
  lines.some(
    (line, index) =>
      rule.call.test(line) &&
      lineHasUnguardedCall(line, windowFrom(lines, index), rule)
  );

const sinksIn = (language: LanguageId, content: string): string[] => {
  const fired = firedRules(content, rulesOf(language), language);
  const pending = guardedCallsOf(language).filter(
    (rule) => !fired.includes(rule.detail)
  );

  if (pending.length === 0) return fired;

  const lines = codeLines(content, language);
  const unguarded = pending
    .filter((rule) => anyCallUnguarded(lines, rule))
    .map((rule) => rule.detail);

  return [...fired, ...unguarded];
};

export const analyzeFor = (
  language: LanguageId,
  content: string
): FileAnalysis => ({
  findings: [],
  review: sinksIn(language, content),
  advisory: [],
});

export const analyze = forDetectedLanguage(analyzeFor);

export const classify = (
  snippet: string,
  language: LanguageId
): InterpreterVerdict =>
  sinksIn(language, snippet).length > 0 ? 'careful' : 'safe';
