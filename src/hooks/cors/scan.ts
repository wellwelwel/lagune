import type {
  BoundCandidate,
  CallMatching,
  SourceGates,
} from '../../types/hooks/regex.js';
import type { FileAnalysis, LanguageId } from '../../types/scan.js';
import { forDetectedLanguage } from '../../core/scan/scope.js';
import { isNamed } from '../regex/evidence.js';
import { extractPatterns } from '../regex/extract.js';
import { readSource } from '../regex/source.js';
import { regexUsage } from '../regex/usage.js';
import { hasScheme, originPatternFlaws, readsAsOriginPattern } from './url.js';

const ORIGIN_GATES: SourceGates = {
  proven: hasScheme,
  quoted: hasScheme,
  dropsLinear: false,
};

const compilesAsOrigin =
  (reaching: ReadonlySet<string>) =>
  (candidate: BoundCandidate): boolean =>
    readsAsOriginPattern(candidate.source) ||
    isNamed(candidate, (name) => reaching.has(name));

const leadOf = (
  source: string,
  matching: CallMatching | undefined
): string[] => {
  if (matching === 'none') return [];

  const flaws = originPatternFlaws(source, matching === 'whole');

  return flaws.length === 0 ? [] : [`${source} (${flaws.join(', ')})`];
};

const bypassable = (content: string, language: LanguageId): string[] => {
  const reading = readSource(content, language);
  const reaching = new Set(regexUsage(reading).reaching);
  const { proven, bound, matching } = extractPatterns(reading, ORIGIN_GATES);
  const quoted = new Set(
    bound.filter(compilesAsOrigin(reaching)).map(({ source }) => source)
  );
  const compiled = proven.map(({ source }) => source);
  const callMatchingOf = (source: string): CallMatching | undefined =>
    quoted.has(source) ? undefined : matching.get(source);

  return [...new Set([...compiled, ...quoted])]
    .flatMap((source) => leadOf(source, callMatchingOf(source)))
    .toSorted((left, right) => left.localeCompare(right));
};

export const analyze = forDetectedLanguage(
  (language, content): FileAnalysis => ({
    findings: [],
    review: bypassable(content, language),
    advisory: [],
  })
);
