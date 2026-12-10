import { exec } from 'node:child_process';
import { cp, mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join } from 'node:path';
import { env } from 'node:process';
import { pathToFileURL } from 'node:url';
import { promisify } from 'node:util';
import { describe, it, strict } from 'poku';
import { ENGINE, IS_WINDOWS, newWorkspace, runEngine } from './__utils__.js';

const MANIFEST = JSON.stringify({
  name: 'lagune',
  version: '0.15.0',
  agent: 'claude',
  files: [],
  categories: ['owasp'],
});
const FROZEN_PACKAGE = JSON.stringify({
  name: 'lagune',
  version: '0.15.0',
  type: 'module',
  bin: { lagune: 'bin.js' },
});
const FROZEN_EXIT = 7;
const FROZEN_STUB = `#!/usr/bin/env node
process.stdout.write('frozen ' + JSON.stringify(process.argv.slice(2)) + '\\n');
process.exitCode = ${FROZEN_EXIT};
`;
const PLANTED_NPX = `#!/usr/bin/env node
process.stdout.write('planted\\n');
`;
const PLANTED_NPX_SHIM = '@echo planted\r\n';
const SELF_STUB = `#!/usr/bin/env node
await import(${JSON.stringify(pathToFileURL(ENGINE).href)});
`;
const HANDOFF_NOTICE = 'lagune@0.15.0 answers here';
const HANDOFF_STOPPED =
  'the hand-off stopped rather than starting itself again';
const NPM_INSTALL =
  'npm install --prefix . --install-links --no-save --no-package-lock --ignore-scripts --offline --no-audit --no-fund ../frozen';
// npm is a .cmd script on Windows, which only a shell starts
const runInShell = promisify(exec);

/** A project where npm itself installed the frozen version, with the bin links it writes on each platform */
const installedByNpm = async (bin: string): Promise<string> => {
  const root = await mkdtemp(join(tmpdir(), 'lagune-frozen-'));
  const project = join(root, 'project');

  await mkdir(join(root, 'frozen'));
  await mkdir(project);
  await writeFile(join(root, 'frozen/package.json'), FROZEN_PACKAGE);
  await writeFile(join(root, 'frozen/bin.js'), bin, { mode: 0o755 });
  await runInShell(NPM_INSTALL, { cwd: project });

  return project;
};

const [frozenInstall, selfInstall] = await Promise.all([
  installedByNpm(FROZEN_STUB),
  installedByNpm(SELF_STUB),
]);

const installFrozen = (
  workspace: string,
  install: string = frozenInstall
): Promise<void> =>
  cp(install, workspace, { recursive: true, verbatimSymlinks: true });

const installedProject = async (install?: string): Promise<string> => {
  const workspace = await newWorkspace();

  await installFrozen(workspace, install);
  await mkdir(join(workspace, '.lagune'), { recursive: true });
  await writeFile(join(workspace, '.lagune/manifest.json'), MANIFEST);

  return workspace;
};

const plantNpx = async (workspace: string): Promise<NodeJS.ProcessEnv> => {
  const bin = join(workspace, 'node_modules/.bin');

  await (IS_WINDOWS
    ? writeFile(join(bin, 'npx.cmd'), PLANTED_NPX_SHIM)
    : writeFile(join(bin, 'npx'), PLANTED_NPX, { mode: 0o755 }));

  return { ...env, PATH: [bin, env.PATH].join(delimiter) };
};

await describe('a manifest-based project hands its commands to the frozen version', async () => {
  for (const args of [
    ['init', 'claude', '--skills', 'owasp'],
    ['pull'],
    ['update'],
    ['add', '--skills', 'ai'],
    ['list', '--findings'],
    ['dashboard', '--port', '4000'],
    ['--version'],
  ])
    await it(`hands off ${args.join(' ')} with its arguments and exit code`, async () => {
      const workspace = await installedProject();
      const run = await runEngine(workspace, args);

      strict(run.stdout.includes(`frozen ${JSON.stringify(args)}\n`));
      strict.strictEqual(run.code, FROZEN_EXIT);
      strict(run.stderr.includes('https://lagune.ai/docs/commands/migrate'));
    });

  await it('hands off an argument a shell would read as syntax, as plain text', async () => {
    const workspace = await installedProject();
    const args = ['add', '--skills', 'a&b|c;$(d)`e`%f%'];
    const run = await runEngine(workspace, args);

    strict(run.stdout.includes(`frozen ${JSON.stringify(args)}\n`));
    strict.strictEqual(run.code, FROZEN_EXIT);
  });

  await it('hands off even when the npx that started this version was told what to run', async () => {
    const workspace = await installedProject();
    const run = await runEngine(workspace, ['update'], {
      env: {
        ...env,
        npm_config_package: join(workspace, 'missing.tgz'),
        npm_config_call: 'node --version',
        NPM_CONFIG_WORKSPACES: 'true',
      },
    });

    strict(run.stdout.includes(`frozen ${JSON.stringify(['update'])}\n`));
    strict.strictEqual(run.code, FROZEN_EXIT);
  });

  await it('never hands off to itself when npx answers the frozen version with this one', async () => {
    const workspace = await installedProject(selfInstall);
    const run = await runEngine(workspace, ['update']);

    strict.strictEqual(run.code, 1);
    strict.strictEqual(run.stderr.split(HANDOFF_NOTICE).length - 1, 1);
    strict(run.stderr.includes(HANDOFF_STOPPED));
  });
});

