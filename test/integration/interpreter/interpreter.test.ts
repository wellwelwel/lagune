import type { LanguageId } from '../../../src/types/scan.js';
import { describe, it, strict } from 'poku';
import {
  analyze,
  analyzeFor,
  classify,
} from '../../../src/hooks/interpreter/interpreter.js';

const expectAll = (
  verdict: 'careful' | 'safe',
  cases: [snippet: string, language: LanguageId][]
): void => {
  for (const [snippet, language] of cases)
    it(`classifies ${JSON.stringify(snippet)} (${language}) as ${verdict}`, () => {
      strict.strictEqual(classify(snippet, language), verdict);
    });
};

describe('classify flags dynamic-execution sinks per language as careful', () => {
  expectAll('careful', [
    ['eval(x)', 'javascript'],
    ['new Function("x")', 'javascript'],
    ['child_process.exec(cmd)', 'javascript'],
    ['spawn(cmd, { shell: true })', 'javascript'],
    ['vm.runInNewContext(s)', 'javascript'],
    ['setTimeout("code", 0)', 'javascript'],
    ['require(name)', 'javascript'],
    ['exec(userInput)', 'python'],
    ['os.system(cmd)', 'python'],
    ['pickle.loads(data)', 'python'],
    ['system($cmd)', 'php'],
    ['Marshal.load(data)', 'ruby'],
    ['Runtime.getRuntime().exec(cmd)', 'java'],
    ['exec.Command(name)', 'go'],
    ['Command::new(bin)', 'rust'],
    ['system(cmd)', 'c'],
    ['Process.Start(psi)', 'csharp'],
  ]);
});

describe('classify reports snippets with no sink for their language as safe', () => {
  expectAll('safe', [
    ['JSON.parse(x)', 'javascript'],
    ['import "./static.js"', 'javascript'],
    ['const a = 1', 'javascript'],
    ['json.loads(x)', 'python'],
    ['system(cmd)', 'javascript'],
    ['ctx.eval(x)', 'javascript'],
    ['schema.eval(row)', 'javascript'],
  ]);
});

describe('classify leads child_process only where the code loads the module', () => {
  expectAll('careful', [
    ['import { spawn } from "node:child_process"', 'javascript'],
    ['const cp = require("child_process")', 'javascript'],
    ['export { execFile } from "node:child_process"', 'javascript'],
    ['const { exec } = await import("node:child_process")', 'javascript'],
    ['} from "node:child_process";', 'javascript'],
  ]);
  expectAll('safe', [
    ['import type { ChildProcess } from "node:child_process"', 'javascript'],
    ['export type { SpawnOptions } from "node:child_process"', 'javascript'],
    ['config.resolve.fallback = { child_process: false }', 'javascript'],
    ['const note = "Harden against eval and child_process RCE"', 'javascript'],
  ]);
});

describe('classify keeps an exec call a lead unless the file proves its receiver is no shell', () => {
  expectAll('careful', [
    ['cp.execSync(cmd)', 'javascript'],
    ['exec("ls " + dir)', 'javascript'],
    ['shell.exec("curl " + url)', 'javascript'],
    ['conn.exec("tail -n 100 " + logFile, done)', 'javascript'],
    ['db.exec("CREATE TABLE users (id)")', 'javascript'],
    ['pattern.exec("v42")', 'javascript'],
    ['this.db.exec("CREATE TABLE users (id)")', 'javascript'],
  ]);
  expectAll('safe', [
    ['/\\d+/.exec("order 123")', 'javascript'],
    ['const pattern = /^v(\\d+)/;\npattern.exec("v42")', 'javascript'],
    [
      'import Database from "better-sqlite3";\nconst db = new Database("app.db");\ndb.exec("CREATE TABLE users (id)")',
      'javascript',
    ],
    [
      'const db = require("better-sqlite3")("app.db");\ndb.exec("PRAGMA journal_mode = WAL")',
      'javascript',
    ],
    [
      'import { DatabaseSync } from "node:sqlite";\nconst database = new DatabaseSync(":memory:");\ndatabase.exec("CREATE TABLE users (id)")',
      'javascript',
    ],
    [
      'import * as exec from "@actions/exec";\nawait exec.exec("npm", ["ci"])',
      'javascript',
    ],
    [
      'import { exec } from "@actions/exec";\nawait exec("npm", ["ci"])',
      'javascript',
    ],
  ]);
});

