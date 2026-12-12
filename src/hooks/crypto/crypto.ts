import type { CryptoVerdict } from '../../types/hooks/crypto.js';
import type { FileAnalysis, LanguageId } from '../../types/scan.js';
import {
  codeLines,
  firedNearRules,
  firedRules,
  firedWindowRules,
} from '../../core/scan/lines.js';
import { forDetectedLanguage } from '../../core/scan/scope.js';
import {
  cryptoMarkerOf,
  insecurePrngOf,
  rsaPkcs1NearRulesOf,
  rsaPkcs1RulesOf,
  rsaPkcs1WindowRulesOf,
  textbookRsaNearRulesOf,
  timingRulesOf,
  weakCipherRulesOf,
  weakDigestRulesOf,
} from './patterns.js';

const SECURITY_CONTEXT =
  /\b(?:token|secret|password|nonce|salt|session(?!\sstorage\b)|csrf|auth|credential|api[\s_-]?key|private[\s_-]?key|otp|reset\s(?:code|link|url|key)|iv)\b/i;

const CAMEL_JOINT = /([a-z\d])([A-Z])/g;

const ACRONYM_JOINT = /([A-Z])([A-Z][a-z])/g;

const SNAKE_JOINT = /_/g;

const LITERAL_COMPARISON =
  /[!=]==?\s{0,16}(?:(?:null|undefined|none|nil|nullptr|true|false|void\s0|\d+)\b|'[^'\n]{0,80}'|"[^"\n]{0,80}")(?!\s{0,16}[+.%(\[])|(?<![+.%]\s{0,16})(?:\b(?:null|undefined|none|nil|nullptr|true|false|void\s0)\b|'[^'\n]{0,80}'|"[^"\n]{0,80}")\s{0,16}[!=]==?|\.(?:equals|contentEquals|equalsIgnoreCase)\s{0,16}\(\s{0,16}(?:'[^'\n]{0,80}'|"[^"\n]{0,80}")\s{0,16}\)/gi;

const IDENTIFIER = /[A-Za-z_]\w{0,127}/g;

const COMPARED_FRAGMENT = /digest|mac|tag|signature/i;

const COMPARED_NAMES = new Set([
  'hmac',
  'hexdigest',
  'digest',
  'mac',
  'tag',
  'signature',
]);

const NAME_DESCRIPTORS = new Set([
  'name',
  'algorithm',
  'alg',
  'method',
  'version',
  'type',
  'address',
  'os',
]);

const TAG_QUALIFIERS = new Set(['auth', 'mac', 'hmac', 'gcm', 'aead', 'cmac']);

const PRNG_DETAIL =
  'insecure PRNG in a security context: use a cryptographically secure generator (secrets / SecureRandom / crypto rand)';

const wordsOf = (code: string): string =>
  code
    .replace(CAMEL_JOINT, '$1 $2')
    .replace(ACRONYM_JOINT, '$1 $2')
    .replace(SNAKE_JOINT, ' ');

const withoutLiteralComparisons = (content: string): string =>
  content.replace(LITERAL_COMPARISON, ' ');

const segmentsOf = (identifier: string): string[] =>
  wordsOf(identifier)
    .toLowerCase()
    .split(' ')
    .filter((segment) => segment !== '');

const isComparedSegment = (
  segment: string,
  segments: readonly string[]
): boolean => {
  if (!COMPARED_NAMES.has(segment)) return false;
  if (segment !== 'tag' || segments.length === 1) return true;

  return segments.some((other) => TAG_QUALIFIERS.has(other));
};

const comparedNameOf = (identifier: string): string => {
  if (!COMPARED_FRAGMENT.test(identifier)) return identifier;

  const segments = segmentsOf(identifier);
  const at = segments.findIndex((segment) =>
    isComparedSegment(segment, segments)
  );

  if (at === -1) return identifier;
  if (segments.slice(at + 1).some((segment) => NAME_DESCRIPTORS.has(segment)))
    return segments[segments.length - 1];

  return segments[at];
};

const withComparedNamesCollapsed = (content: string): string =>
  content.replace(IDENTIFIER, comparedNameOf);

const weakDetails = (language: LanguageId, content: string): string[] => [
  ...firedRules(content, weakCipherRulesOf(language), language),
  ...firedNearRules(content, textbookRsaNearRulesOf(language), language),
];

const prngInSecurityContext = (
  language: LanguageId,
  content: string,
  prng: RegExp
): boolean => {
  const lines = codeLines(content, language);

  return lines.some((line, index) => {
    if (!prng.test(line)) return false;

    const window = lines.slice(Math.max(0, index - 3), index + 4).join('\n');

    return SECURITY_CONTEXT.test(wordsOf(window));
  });
};

const reviewDetails = (language: LanguageId, content: string): string[] => {
  const prng = insecurePrngOf(language);
  const randomness =
    prng !== null && prngInSecurityContext(language, content, prng)
      ? [PRNG_DETAIL]
      : [];

  return [
    ...firedRules(content, weakDigestRulesOf(language), language),
    ...firedRules(
      withComparedNamesCollapsed(withoutLiteralComparisons(content)),
      timingRulesOf(language),
      language
    ),
    ...firedRules(content, rsaPkcs1RulesOf(language), language),
    ...firedNearRules(content, rsaPkcs1NearRulesOf(language), language),
    ...firedWindowRules(content, rsaPkcs1WindowRulesOf(language), language),
    ...randomness,
  ];
};

export const analyzeFor = (
  language: LanguageId,
  content: string
): FileAnalysis => ({
  findings: weakDetails(language, content),
  review: reviewDetails(language, content),
  advisory: [],
});

export const analyze = forDetectedLanguage(analyzeFor);

export const classify = (
  snippet: string,
  language: LanguageId
): CryptoVerdict => {
  if (weakDetails(language, snippet).length > 0) return 'weak';
  if (reviewDetails(language, snippet).length > 0) return 'review';

  const marker = cryptoMarkerOf(language);

  return marker !== null && marker.test(snippet) ? 'safe' : 'invalid';
};
