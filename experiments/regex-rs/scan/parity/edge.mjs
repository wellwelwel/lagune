// Builds small projects for the configs, Git, encoding, ordering, and budget edge cases, and their
// job list. Usage: node edge.mjs <work>
import { execSync } from 'node:child_process';
import { mkdirSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const BASE = process.argv[2];
const EDGE = join(BASE, 'edge');
rmSync(EDGE, { recursive: true, force: true });
const jobs = [];
const write = (root, files) => {
  for (const [name, contents] of Object.entries(files)) {
    mkdirSync(dirname(join(root, name)), { recursive: true });
    writeFileSync(join(root, name), contents);
  }
};
const VULNERABLE = {
  'app.js': 'const re = /(a+)+$/;\n',
  'lib/x.py': 'P = re.compile(r"^(\\w+\\s?)*$")\n',
  'skip/y.rb': 'Y = /(a|aa)+$/\n',
};
let count = 0;
const project = (files, args = [], setup) => {
  const root = join(EDGE, String(count++).padStart(3, '0'));
  write(root, { ...VULNERABLE, ...files });
  setup?.(root);
  jobs.push({
    root,
    args,
    out: join(
      BASE,
      'edge-results',
      `${String(count - 1).padStart(3, '0')}.json`
    ),
  });
  return root;
};
const configs = (value) => ({
  '.lagune/configs.json':
    typeof value === 'string' ? value : JSON.stringify(value),
});

project(configs('{ not json'));
project(configs('[]'));
project(configs({ checkers: 5 }));
project(configs({ checkers: { bogus: 1, 0: 2, gitignore: true } }));
project(configs({ checkers: { bogus: 1 } }));
project(configs({ checkers: { regex: { gitignore: 'yes' } } }));
project(configs({ checkers: { regex: { other: 1 } } }));
project(configs({ checkers: { ignore: 'x' } }));
project(configs({ checkers: { ignore: [1] } }));
project(
  configs({
    checkers: { ignore: Array.from({ length: 1001 }, (_, i) => `p${i}`) },
  })
);
for (const entry of [
  '/abs',
  '!neg',
  ' sp',
  'a\tb',
  '..',
  'a/../b',
  'x/[',
  'C:x',
  '.',
  'a'.repeat(1025),
  '\u00a0x',
  'x\u2028',
  'x/[[:alpha:]]',
  `${'a'.repeat(79)}\ud83d\ude00tail`,
  '"quoted"\\',
])
  project(configs({ checkers: { secrets: { ignore: [entry] } } }));
project(
  configs({
    checkers: { secrets: { ignore: [`${'a'.repeat(79)}\ud83d\ude00 `] } },
  })
);
project(configs({ checkers: { secrets: { ignore: ['"q"\\\u0001\u007f'] } } }));
project(configs({ checkers: { [`${'k'.repeat(79)}\ud83d\ude00`]: 1 } }));
project(configs('{"checkers": {"\\ud800x": 1}}'));
project(configs('{"checkers": {"4294967295": 1, "4294967294": 2, "07": 3}}'));
project(configs('\ufeff{}'));
project({}, [], (root) =>
  mkdirSync(join(root, '.lagune/configs.json'), { recursive: true })
);
project({ 'elsewhere.json': '{}' }, [], (root) => {
  mkdirSync(join(root, '.lagune'));
  symlinkSync(join(root, 'elsewhere.json'), join(root, '.lagune/configs.json'));
});
project(configs(`{"a": "${' '.repeat(1024 * 1024)}"}`));
project(configs({ checkers: { ignore: ['./!x'] } }));
project(configs({ checkers: { ignore: ['./ x'] } }));
project(
  configs({ checkers: { ignore: ['skip', 'lib/*.py'], regex: { ignore: [] } } })
);
project(
  configs({
    checkers: {
      ignore: ['skip', 'lib/*.py', 'lib/*.py'],
      regex: { gitignore: false },
    },
  })
);
project(configs({ checkers: { regex: { ignore: ['skip'] } } }), ['-d', 'skip']);
project(configs({ checkers: { regex: { ignore: ['sk?p/**', 'l[a-i]b'] } } }), [
  '-d',
  'skip/..',
  '-d',
  'lib',
]);
project(
  configs(
    '{"checkers": 1, "checkers": {"ignore": ["skip"]}, "x": ' +
      '['.repeat(50000) +
      ']'.repeat(50000) +
      '}'
  )
);
project(configs({ checkers: { ignore: ['app.js'] } }), ['-f', 'app.js']);
// Git
const git = (root, extra = '') =>
  execSync(`git init -q . ${extra}`, { cwd: root });
project({ '.gitignore': 'skip/\n*.py\n' }, [], (root) => git(root));
project({ '.gitignore': 'skip/\n*.py\n' }, [], (root) => {
  git(root);
  execSync('git add -f lib/x.py app.js', { cwd: root });
});
project({ '.gitignore': 'skip/\n*.py\n' }, [], (root) => {
  git(root);
  writeFileSync(join(root, '.git/index'), 'garbage');
});
project({ '.gitignore': 'skip/\n*.py\n' }, [], (root) =>
  writeFileSync(join(root, '.git'), 'gitdir: elsewhere\n')
);
project({ '.gitignore': 'skip/\n*.py\n' }, ['-d', 'skip'], (root) => git(root));
project({ '.gitignore': '\ufeffskip/\r\n!lib/\r\n' }, [], (root) => {
  git(root);
  writeFileSync(join(root, '.git/info/exclude'), 'app.js\n');
});
project(
  { '.gitignore': 'lib\n!lib/x.py\n', 'skip/.gitignore': '*\n' },
  [],
  (root) => git(root)
);
project({ '.gitignore': '*\n!*/\n!*.js\n' }, [], (root) => {
  git(root);
  execSync('git add -f skip/y.rb', { cwd: root });
});
project({ '.gitignore': 'skip/\n' }, [], (root) => {
  git(root);
  execSync(
    'git add -f skip/y.rb && git -c index.version=4 update-index --index-version 4',
    { cwd: root }
  );
});
// encodings, ordering, and odd sources
const astral = '\ud83d\ude00';
project({
  'ä.js': 'const a = /(é+)+$/;\n',
  'Ä.js': 'const b = /(x+)+$/;\n',
  'b.js': 'const c = /(b+)+$/;\n',
  'B.js': 'const d = /(B+)+$/;\n',
  '_x.js': 'const e = /(_+)+$/;\n',
  '10.js': 'const f = /(1+)+$/;\n',
  '9.js': 'const g = /(9+)+$/;\n',
  'enc/bad.js': Buffer.concat([
    Buffer.from('const h = /(a+)+$\xff/;\n', 'latin1'),
    Buffer.from([0xef, 0xbb, 0xbf]),
    Buffer.from('const i = /\u2028/;\n'),
  ]),
  'enc/bom.py': '\ufeffP = re.compile("(a+)+$")\n',
  'enc/astral.js': `const j = /(${astral}+)+$/;\nconst k = new RegExp("\\uD83D(a+)+$");\nconst l = new RegExp("${astral.repeat(3)}(b+)+$\\uDE00");\n`,
  'enc/esc.py':
    'A = re.compile("\\x41(\\u00e9+)+$\\0\\q\\\n")\nB = re.compile(b"(c+)+$\\\\")\n',
  'enc/crlf.rb':
    'A = /(a+)+$/i\r\nB = Regexp.new("(d+)+$")\r\nC = /#{x}(e+)+$/m\r\n',
  'enc/ls.py':
    'import os\u2028import re2\nimport os, sys, regex\nR = re.compile("(f+)+$")\n',
  'enc/long.js': `const m = /(g+)+$/;${' '.repeat(5000)}// x /(h+)+$/\n/* ${'/*'.repeat(3)} */ const n = /(i+)+$/;\n`,
  'enc/sorted.py':
    'X = re.compile("(a+)+$\\u0000")\nY = re.compile("(a+)+$")\nZ = re.compile("(A+)+$")\nW = re.compile("(a+)+$", re.I | re.M | re.S)\n',
});
project(
  {
    'go.mod': 'module x\n',
    'a/a.go': 'package a\nvar W = "^(\\\\w+\\\\s?)*$"\n',
    'a/b.go':
      'package a\nimport "github.com/dlclark/regexp2"\nvar R = regexp2.MustCompile(W, 0)\n',
    'c/c.go': 'package c\nconst Words_regex = "(a+)+$"\n',
    'k/Cargo.toml': '[package]\n',
    'k/src/a.rs': 'pub const SLUG_REGEX: &str = r"^([a-z]+-?)*$";\n',
    'k/src/b.rs': 'use onig::Regex;\n',
  },
  ['-f', 'a/a.go', '-f', 'c/c.go', '-f', 'k/src/a.rs']
);
project(
  {
    'p/defs.py': 'WORDS = "^(\\\\w+\\\\s?)*$"\nLINES = "^(.*\\\\n?)*$"\n',
    'q/use.py': 're.match(defs.WORDS, value)\n',
    'r/Defs.java': 'static final String P = "(a|ab)+c$";\n',
    's/Use.kt': 'val r = Regex(P)\n',
    't/u.h': '#define RX "(x+x+)+y"\n',
    'u/v.cpp': 'std::regex re(RX);\n',
  },
  ['-d', 'p', '-d', 'r', '-f', 't/u.h']
);

// match budgets that run out mid-walk: the configs refuse, Git stops ignoring
const STARS = '*a'.repeat(12);
const longNames = (root) => {
  for (let index = 0; index < 500; index++)
    write(root, {
      [`${'a'.repeat(246)}${String(index).padStart(4, '0')}.js`]:
        index % 7 === 0 ? 'const r = /(a+)+$/;\n' : 'const s = 1;\n',
    });
};
project(
  configs({
    checkers: {
      ignore: Array.from({ length: 1000 }, (_, index) => `${STARS}*z${index}`),
    },
  }),
  [],
  longNames
);
project(
  {
    '.gitignore': `${Array.from({ length: 1000 }, (_, index) => `${STARS}*z${index}`).join('\n')}\n*0.js\n`,
  },
  [],
  (root) => {
    longNames(root);
    git(root);
  }
);
// names that are not UTF-8
project({}, [], (root) => {
  writeFileSync(
    Buffer.from(`${root}/bad\xff.js`, 'latin1'),
    'const q = /(c+)+$/;\n'
  );
  mkdirSync(Buffer.from(`${root}/dir\xfe`, 'latin1'));
  writeFileSync(
    Buffer.from(`${root}/dir\xfe/in.js`, 'latin1'),
    'const z = /(d+)+$/;\n'
  );
  writeFileSync(
    Buffer.from(`${root}/caf\xc3\xa9.py`, 'latin1'),
    'P = re.compile("(e+)+$")\n'
  );
});

mkdirSync(join(BASE, 'edge-results'), { recursive: true });
writeFileSync(join(BASE, 'edge-jobs.json'), JSON.stringify(jobs, null, 1));
console.log(`${jobs.length} edge projects`);
