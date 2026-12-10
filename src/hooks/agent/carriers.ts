import type {
  AgentSource,
  Carriers,
  CodeSpan,
} from '../../types/hooks/agent.js';
import { deepFreeze } from '../../core/collections.js';
import { bracketedIn, itemsOf, trimmedSpan } from './source.js';

const NONE: Carriers = deepFreeze({ names: [], opaque: false });

const OPAQUE: Carriers = deepFreeze({ names: [], opaque: true });

const QUOTED = /^(["'`])[^]*\1$/;

const JAVASCRIPT_NAME = /^[A-Za-z_$][\w$]*$/;

const JAVASCRIPT_NOTHING: ReadonlySet<string> = new Set(['undefined', 'null']);

const SPREAD = '...';

const OPTIONS_MEMBER = /^(["']?)options\1(?![\w$])\s{0,16}(:)?\s{0,16}/;

const PYTHON_NAME = /^[A-Za-z_]\w*$/;

const PYTHON_NOTHING: ReadonlySet<string> = new Set(['None']);

/** The callees whose arguments are the options themselves */
const PYTHON_OPTIONS_BUILDERS: ReadonlySet<string> = new Set([
  'ClaudeAgentOptions',
  'dict',
]);

const UNPACKING = /^\*\*\s{0,16}/;

const KEYWORD = /^([A-Za-z_]\w*)\s{0,16}=(?!=)\s{0,16}/;

const named = (name: string): Carriers => ({ names: [name], opaque: false });

const merged = (all: readonly Carriers[]): Carriers => ({
  names: all.flatMap((carriers) => carriers.names),
  opaque: all.some((carriers) => carriers.opaque),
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

const javascriptValue = (source: AgentSource, span: CodeSpan): Carriers => {
  const value = textOf(source.bare, span);

  if (JAVASCRIPT_NOTHING.has(value) || QUOTED.test(value)) return NONE;
  if (JAVASCRIPT_NAME.test(value)) return named(value);

  const inner = bracketedIn(source.bare, span);

  return inner?.kind === 'members' ? javascriptCarriers(source, inner) : OPAQUE;
};

const javascriptMember = (source: AgentSource, span: CodeSpan): Carriers => {
  if (source.bare.startsWith(SPREAD, span.from))
    return javascriptValue(source, spanAfter(source, span, SPREAD.length));

  const member = textOf(source.code, span);
  const key = OPTIONS_MEMBER.exec(member);

  if (key === null) return NONE;
  if (key[2] === undefined) return member === 'options' ? named(member) : NONE;

  return javascriptValue(source, spanAfter(source, span, key[0].length));
};

/** The names an argument list or an object literal passes the options through, in JavaScript */
export const javascriptCarriers = (
  source: AgentSource,
  span: CodeSpan
): Carriers =>
  merged(
    itemsOf(source.bare, span).map((item) =>
      span.kind === 'members'
        ? javascriptMember(source, item)
        : javascriptValue(source, item)
    )
  );

const pythonValue = (source: AgentSource, span: CodeSpan): Carriers => {
  const value = textOf(source.bare, span);

  if (PYTHON_NOTHING.has(value) || QUOTED.test(value)) return NONE;
  if (PYTHON_NAME.test(value)) return named(value);

  const inner = bracketedIn(source.bare, span);

  if (inner === null) return OPAQUE;
  if (inner.kind === 'members') return pythonCarriers(source, inner);

  const callee = textOf(source.bare, { ...span, to: inner.from - 1 });

  return PYTHON_OPTIONS_BUILDERS.has(lastSegment(callee))
    ? pythonCarriers(source, inner)
    : OPAQUE;
};

const pythonItem = (source: AgentSource, span: CodeSpan): Carriers => {
  const item = textOf(source.bare, span);
  const unpacking = UNPACKING.exec(item);

  if (unpacking !== null)
    return pythonValue(source, spanAfter(source, span, unpacking[0].length));

  if (item.startsWith('*')) return OPAQUE;

  const keyword = KEYWORD.exec(item);

  if (keyword === null) return pythonValue(source, span);
  if (keyword[1] !== 'options') return NONE;

  return pythonValue(source, spanAfter(source, span, keyword[0].length));
};

/** The names an argument list or a dictionary passes the options through, in Python */
export const pythonCarriers = (source: AgentSource, span: CodeSpan): Carriers =>
  merged(itemsOf(source.bare, span).map((item) => pythonItem(source, item)));
