import type {
  AgentSource,
  CarrierLevel,
  Carriers,
  CodeSpan,
} from '../../types/hooks/agent.js';
import { deepFreeze } from '../../core/collections.js';
import { bracketedIn, bracketFrom, itemsOf, trimmedSpan } from './source.js';

const NONE: Carriers = deepFreeze({ names: [], opaque: false, capped: false });

const OPAQUE: Carriers = deepFreeze({ names: [], opaque: true, capped: false });

const CAPPED: Carriers = deepFreeze({ names: [], opaque: false, capped: true });

const QUOTED = /^(["'`])[^]*\1$/;

/** An option member that caps the loop by turns, budget, or time: a zero, an infinite, or an empty value caps nothing */
const JAVASCRIPT_CAP =
  /^["']?(?:maxTurns|maxBudgetUsd|timeout)["']?\s{0,16}(?::\s{0,16}(?!(?:0|Infinity|null|undefined|Number\s{0,16}\.\s{0,16}POSITIVE_INFINITY)(?![\w$.]))[\w$.(-]|$)|^["']?(?:stopWhen|abortController|abortSignal|signal)["']?\s{0,16}(?::|$)/;

const JAVASCRIPT_NAME = /^[A-Za-z_$][\w$]*$/;

const JAVASCRIPT_NOTHING: ReadonlySet<string> = new Set(['undefined', 'null']);

/** A literal no call takes as its arguments object: a string, an array, or a number */
const JAVASCRIPT_NON_OBJECT = /^(?:["'`[]|-?\d)/;

const SPREAD = '...';

const OPTIONS_MEMBER = /^(["']?)options\1(?![\w$])\s{0,16}(:)?\s{0,16}/;

const PROMPT_MEMBER = /^(["']?)prompt\1(?![\w$])\s{0,16}(?::|$)/;

const TYPE_ASSERTION = /^\s{0,16}(?:as|satisfies)\s/;

/** An option keyword or dictionary entry that caps the loop by turns or budget: a zero, an infinite, or a None value caps nothing */
const PYTHON_CAP =
  /^["']?(?:max_turns|max_budget_usd)["']?\s{0,16}[=:]\s{0,16}(?!(?:None|0)(?![\w.])|math\s{0,16}\.\s{0,16}inf(?!\w)|float\s{0,16}\(\s{0,16}["']\+?[iI][nN][fF](?:[iI][nN][iI][tT][yY])?["']\s{0,16}\))[\w.(-]/;

const PYTHON_NAME = /^[A-Za-z_]\w*$/;

const PYTHON_NOTHING: ReadonlySet<string> = new Set(['None']);

/** The callees whose arguments are the options themselves */
const PYTHON_OPTIONS_BUILDERS: ReadonlySet<string> = new Set([
  'ClaudeAgentOptions',
  'dict',
]);

const UNPACKING = /^\*\*\s{0,16}/;

const KEYWORD = /^([A-Za-z_]\w*)\s{0,16}=(?!=)\s{0,16}/;

/** A keyword argument, or a dictionary entry under a quoted key */
const ENTRY_KEY =
  /^(?:([A-Za-z_]\w*)\s{0,16}=(?!=)|(["'])([A-Za-z_]\w*)\2\s{0,16}:)\s{0,16}/;

const named = (name: string, level: CarrierLevel): Carriers => ({
  names: [{ name, level }],
  opaque: false,
  capped: false,
});

const merged = (all: readonly Carriers[]): Carriers => ({
  names: all.flatMap((carriers) => carriers.names),
  opaque: all.some((carriers) => carriers.opaque),
  capped: all.some((carriers) => carriers.capped),
});

const textOf = (text: string, { from, to }: CodeSpan): string =>
  text.slice(from, to);

const spanAfter = (
  source: AgentSource,
  span: CodeSpan,
  skipped: number
): CodeSpan =>
  trimmedSpan(source.bare, span.from + skipped, span.to, span.kind);

const lastSegment = (callee: string): string =>
  (callee.split('.').at(-1) ?? '').trim();

/** The inside of the object literal a value is, past any type assertion written after it */
const objectIn = (text: string, span: CodeSpan): CodeSpan | null => {
  const inner = text[span.from] === '{' ? bracketFrom(text, span.from) : null;

  if (inner === null) return null;

  return inner.to === span.to - 1 ||
    TYPE_ASSERTION.test(text.slice(inner.to + 1, span.to))
    ? inner
    : null;
};

const isSpread = (source: AgentSource, span: CodeSpan): boolean =>
  source.bare.startsWith(SPREAD, span.from);

const javascriptMember = (
  source: AgentSource,
  span: CodeSpan,
  level: CarrierLevel
): Carriers => {
  if (isSpread(source, span))
    return javascriptValue(
      source,
      spanAfter(source, span, SPREAD.length),
      level
    );

  const member = textOf(source.code, span);

  if (level === 'options') return JAVASCRIPT_CAP.test(member) ? CAPPED : NONE;

  const key = OPTIONS_MEMBER.exec(member);

  if (key === null) return NONE;
  if (key[2] === undefined)
    return member === 'options' ? named(member, 'options') : NONE;

  return javascriptValue(
    source,
    spanAfter(source, span, key[0].length),
    'options'
  );
};

/** The names a JavaScript value passes the options through, at the level it holds them */
export const javascriptValue = (
  source: AgentSource,
  span: CodeSpan,
  level: CarrierLevel
): Carriers => {
  const value = textOf(source.bare, span);

  if (JAVASCRIPT_NOTHING.has(value) || QUOTED.test(value)) return NONE;
  if (JAVASCRIPT_NAME.test(value)) return named(value, level);

  const inner = objectIn(source.bare, span);

  if (inner === null) return OPAQUE;

  return merged(
    itemsOf(source.bare, inner).map((member) =>
      javascriptMember(source, member, level)
    )
  );
};

export const javascriptCallCarriers = (
  source: AgentSource,
  args: CodeSpan
): Carriers =>
  merged(
    itemsOf(source.bare, args).map((item) =>
      javascriptValue(source, item, 'arguments')
    )
  );

/** Whether a call's arguments can be the one object the Claude agent SDK's `query` takes, which always holds the prompt */
export const javascriptCarriesPrompt = (
  source: AgentSource,
  args: CodeSpan
): boolean => {
  const items = itemsOf(source.bare, args);

  if (items.length !== 1) return false;

  const [item] = items;
  const value = textOf(source.bare, item);

  if (JAVASCRIPT_NOTHING.has(value) || JAVASCRIPT_NON_OBJECT.test(value))
    return false;

  const inner = objectIn(source.bare, item);

  return (
    inner === null ||
    itemsOf(source.bare, inner).some(
      (member) =>
        isSpread(source, member) ||
        PROMPT_MEMBER.test(textOf(source.code, member))
    )
  );
};

const pythonEntry = (
  source: AgentSource,
  span: CodeSpan,
  level: CarrierLevel
): Carriers => {
  const item = textOf(source.bare, span);
  const unpacking = UNPACKING.exec(item);

  if (unpacking !== null)
    return pythonValue(
      source,
      spanAfter(source, span, unpacking[0].length),
      level
    );

  if (item.startsWith('*')) return OPAQUE;

  const entry = textOf(source.code, span);
  const key = ENTRY_KEY.exec(entry);

  if (key === null) return pythonValue(source, span, 'options');
  if (level === 'options') return PYTHON_CAP.test(entry) ? CAPPED : NONE;
  if ((key[1] ?? key[3]) !== 'options') return NONE;

  return pythonValue(source, spanAfter(source, span, key[0].length), 'options');
};

const pythonMapping = (
  source: AgentSource,
  span: CodeSpan,
  level: CarrierLevel
): Carriers =>
  merged(
    itemsOf(source.bare, span).map((item) => pythonEntry(source, item, level))
  );

/** The names a Python value passes the options through, at the level it holds them */
export const pythonValue = (
  source: AgentSource,
  span: CodeSpan,
  level: CarrierLevel
): Carriers => {
  const value = textOf(source.bare, span);

  if (PYTHON_NOTHING.has(value) || QUOTED.test(value)) return NONE;
  if (PYTHON_NAME.test(value)) return named(value, level);

  const inner = bracketedIn(source.bare, span);

  if (inner === null) return OPAQUE;
  if (inner.kind === 'members') return pythonMapping(source, inner, level);

  const callee = textOf(source.bare, { ...span, to: inner.from - 1 });

  return PYTHON_OPTIONS_BUILDERS.has(lastSegment(callee))
    ? pythonMapping(source, inner, level)
    : OPAQUE;
};

/** The names a Python call's arguments pass the options through, where a positional argument is the options `ClaudeSDKClient` takes first */
export const pythonCallCarriers = (
  source: AgentSource,
  args: CodeSpan
): Carriers => pythonMapping(source, args, 'arguments');

const isPositional = (source: AgentSource, span: CodeSpan): boolean => {
  const item = textOf(source.bare, span);

  if (item.startsWith('**')) return false;

  return item.startsWith('*') || !KEYWORD.test(item);
};

const passesPrompt = (source: AgentSource, span: CodeSpan): boolean => {
  const item = textOf(source.bare, span);

  return item.startsWith('**') || KEYWORD.exec(item)?.[1] === 'prompt';
};

/** Whether a call's arguments can be the keywords alone the Claude agent SDK's `query` takes, the prompt among them */
export const pythonCarriesPrompt = (
  source: AgentSource,
  args: CodeSpan
): boolean => {
  const items = itemsOf(source.bare, args);

  return (
    !items.some((item) => isPositional(source, item)) &&
    items.some((item) => passesPrompt(source, item))
  );
};
