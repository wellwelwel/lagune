import type {
  InfraKind,
  InfraReading,
  InfraVerdict,
} from '../../types/hooks/infra.js';
import type { FileAnalysis, RuleSeverity } from '../../types/scan.js';
import { analysisBySeverity } from '../../core/scan/driver.js';
import { infraKindOf } from './kind.js';
import { JUDGES, RULES } from './rules.js';

const SEVERITY_ORDER: readonly RuleSeverity[] = [
  'finding',
  'review',
  'advisory',
];

const readingOf = (content: string, kind: InfraKind): InfraReading => ({
  content,
  judged: new Set(JUDGES[kind](content)),
});

export const analyze = (content: string, kind: InfraKind): FileAnalysis => {
  const reading = readingOf(content, kind);

  return analysisBySeverity(RULES[kind].filter((rule) => rule.test(reading)));
};

export const analyzeInfra = (file: string, content: string): FileAnalysis => {
  const kind = infraKindOf(file);

  return kind === null
    ? { findings: [], review: [], advisory: [] }
    : analyze(content, kind);
};

export const classify = (snippet: string, kind: InfraKind): InfraVerdict => {
  const reading = readingOf(snippet, kind);

  for (const severity of SEVERITY_ORDER) {
    const rule = RULES[kind].find(
      (candidate) => candidate.severity === severity && candidate.test(reading)
    );

    if (rule !== undefined) return rule.tag;
  }

  return 'safe';
};
