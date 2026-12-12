import type {
  AutomatonJob,
  GrowthReport,
  MatchScope,
  ParsedPattern,
  RankedReason,
  RegexAssessment,
  RegexNode,
  RegexSafetyOptions,
  RegexVerdict,
} from '../../types/hooks/regex.js';
import { deepFreeze } from '../../core/collections.js';
import { compilePattern } from '../../core/dynamic-regex.js';
import { amplifies } from './amplification/amplification.js';
import { createMeter, isCapReached } from './budget.js';
import { analyzeJob, grows, outgrows } from './growth/growth.js';
import { backreferenceCases } from './syntax/backreferences.js';
import { foldLookaheads } from './syntax/narrowing.js';
import { parsePattern } from './syntax/syntax.js';
import { repeatsUnbounded } from './syntax/tree.js';

const DEFAULT_REPETITION_LIMIT = 25;

const AMPLIFICATION_LIMIT = 200;

const WORK_CAP = 18_000_000;

const CAPPED: RegexAssessment = deepFreeze({
  verdict: 'undetermined',
  reason: 'work cap reached',
  scope: null,
});

const AMPLIFIED: RankedReason = {
  reason: `amplification score above ${AMPLIFICATION_LIMIT}`,
  rank: 1,
  scope: 'search',
};

const PCRE_NAMED_GROUP = /(?<!\\)\(\?P</g;

const PCRE_NAMED_REFERENCE = /(?<!\\)\(\?P=(\w{1,64})\)/g;

const LEADING_INLINE_FLAGS = /^\(\?([aimsuL]{1,6})\)/;

const JAVASCRIPT_INLINE_FLAGS: ReadonlySet<string> = new Set(['i', 'm', 's']);

const STRING_START = /^\\A/;

const STRING_END = /(?<!\\)\\[zZ]$/;

/** Python and PCRE spell a named group `(?P<name>…)` and set flags inline at the start (`(?i)`), which JavaScript rejects. Python's `a`, `u`, and `L` only choose which characters `\w` and its kin match. The same pattern in JavaScript's spelling, or null when nothing changes */
const ecmaScriptSpelling = (
  source: string,
  flags: string
): { source: string; flags: string } | null => {
  const named = source
    .replace(PCRE_NAMED_GROUP, '(?<')
    .replace(PCRE_NAMED_REFERENCE, '\\k<$1>');
  const inline = LEADING_INLINE_FLAGS.exec(named);
  const spelled = inline === null ? named : named.slice(inline[0].length);
  const inlineFlags = [...(inline?.[1] ?? '')].filter((flag) =>
    JAVASCRIPT_INLINE_FLAGS.has(flag)
  );
  const merged = [...new Set([...flags, ...inlineFlags])].join('');

  return spelled === source ? null : { source: spelled, flags: merged };
};

/** Every engine but JavaScript's anchors the whole string with `\A` and `\z` or `\Z`, which JavaScript reads as the letters A and z */
const stringAnchored = (source: string, flags: string): string =>
  flags.includes('m')
    ? source
    : source.replace(STRING_START, '^').replace(STRING_END, '$');

const isValid = (source: string, flags: string): boolean => {
  try {
    compilePattern(source, flags);
    return true;
  } catch {
    return false;
  }
};

const parseWithinCap = (
  source: string,
  flags: string
): ParsedPattern | null => {
  try {
    return parsePattern(source, flags);
  } catch (error) {
    if (isCapReached(error)) return null;

    throw error;
  }
};

const growthReason = (growth: GrowthReport, scope: MatchScope): RankedReason =>
  growth.exponential
    ? { reason: 'exponential', rank: Infinity, scope }
    : {
        reason: `polynomial of degree ${growth.degree}`,
        rank: growth.degree,
        scope,
      };

const stronger = (
  current: RankedReason | null,
  candidate: RankedReason | null
): RankedReason | null =>
  candidate !== null && (current === null || candidate.rank > current.rank)
    ? candidate
    : current;

/** Names the worst growth of a tree, the search winning a tie, or its amplification when neither scope grows */
const treeReason = (
  root: RegexNode,
  parsed: ParsedPattern,
  captures: ReadonlyMap<number, RegexNode>
): RankedReason | null => {
  const meter = createMeter(WORK_CAP);

  const job = (scope: MatchScope): AutomatonJob => ({
    root,
    captures,
    direction: 'forward',
    flags: parsed.flags,
    scope,
    meter,
  });

  if (repeatsUnbounded(root, captures)) {
    const search = analyzeJob(job('search'));

    if (search.exponential) return growthReason(search, 'search');

    const whole = analyzeJob(job('whole match'));
    const [growth, scope]: [GrowthReport, MatchScope] = outgrows(whole, search)
      ? [whole, 'whole match']
      : [search, 'search'];

    if (grows(growth)) return growthReason(growth, scope);
  }

  return amplifies(job('search'), AMPLIFICATION_LIMIT) ? AMPLIFIED : null;
};

const foldedCaptures = (
  parsed: ParsedPattern
): ReadonlyMap<number, RegexNode> =>
  new Map(
    [...parsed.captures].map(([index, body]) => [index, foldLookaheads(body)])
  );

/** Judges a regex in both matching scopes and names the strongest reason it is ReDoS-prone, if any */
export const assess = (
  written: string,
  options: RegexSafetyOptions = Object.create(null)
): RegexAssessment => {
  const writtenFlags = options.flags ?? '';
  const anchored = stringAnchored(written, writtenFlags);
  const spelling = isValid(anchored, writtenFlags)
    ? null
    : ecmaScriptSpelling(anchored, writtenFlags);
  const source = spelling?.source ?? anchored;
  const flags = spelling?.flags ?? writtenFlags;

  if (!isValid(source, flags)) return { verdict: 'invalid regex' };

  const parsed = parseWithinCap(source, flags);

  if (parsed === null) return CAPPED;

  const repetitionLimit = options.repetitionLimit ?? DEFAULT_REPETITION_LIMIT;
  const captures = foldedCaptures(parsed);
  let reason: RankedReason | null =
    parsed.quantifiers > repetitionLimit
      ? {
          reason: `more than ${repetitionLimit} quantifiers`,
          rank: 0,
          scope: null,
        }
      : null;
  let capped = false;

  for (const root of backreferenceCases(parsed).map(foldLookaheads)) {
    try {
      reason = stronger(reason, treeReason(root, parsed, captures));
    } catch (error) {
      if (!isCapReached(error)) throw error;

      capped = true;
    }

    if (reason?.rank === Infinity && reason.scope === 'search') break;
  }

  if (reason !== null)
    return { verdict: 'unsafe', reason: reason.reason, scope: reason.scope };

  return capped ? CAPPED : { verdict: 'safe' };
};

/** Classifies a regex as `safe`, ReDoS-prone `unsafe`, `undetermined`, or `invalid regex` */
export const check = (
  source: string,
  options?: RegexSafetyOptions
): RegexVerdict => assess(source, options).verdict;
