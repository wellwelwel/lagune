import type { CheckerSettings } from '../../types/checkers.js';
import type { GitIgnores } from '../../types/git.js';
import type {
  CrateFinder,
  ExtractedFile,
  ExtractedPatterns,
  ReachingFile,
  RegexAssessment,
  RegexCandidate,
  RegexFinding,
  RegexScanResult,
  RubyVersion,
  TieredFile,
} from '../../types/hooks/regex.js';
import type { LanguageId } from '../../types/scan.js';
import { lstat, readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { checkerSettings } from '../../core/checkers.js';
import { existingWithin } from '../../core/fs-actions.js';
import { gitIgnoresOf } from '../../core/git/repository.js';
import { SOURCE_FILTER } from '../../core/scan/filters.js';
import { languageOf } from '../../core/scan/language.js';
import { skippedCounts, walkTargetsWith } from '../../core/scan/walk.js';
import {
  engineOf,
  isLinearByDefault,
  rubyVersionOf,
  runsMemoized,
} from './engine.js';
import {
  familyOf,
  reachingNames,
  tiersOf,
  unprovenFamilies,
} from './evidence.js';
import { extractPatterns, readingKey } from './extract.js';
import { assessReadings } from './pool.js';
import { readSource } from './source.js';
import { regexUsage } from './usage.js';

const CRATE_MANIFEST = 'Cargo.toml';

const RUBY_VERSION_FILE = '.ruby-version';

const GEMFILE = 'Gemfile';

const readText = async (root: string, file: string): Promise<string | null> => {
  try {
    return await readFile(join(root, file), 'utf8');
  } catch {
    return null;
  }
};

const holdsManifest = async (
  root: string,
  directory: string
): Promise<boolean> => {
  try {
    await lstat(join(root, directory, CRATE_MANIFEST));
    return true;
  } catch {
    return false;
  }
};

/** Finds the crate a directory belongs to, climbing no higher than the project root */
const crateFinder = (root: string): CrateFinder => {
  const crates = new Map<string, Promise<string>>();

  const crateOf = (directory: string): Promise<string> => {
    const known = crates.get(directory);

    if (known !== undefined) return known;

    const found = holdsManifest(root, directory).then((holds) =>
      holds || directory === '.' ? directory : crateOf(dirname(directory))
    );

    crates.set(directory, found);

    return found;
  };

  return crateOf;
};

/** The directory of the unit whose files share their declarations, which a backtracking import in any of them reaches: a Go package or a Rust crate */
const unitOf = async (
  file: string,
  language: LanguageId,
  crateOf: CrateFinder
): Promise<string | null> => {
  if (language === 'go') return dirname(file);
  if (language === 'rust') return crateOf(dirname(file));

  return null;
};

const unitKey = (language: LanguageId, unit: string): string =>
  `${language}:${unit}`;

const readPinned = async (root: string, name: string): Promise<string> => {
  const real = await existingWithin(root, join(root, name));

  if (real === undefined) return '';

  try {
    return await readFile(real, 'utf8');
  } catch {
    return '';
  }
};

const rubyVersion = async (root: string): Promise<RubyVersion | null> =>
  rubyVersionOf(
    await readPinned(root, RUBY_VERSION_FILE),
    await readPinned(root, GEMFILE)
  );

/** Leaves out what no backtracking engine runs: Go's regex calls, which are all `regexp`, and what Ruby matches by memoization */
const backtrackingPatterns = (
  patterns: ExtractedPatterns,
  language: LanguageId,
  ruby: RubyVersion | null
): ExtractedPatterns => {
  if (language === 'go') return { ...patterns, proven: [] };
  if (language !== 'ruby' || ruby === null) return patterns;

  const backtracks = ({ source }: RegexCandidate): boolean =>
    !runsMemoized(ruby, source);

  return {
    ...patterns,
    proven: patterns.proven.filter(backtracks),
    bound: patterns.bound.filter(backtracks),
  };
};

const extractFile = async (
  root: string,
  file: string,
  crateOf: CrateFinder,
  ruby: RubyVersion | null
): Promise<ExtractedFile | null> => {
  const language = languageOf(file);

  if (language === null) return null;

  const text = await readText(root, file);

  if (text === null) return null;

  const source = readSource(text, language);

  return {
    file,
    language,
    engine: engineOf(language, source.code),
    unit: await unitOf(file, language, crateOf),
    ...backtrackingPatterns(extractPatterns(source), language, ruby),
    ...regexUsage(source),
  };
};

const backtrackingUnitOf = async (
  root: string,
  file: string,
  pending: ReadonlyMap<string, string>,
  crateOf: CrateFinder
): Promise<string | null> => {
  const language = languageOf(file);

  if (language === null || !isLinearByDefault(language)) return null;

  const unit = await unitOf(file, language, crateOf);
  const key = unit === null ? '' : unitKey(language, unit);

  if (!pending.has(key)) return null;

  const text = await readText(root, file);

  return text !== null &&
    engineOf(language, readSource(text, language).code) === 'backtracking'
    ? key
    : null;
};

/** The units of a partial scan's linear files that another file of theirs, outside the scan, brings a backtracking engine into */
const unitsOutside = async (
  root: string,
  extracted: readonly ExtractedFile[],
  pending: ReadonlyMap<string, string>,
  settings: CheckerSettings,
  ignores: GitIgnores | null,
  crateOf: CrateFinder
): Promise<string[]> => {
  const scanned = new Set(extracted.map(({ file }) => file));
  const walked = await walkTargetsWith(
    root,
    [...pending.values()].map((unit) => join(root, unit)),
    SOURCE_FILTER,
    settings,
    ignores
  );
  const found = await Promise.all(
    walked.files
      .filter((file) => !scanned.has(file))
      .map((file) => backtrackingUnitOf(root, file, pending, crateOf))
  );

  return found.filter((unit) => unit !== null);
};

/** The Go packages and Rust crates whose files bring a backtracking engine, read in full when the scan covers only part of the project */
const backtrackingUnits = async (
  root: string,
  extracted: readonly ExtractedFile[],
  whole: boolean,
  settings: CheckerSettings,
  ignores: GitIgnores | null,
  crateOf: CrateFinder
): Promise<Set<string>> => {
  const keyed = extracted.flatMap(({ engine, language, unit }) =>
    unit === null ? [] : [{ engine, unit, key: unitKey(language, unit) }]
  );
  const units = new Set(
    keyed
      .filter(({ engine }) => engine === 'backtracking')
      .map(({ key }) => key)
  );

  if (whole) return units;

  const pending = new Map(
    keyed
      .filter(({ engine, key }) => engine === 'linear' && !units.has(key))
      .map(({ key, unit }) => [key, unit])
  );

  if (pending.size === 0) return units;

  return new Set([
    ...units,
    ...(await unitsOutside(
      root,
      extracted,
      pending,
      settings,
      ignores,
      crateOf
    )),
  ]);
};

/** Settles the engine of a file whose own imports run a linear one: unknown when its unit brings a backtracking engine, and otherwise nothing it holds can hang */
const settled = (
  entry: ExtractedFile,
  units: ReadonlySet<string>
): ExtractedFile => {
  if (entry.engine !== 'linear') return entry;
  if (entry.unit !== null && units.has(unitKey(entry.language, entry.unit)))
    return { ...entry, engine: 'unknown' };

  return { ...entry, proven: [], bound: [] };
};

const reachingOf = async (
  root: string,
  file: string,
  families: ReadonlySet<LanguageId>
): Promise<ReachingFile | null> => {
  const language = languageOf(file);

  if (language === null || !families.has(familyOf(language))) return null;

  const text = await readText(root, file);

  return text === null
    ? null
    : { language, reaching: regexUsage(readSource(text, language)).reaching };
};

const reachingOutside = async (
  root: string,
  files: readonly string[],
  families: ReadonlySet<LanguageId>,
  settings: CheckerSettings,
  ignores: GitIgnores | null
): Promise<ReachingFile[]> => {
  const scanned = new Set(files);
  const project = await walkTargetsWith(
    root,
    [root],
    SOURCE_FILTER,
    settings,
    ignores
  );
  const read = await Promise.all(
    project.files
      .filter((file) => !scanned.has(file))
      .map((file) => reachingOf(root, file, families))
  );

  return read.filter((entry) => entry !== null);
};

const distinctReadings = (
  tiered: readonly TieredFile[]
): Map<string, RegexCandidate> =>
  new Map(
    tiered.flatMap(({ proven, plausible }) =>
      [...proven, ...plausible].map((candidate): [string, RegexCandidate] => [
        readingKey(candidate),
        candidate,
      ])
    )
  );

const findingsOf = (
  tiered: readonly TieredFile[],
  tier: 'proven' | 'plausible',
  assessments: ReadonlyMap<string, RegexAssessment>,
  verdict: 'unsafe' | 'undetermined'
): RegexFinding[] =>
  tiered.flatMap((entry) =>
    entry[tier].flatMap((candidate) => {
      const assessment = assessments.get(readingKey(candidate));

      return assessment?.verdict === verdict
        ? [
            {
              file: entry.file,
              source: candidate.source,
              flags: candidate.flags,
              reason: assessment.reason,
              scope: assessment.scope,
            },
          ]
        : [];
    })
  );

const filesWhere = (
  extracted: readonly ExtractedFile[],
  holds: (entry: ExtractedFile) => boolean
): string[] =>
  extracted
    .filter(holds)
    .map(({ file }) => file)
    .toSorted((left, right) => left.localeCompare(right));

/** Maps ReDoS-prone, unsettled, unconfirmed, and dynamic regexes across paths, judging each distinct reading once. A string the scanned files do not prove a regex is followed by name through the rest of the project, in its own language family */
export const scan = async (
  root: string,
  targets: string[],
  repetitionLimit?: number
): Promise<RegexScanResult> => {
  const settings = await checkerSettings(root, 'regex');
  const ignores = settings.gitignore ? await gitIgnoresOf(root) : null;
  const { files, skipped } = await walkTargetsWith(
    root,
    targets,
    SOURCE_FILTER,
    settings,
    ignores
  );
  const crateOf = crateFinder(root);
  const ruby = await rubyVersion(root);
  const read = await Promise.all(
    files.map((file) => extractFile(root, file, crateOf, ruby))
  );
  const engines = read.filter((entry) => entry !== null);
  const units = await backtrackingUnits(
    root,
    engines,
    targets.includes(root),
    settings,
    ignores,
    crateOf
  );
  const extracted = engines.map((entry) => settled(entry, units));
  const families = targets.includes(root)
    ? new Set<LanguageId>()
    : unprovenFamilies(extracted, reachingNames(extracted));
  const outside =
    families.size === 0
      ? []
      : await reachingOutside(root, files, families, settings, ignores);
  const reaching = reachingNames([...extracted, ...outside]);
  const tiered = extracted.map((entry) => tiersOf(entry, reaching));
  const assessments = await assessReadings(
    distinctReadings(tiered),
    repetitionLimit
  );

  return {
    unsafe: findingsOf(tiered, 'proven', assessments, 'unsafe'),
    undetermined: findingsOf(tiered, 'proven', assessments, 'undetermined'),
    unconfirmed: findingsOf(tiered, 'plausible', assessments, 'unsafe'),
    dynamic: filesWhere(extracted, ({ dynamic }) => dynamic),
    staticWrap: filesWhere(extracted, ({ staticWrap }) => staticWrap),
    skipped: skippedCounts(skipped),
  };
};
