import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { describe, it, strict } from 'poku';
import { newWorkspace, runEngine } from './__utils__.js';

await describe('the infra hook runs through the engine', async () => {
  await it('scores a snippet with -k and scans a Dockerfile', async () => {
    const workspace = await newWorkspace();

    const iam = await runEngine(workspace, [
      'read',
      'infra',
      '-k',
      'terraform',
      '-p',
      'actions = ["*"]',
    ]);
    strict.strictEqual(iam.stdout.trim(), 'iam-wildcard');
    strict.strictEqual(iam.code, 1);

    // reaches a Dockerfile, which the source filter would skip
    await writeFile(
      join(workspace, 'Dockerfile'),
      'FROM node:20\nUSER root\nRUN echo build\n',
      'utf8'
    );
    const scan = await runEngine(workspace, [
      'read',
      'infra',
      '-f',
      'Dockerfile',
    ]);
    strict.ok(scan.stdout.includes('Infrastructure risks found:'));
    strict.strictEqual(scan.code, 1);
  });

  await it('prints a lead under its own section without failing the run', async () => {
    const workspace = await newWorkspace();

    await writeFile(
      join(workspace, 'Dockerfile'),
      'FROM scratch\nENV POSTGRES_PASSWORD=postgres\n',
      'utf8'
    );

    const scan = await runEngine(workspace, [
      'read',
      'infra',
      '-f',
      'Dockerfile',
    ]);
    const lead = await runEngine(workspace, [
      'read',
      'infra',
      '-k',
      'dockerfile',
      '-p',
      'ENV POSTGRES_PASSWORD=postgres',
    ]);

    strict.ok(scan.stdout.startsWith('Infrastructure to review manually:'));
    strict.strictEqual(scan.code, 0);
    strict.strictEqual(lead.stdout.trim(), 'possible-secret');
    strict.strictEqual(lead.code, 0);
  });
});
