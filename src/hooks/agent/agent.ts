import type {
  AgentDialect,
  AgentRuntime,
  AgentSource,
  AgentVerdict,
  CallVerdict,
  CodeSpan,
  RuntimeVerdicts,
} from '../../types/hooks/agent.js';
import type { FileAnalysis, LanguageId } from '../../types/scan.js';
import { firedRules } from '../../core/scan/lines.js';
import { EMPTY_ANALYSIS, forDetectedLanguage } from '../../core/scan/scope.js';
import {
  cappedByDefaultOf,
  dialectOf,
  runtimesOf,
  sdkImportOf,
  uncappedRulesOf,
} from './patterns.js';
import { bracketFrom, readAgentSource } from './source.js';

const MAX_HOPS = 4;

const hasCap = (
  dialect: AgentDialect,
  source: AgentSource,
  span: CodeSpan
): boolean => dialect.cap.test(source.code.slice(span.from, span.to));

/** Whether a cap sits where the file declares one of the names, or a name those declarations pass the options on through */
const capReached = (
  dialect: AgentDialect,
  source: AgentSource,
  names: readonly string[],
  seen: ReadonlySet<string>,
  hops: number
): boolean => {
  const fresh = names.filter((name) => !seen.has(name));

  if (hops === 0 || fresh.length === 0) return false;

  const spans = fresh.flatMap((name) => source.declarations.get(name) ?? []);

  if (spans.some((span) => hasCap(dialect, source, span))) return true;

  return capReached(
    dialect,
    source,
    spans.flatMap((span) => dialect.carriersOf(source, span).names),
    new Set([...seen, ...fresh]),
    hops - 1
  );
};

/** A call proves its loop unbounded only when every option it takes is written in its own arguments */
const callVerdict = (
  dialect: AgentDialect,
  source: AgentSource,
  span: CodeSpan | null
): CallVerdict => {
  if (span === null) return 'undetermined';
  if (hasCap(dialect, source, span)) return 'safe';

  const { names, opaque } = dialect.carriersOf(source, span);

  if (names.length === 0 && !opaque) return 'uncapped';

  return capReached(dialect, source, names, new Set(), MAX_HOPS)
    ? 'safe'
    : 'undetermined';
};

const callVerdicts = (
  runtime: AgentRuntime,
  dialect: AgentDialect,
  source: AgentSource
): CallVerdict[] =>
  [...source.bare.matchAll(runtime.calls)].map((call) =>
    callVerdict(
      dialect,
      source,
      bracketFrom(source.bare, call.index + call[0].length - 1)
    )
  );

const runtimeVerdicts = (
  runtimes: readonly AgentRuntime[],
  dialect: AgentDialect,
  content: string,
  language: LanguageId
): RuntimeVerdicts[] => {
  if (runtimes.length === 0) return [];

  const source = readAgentSource(content, language, dialect);

  return runtimes.map((runtime) => ({
    runtime,
    verdicts: callVerdicts(runtime, dialect, source),
  }));
};

const detailsWhere = (
  all: readonly RuntimeVerdicts[],
  verdict: CallVerdict,
  detailOf: (runtime: AgentRuntime) => string
): string[] =>
  all
    .filter(({ verdicts }) => verdicts.includes(verdict))
    .map(({ runtime }) => detailOf(runtime));

export const analyzeFor = (
  language: LanguageId,
  content: string
): FileAnalysis => {
  const sdk = sdkImportOf(language);
  const dialect = dialectOf(language);

  if (sdk === null || dialect === null || !sdk.test(content))
    return EMPTY_ANALYSIS;

  const runtimes = runtimesOf(language).filter((runtime) =>
    runtime.imports.test(content)
  );
  const all = runtimeVerdicts(runtimes, dialect, content, language);

  return {
    findings: [
      ...firedRules(content, uncappedRulesOf(language), language),
      ...detailsWhere(all, 'uncapped', (runtime) => runtime.uncapped),
    ],
    review: detailsWhere(
      all,
      'undetermined',
      (runtime) => runtime.undetermined
    ),
    advisory: [],
  };
};

export const analyze = forDetectedLanguage(analyzeFor);

const strongest = (verdicts: readonly CallVerdict[]): CallVerdict => {
  if (verdicts.includes('uncapped')) return 'uncapped';

  return verdicts.includes('undetermined') ? 'undetermined' : 'safe';
};

export const classify = (
  snippet: string,
  language: LanguageId
): AgentVerdict => {
  if (uncappedRulesOf(language).some((rule) => rule.regex.test(snippet)))
    return 'uncapped';

  const dialect = dialectOf(language);
  const verdicts =
    dialect === null
      ? []
      : runtimeVerdicts(
          runtimesOf(language),
          dialect,
          snippet,
          language
        ).flatMap((runtime) => runtime.verdicts);

  if (verdicts.length > 0) return strongest(verdicts);

  return cappedByDefaultOf(language)?.test(snippet) === true
    ? 'safe'
    : 'invalid';
};
