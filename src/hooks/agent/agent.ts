import type {
  AgentCallee,
  AgentDialect,
  AgentRuntime,
  AgentSource,
  AgentVerdict,
  CallVerdict,
  CapReach,
  Carrier,
  Carriers,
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
import { bracketFrom, nextCodeChar, readAgentSource } from './source.js';

const MAX_HOPS = 4;

const BODY = '{';

/** A cap any carrier brings settles a call, and proof of none needs every value of each name read whole and never changed in place */
const capResolver = (
  dialect: AgentDialect,
  source: AgentSource
): ((carriers: Carriers) => CapReach) => {
  const settled = new Map<string, CapReach>();

  const reachOf = (carriers: Carriers, hops: number): CapReach => {
    if (carriers.capped) return 'safe';

    const reaches = carriers.names.map((carrier) => nameReach(carrier, hops));

    if (reaches.includes('safe')) return 'safe';

    return !carriers.opaque && reaches.every((reach) => reach === 'uncapped')
      ? 'uncapped'
      : 'undetermined';
  };

  const valuesReach = (carrier: Carrier, hops: number): CapReach => {
    const values = source.declarations.get(carrier.name);

    if (hops === 0 || values === undefined) return 'undetermined';

    const reaches = values.map((value) =>
      reachOf(dialect.valueCarriers(source, value, carrier.level), hops - 1)
    );

    if (reaches.every((reach) => reach === 'safe')) return 'safe';

    return reaches.every((reach) => reach === 'uncapped') &&
      !source.written.has(carrier.name)
      ? 'uncapped'
      : 'undetermined';
  };

  const nameReach = (carrier: Carrier, hops: number): CapReach => {
    const key = `${hops}:${carrier.level}:${carrier.name}`;
    const known = settled.get(key);

    if (known !== undefined) return known;

    const reach = valuesReach(carrier, hops);

    settled.set(key, reach);

    return reach;
  };

  return (carriers) => reachOf(carriers, MAX_HOPS);
};

/** Never a method the file defines, nor a call whose arguments cannot hold the prompt the runtime requires */
const isRuntimeCall = (
  dialect: AgentDialect,
  source: AgentSource,
  callee: AgentCallee,
  span: CodeSpan
): boolean =>
  nextCodeChar(source.bare, span.to + 1) !== BODY &&
  (!callee.takesPrompt || dialect.carriesPrompt(source, span));

const callJudge = (dialect: AgentDialect, source: AgentSource) => {
  const bounded = dialect.timeBoundsOf(source.bare);
  const reach = capResolver(dialect, source);

  return (callee: AgentCallee): CallVerdict[] =>
    [...source.bare.matchAll(callee.pattern)].flatMap((call): CallVerdict[] => {
      const span = bracketFrom(source.bare, call.index + call[0].length - 1);

      if (span !== null && !isRuntimeCall(dialect, source, callee, span))
        return [];
      if (bounded(call.index)) return ['safe'];
      if (span === null) return ['unreadable'];

      return [reach(dialect.callCarriers(source, span))];
    });
};

const runtimeVerdicts = (
  runtimes: readonly AgentRuntime[],
  dialect: AgentDialect,
  content: string,
  language: LanguageId
): RuntimeVerdicts[] => {
  if (runtimes.length === 0) return [];

  const judge = callJudge(dialect, readAgentSource(content, language, dialect));

  return runtimes.map((runtime) => ({
    runtime,
    verdicts: runtime.callees.flatMap((callee) => judge(callee)),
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
  const fired = firedRules(content, uncappedRulesOf(language), language);
  const unreported = all.filter(
    ({ runtime }) =>
      runtime.reportedBy === null || !fired.includes(runtime.reportedBy)
  );

  return {
    findings: [
      ...fired,
      ...detailsWhere(unreported, 'uncapped', (runtime) => runtime.uncapped),
    ],
    review: [
      ...detailsWhere(all, 'undetermined', (runtime) => runtime.undetermined),
      ...detailsWhere(all, 'unreadable', (runtime) => runtime.unreadable),
    ],
    advisory: [],
  };
};

export const analyze = forDetectedLanguage(analyzeFor);

const strongest = (verdicts: readonly CallVerdict[]): AgentVerdict => {
  if (verdicts.includes('uncapped')) return 'uncapped';

  return verdicts.includes('undetermined') || verdicts.includes('unreadable')
    ? 'undetermined'
    : 'safe';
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