await describe('the hand-off never runs an npx the project plants', async () => {
  await it('ignores one ahead on the search path, where npx puts the project bin folder', async () => {
    const workspace = await installedProject();
    const planted = await plantNpx(workspace);
    const run = await runEngine(workspace, ['pull'], { env: planted });

    strict.strictEqual(run.stdout.includes('planted'), false);
    strict(run.stdout.includes(`frozen ${JSON.stringify(['pull'])}\n`));
  });
});

await describe('what only the skills-based Lagune has never reaches the frozen version', async () => {
  for (const args of [
    ['catalog'],
    ['catalog', 'regex'],
    ['track', '{"entries":[]}'],
    ['validate'],
    ['add', '--categories', 'ai'],
    ['remove', '--categories', 'owasp'],
    ['list', '--categories'],
    ['frobnicate'],
  ])
    await it(`fails on ${args.join(' ')} in an installed project`, async () => {
      const workspace = await installedProject();
      const run = await runEngine(workspace, args);

      strict.strictEqual(run.code, 1);
      strict.strictEqual(run.stdout.includes('frozen'), false);
    });

  await it('runs migrate itself, leaving the fallback behind', async () => {
    const workspace = await installedProject();
    const run = await runEngine(workspace, ['migrate']);
    const manifest = await readFile(
      join(workspace, '.lagune/manifest.json'),
      'utf8'
    ).catch(() => null);

    strict.strictEqual(run.code, 0);
    strict.strictEqual(run.stdout.includes('frozen'), false);
    strict.strictEqual(manifest, null);
  });
});

await describe('every prefixed command is the skills-based Lagune alone in an installed project', async () => {
  for (const args of [
    ['read', 'list', '--findings'],
    ['read', 'catalog'],
    ['read', 'validate'],
    ['write', 'add', '--categories', 'ai'],
    ['write', 'track', '{"entries":[]}'],
    ['read', 'track'],
    ['write'],
  ])
    await it(`fails on ${args.join(' ')}, pointing to the migration`, async () => {
      const workspace = await installedProject();
      const run = await runEngine(workspace, args);

      strict.strictEqual(run.code, 1);
      strict.strictEqual(run.stdout.includes('frozen'), false);
      strict(run.stderr.includes('https://lagune.ai/docs/commands/migrate'));
    });
});

await describe('a project without a manifest never reaches the frozen version', async () => {
  for (const command of ['init', 'pull', 'update'])
    await it(`fails on ${command}, pointing to the install page`, async () => {
      const workspace = await newWorkspace();

      await installFrozen(workspace);

      const run = await runEngine(workspace, [command]);

      strict.strictEqual(run.code, 1);
      strict.strictEqual(run.stdout.includes('frozen'), false);
      strict.match(run.stderr, /https:\/\/lagune\.ai\/docs$/m);
    });

  await it('points a Blue Spec project to the frozen migrate, which makes it manifest-based first', async () => {
    const workspace = await newWorkspace();

    await installFrozen(workspace);
    await mkdir(join(workspace, '.bluespec'), { recursive: true });
    await writeFile(join(workspace, '.bluespec/manifest.json'), MANIFEST);

    const run = await runEngine(workspace, ['migrate']);

    strict.strictEqual(run.code, 0);
    strict.strictEqual(run.stdout.includes('frozen'), false);
    strict(run.stdout.includes('npx lagune@0.15.0 migrate'));
  });
});

await Promise.all(
  [frozenInstall, selfInstall].map((install) =>
    rm(dirname(install), { recursive: true, force: true })
  )
);
