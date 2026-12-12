import type {
  GuardedCallRule,
  InterpreterVerdict,
  ReceiverCallRule,
} from '../../types/hooks/interpreter.js';
import type { FileAnalysis, LanguageId } from '../../types/scan.js';
import {
  argumentsOf,
  codeLines,
  firedRules,
  windowFrom,
} from '../../core/scan/lines.js';
import { forDetectedLanguage } from '../../core/scan/scope.js';
import { guardedCallsOf, receiverCallsOf, rulesOf } from './patterns.js';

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

const boundNamesIn = (line: string, rule: ReceiverCallRule): string[] => {
  const names = rule.binding
    .exec(line)
    ?.slice(1)
    .find((group) => group !== undefined);

  return names === undefined
    ? []
    : Array.from(names.matchAll(rule.boundName), (match) => match[0]);
};

const harmlessNamesIn = (
  lines: readonly string[],
  rule: ReceiverCallRule
): ReadonlySet<string> => {
  const bound = new Set(lines.flatMap((line) => boundNamesIn(line, rule)));
  const built = lines
    .map((line) => rule.construction.exec(line))
    .filter(
      (match): match is RegExpExecArray => match !== null && bound.has(match[2])
    )
    .map((match) => match[1]);

  return new Set([...bound, ...built]);
};

const isProvenHarmless = (
  call: RegExpMatchArray,
  harmless: ReadonlySet<string>,
  rule: ReceiverCallRule
): boolean => {
  const [, receiver, unnamed, name] = call;

  if (unnamed !== undefined) return false;
  if (receiver === undefined) return harmless.has(name);

  return rule.literal.test(receiver) || harmless.has(receiver);
};

const anyCallOnUnprovenReceiver = (
  lines: readonly string[],
  rule: ReceiverCallRule
): boolean => {
  const calls = lines.flatMap((line) => Array.from(line.matchAll(rule.call)));

  if (calls.length === 0) return false;

  const harmless = harmlessNamesIn(lines, rule);

  return calls.some((call) => !isProvenHarmless(call, harmless, rule));
};

const sinksIn = (language: LanguageId, content: string): string[] => {
  const fired = firedRules(content, rulesOf(language), language);
  const isPending = (rule: GuardedCallRule | ReceiverCallRule): boolean =>
    !fired.includes(rule.detail) && content.search(rule.call) !== -1;
  const guarded = guardedCallsOf(language).filter(isPending);
  const received = receiverCallsOf(language).filter(isPending);

  if (guarded.length === 0 && received.length === 0) return fired;

  const lines = codeLines(content, language);
  const unguarded = guarded
    .filter((rule) => anyCallUnguarded(lines, rule))
    .map((rule) => rule.detail);
  const unproven = received
    .filter((rule) => anyCallOnUnprovenReceiver(lines, rule))
    .map((rule) => rule.detail);

  return [...fired, ...unguarded, ...unproven];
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
