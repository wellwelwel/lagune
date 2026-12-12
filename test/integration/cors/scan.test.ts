import { describe, it, strict } from 'poku';
import { scanReport } from '../../../src/core/scan/driver.js';
import { SOURCE_FILTER } from '../../../src/core/scan/filters.js';
import { analyze } from '../../../src/hooks/cors/scan.js';
import { newWorkspace, writeFiles } from './__utils__.js';

await describe('cors scan surfaces bypassable origin allowlists as review leads', async () => {
  await it('flags a greedy host validator and spares sound ones and prose', async () => {
    const workspace = await newWorkspace();

    await writeFiles(workspace, {
      'cors.js': 'const ok = /^https?:\\/\\/.+\\.trusted\\.com/.test(origin);',
      'safe.js': 'const ok = /^https:\\/\\/app\\.example\\.com$/.test(origin);',
      'plain.js': 'const label = "just a message about trusted.com";',
      'notes.md': 'a regex /^https?://.+\\.trusted\\.com/ in prose',
    });

    const report = await scanReport(
      workspace,
      [workspace],
      SOURCE_FILTER,
      analyze,
      'cors'
    );

    strict.deepStrictEqual(
      report.review.map((entry) => entry.file),
      ['cors.js']
    );
    strict.deepStrictEqual(report.findings, []);
  });

  await it('reads a bypassable allowlist across language carriers and regex engines', async () => {
    const workspace = await newWorkspace();

    await writeFiles(workspace, {
      'router.go':
        'var ok = regexp.MustCompile("^https?://.+\\\\.trusted\\\\.com")',
      'auth.py': 'pattern = re.compile("^https://.*\\\\.corp\\\\.net")',
      'Cors.cs':
        'static readonly Regex Allowed = new Regex(@"^https://.+\\.example\\.com", RegexOptions.NonBacktracking);',
      'linear.js':
        'const ok = new RE2(/^https?:\\/\\/.+\\.trusted\\.com/).test(origin);',
    });

    const report = await scanReport(
      workspace,
      [workspace],
      SOURCE_FILTER,
      analyze,
      'cors'
    );

    strict.deepStrictEqual(
      report.review.map((entry) => entry.file).toSorted(),
      ['Cors.cs', 'auth.py', 'linear.js', 'router.go']
    );
    strict.deepStrictEqual(report.findings, []);
  });

  await it('names an open host end and an unescaped dot, compiled or quoted as a regex, and spares plain URLs', async () => {
    const workspace = await newWorkspace();

    await writeFiles(workspace, {
      'open.js': 'const ok = /^https:\\/\\/app\\.example\\.com/.test(origin);',
      'dot.js': 'const ok = /^https:\\/\\/app.example.com$/.test(origin);',
      'match.py': 'ok = re.match("https://app.example.com", origin)',
      'origin.go': 'var allowed = "^https://app\\\\.example\\\\.com"',
      'urls.js':
        'const origins = ["https://app.example.com"];\nfetch("https://api.example.com/v1?page=2");',
    });

    const report = await scanReport(
      workspace,
      [workspace],
      SOURCE_FILTER,
      analyze,
      'cors'
    );

    strict.deepStrictEqual(
      report.review.map(({ file, detail }) => `${file}: ${detail}`).toSorted(),
      [
        'dot.js: ^https:\\/\\/app.example.com$ (unescaped dot in the host)',
        'match.py: https://app.example.com (host open at the end, unescaped dot in the host)',
        'open.js: ^https:\\/\\/app\\.example\\.com (host open at the end)',
        'origin.go: ^https://app\\.example\\.com (host open at the end)',
      ]
    );
    strict.deepStrictEqual(report.findings, []);
  });
});
