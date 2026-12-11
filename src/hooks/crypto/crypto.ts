import type { CryptoVerdict } from '../../types/hooks/crypto.js';
import type { FileAnalysis, LanguageId } from '../../types/scan.js';
import {
  codeLines,
  firedNearRules,
  firedRules,
} from '../../core/scan/lines.js';
import { forDetectedLanguage } from '../../core/scan/scope.js';
import {
  cryptoMarkerOf,
  insecurePrngOf,
  rsaPkcs1NearRulesOf,
  rsaPkcs1RulesOf,
  timingRulesOf,
  weakCipherRulesOf,
  weakDigestRulesOf,
} from './patterns.js';

const SECURITY_CONTEXT =
  /\b(?:token|secret|password|nonce|salt|session|csrf|auth|credential|api[\s_-]?key|private[\s_-]?key|otp|reset|iv)\b/i;

const CAMEL_JOINT = /([a-z\d])([A-Z])/g;

const ACRONYM_JOINT = /([A-Z])([A-Z][a-z])/g;

const SNAKE_JOINT = /_/g;

const LITERAL_COMPARISON =
  /[!=]==?\s{0,16}(?:(?:null|undefined|none|nil|nullptr|true|false|\d+)\b|'[^'\n]{0,80}'|"[^"\n]{0,80}")|(?:\b(?:null|undefined|none|nil|nullptr|true|false)\b|'[^'\n]{0,80}'|"[^"\n]{0,80}")\s{0,16}[!=]==?/gi;

const COMPARED_NAME_INSIDE_CAMEL =
  /([a-z\d])(Hmac|HMAC|Hexdigest|Digest|Mac|MAC|Tag|Signature)(?![a-z])/g;

const COMPARED_NAME_BEFORE_CAMEL =
  /\b(hmac|hexdigest|digest|mac|tag|signature)(?=[A-Z])/g;

const COMPARED_NAME_AFTER_SNAKE =
  /_(?=(?:hmac|hexdigest|digest|mac|tag|signature)(?![a-z\d]))/gi;

const COMPARED_NAME_BEFORE_SNAKE =
  /\b(hmac|hexdigest|digest|mac|tag|signature)_/gi;

const PRNG_DETAIL =
  'insecure PRNG in a security context: use a cryptographically secure generator (secrets / SecureRandom / crypto rand)';

const wordsOf = (code: string): string =>
  code
    .replace(CAMEL_JOINT, '$1 $2')
    .replace(ACRONYM_JOINT, '$1 $2')
    .replace(SNAKE_JOINT, ' ');

const withoutLiteralComparisons = (content: string): string =>
  content.replace(LITERAL_COMPARISON, ' ');

const comparedNamesApart = (content: string): string =>
  content
    .replace(COMPARED_NAME_INSIDE_CAMEL, '$1 $2')
    .replace(COMPARED_NAME_BEFORE_CAMEL, '$1 ')
    .replace(COMPARED_NAME_AFTER_SNAKE, ' ')
    .replace(COMPARED_NAME_BEFORE_SNAKE, '$1 ');

const weakDetails = (language: LanguageId, content: string): string[] =>
  firedRules(content, weakCipherRulesOf(language), language);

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
      comparedNamesApart(withoutLiteralComparisons(content)),
      timingRulesOf(language),
      language
    ),
    ...firedRules(content, rsaPkcs1RulesOf(language), language),
    ...firedNearRules(content, rsaPkcs1NearRulesOf(language), language),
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
