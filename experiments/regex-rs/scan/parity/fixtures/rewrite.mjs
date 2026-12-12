// Copies the regex integration tests into <work>/fixgen with their imports pointed at the shims
// here, so running them records every input they give the scanner instead of asserting on it.
// Usage: node rewrite.mjs <repo> <work>
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const [repo, work] = process.argv.slice(2);
const here = dirname(fileURLToPath(import.meta.url));
const out = join(work, 'fixgen');
const NAMES = ['scan', 'extract', 'usage', 'cli'];

mkdirSync(out, { recursive: true });

for (const name of NAMES) {
  const source = readFileSync(
    join(repo, 'test/integration/regex', `${name}.test.ts`),
    'utf8'
  )
    .replace(/from 'poku'/g, `from '${join(here, 'poku-shim.mts')}'`)
    .replace(
      /from '\.\.\/\.\.\/\.\.\/src\/hooks\/regex\/[a-z]+\.js'/g,
      `from '${join(here, 'capture.mts')}'`
    )
    .replace(
      /from '\.\/__utils__\.js'/g,
      `from '${join(here, 'utils-shim.mts')}'`
    )
    .replace(
      /from '\.\.\/\.\.\/\.\.\/src\/types\//g,
      `from '${join(repo, 'src/types')}/`
    );

  writeFileSync(join(out, `${name}.test.mts`), source);
}

writeFileSync(
  join(out, 'main.mts'),
  `import { setFile } from '${join(here, 'capture.mts')}';\n` +
    `for (const name of ${JSON.stringify(NAMES)}) {\n  setFile(name);\n  await import(\`./\${name}.test.mts\`);\n}\n`
);