describe('classify flags a YAML load only when no safe loader guards it', () => {
  expectAll('careful', [
    ['yaml.load(stream)', 'python'],
    ['yaml.load(stream, Loader=yaml.FullLoader)', 'python'],
    ['yaml.unsafe_load(stream)', 'python'],
    ['yaml.full_load(stream)', 'python'],
    ['yaml.load_all(stream, Loader=yaml.Loader)', 'python'],
    ['yaml.unsafe_load_all(stream)', 'python'],
    [
      'yaml.load(blob, Loader=yaml.Loader)  # nosec B506: SafeLoader rejects python tags',
      'python',
    ],
    [
      'yaml.load(body, Loader=yaml.Loader), yaml.load(base, Loader=yaml.SafeLoader)',
      'python',
    ],
    [
      'yaml.load(stream, Loader=yaml.Loader if trusted else yaml.SafeLoader)',
      'python',
    ],
    ['yaml.load(\n    open(path),\n    Loader=yaml.Loader,\n)', 'python'],
    [
      'yaml.load(\n  a,\n  b,\n  c,\n  d,\n  e,\n  Loader=yaml.SafeLoader,\n)',
      'python',
    ],
  ]);
  expectAll('safe', [
    ['yaml.load(stream, Loader=yaml.SafeLoader)', 'python'],
    ['yaml.load(stream, yaml.CSafeLoader)', 'python'],
    ['yaml.load(stream, Loader=yaml.CBaseLoader)', 'python'],
    ['yaml.load(request.get_data(), Loader=yaml.SafeLoader)', 'python'],
    ['yaml.load(open(path), Loader=yaml.SafeLoader)', 'python'],
    ['yaml.load(\n    open(path),\n    Loader=yaml.SafeLoader,\n)', 'python'],
    ['yaml.load_all(stream, Loader=yaml.SafeLoader)', 'python'],
    ['yaml.safe_load(stream)', 'python'],
  ]);
});

describe('classify still flags real eval and Ruby %x with any delimiter', () => {
  expectAll('careful', [
    ['eval(userInput)', 'javascript'],
    ['(0, eval)(userInput)', 'javascript'],
    ['%x!ls -la!', 'ruby'],
    ['%x|whoami|', 'ruby'],
  ]);
});

describe('analyze routes every sink to review and leaves findings empty', () => {
  it('flags a JavaScript eval as a review lead', () => {
    const result = analyze('app.js', 'const run = () => eval(x);');

    strict.ok(result.review.length >= 1);
    strict.strictEqual(result.findings.length, 0);
  });

  it('flags a Python sink through analyzeFor', () => {
    const result = analyzeFor('python', 'os.system(cmd)');

    strict.ok(result.review.length >= 1);
    strict.strictEqual(result.findings.length, 0);
  });

  it('leads an imported child_process to its calls without calling them shell commands', () => {
    const { review } = analyze(
      'git.js',
      'import { execFile } from "node:child_process";\nexecFile("git", ["status"]);'
    );

    strict.strictEqual(review.length, 1);
    strict(!review[0].includes('runs a shell command'));
  });

  it('calls a child_process call with shell: true a shell command', () => {
    const { review } = analyze(
      'run.js',
      'import { spawn } from "node:child_process";\nspawn(cmd, { shell: true });'
    );

    strict(review.some((detail) => detail.includes('runs a shell command')));
  });

  it('reports nothing for an unrecognized extension', () => {
    const result = analyze('notes.txt', 'eval(x)');

    strict.strictEqual(result.review.length, 0);
    strict.strictEqual(result.findings.length, 0);
  });
});
