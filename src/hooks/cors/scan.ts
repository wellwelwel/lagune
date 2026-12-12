import type { SourceGates } from '../../types/hooks/regex.js';
import type { FileAnalysis, LanguageId } from '../../types/scan.js';
import { forDetectedLanguage } from '../../core/scan/scope.js';
import { extractSources } from '../regex/extract.js';
import { hasScheme, originPatternFlaws, readsAsOriginPattern } from './url.js';

const ORIGIN_GATES: SourceGates = {
  proven: hasScheme,
  quoted: readsAsOriginPattern,
  dropsLinear: false,
};

const bypassable = (content: string, language: LanguageId): string[] =>
  extractSources(content, language, ORIGIN_GATES)
    .flatMap((source) => {
      const flaws = originPatternFlaws(source);

      return flaws.length === 0 ? [] : [`${source} (${flaws.join(', ')})`];
    })
    .toSorted((left, right) => left.localeCompare(right));

export const analyze = forDetectedLanguage(
  (language, content): FileAnalysis => ({
    findings: [],
    review: bypassable(content, language),
    advisory: [],
  })
);
