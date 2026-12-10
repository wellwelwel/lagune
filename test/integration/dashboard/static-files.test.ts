import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { describe, it, strict } from 'poku';
import { serveStatic } from '../../../src/dashboard/server/static-files.js';
import { newProject } from './__utils__.js';

await describe('serveStatic keeps every request inside its root', async () => {
  await it('serves from a root given with trailing separators and refuses a path that leaves it', async () => {
    const root = await newProject();

    await writeFile(join(root, 'index.html'), '<p>ok</p>');

    const served = await serveStatic(`${root}//`, '/');
    const escaped = await serveStatic(`${root}/`, '../outside.txt');

    strict.strictEqual(served.status, 200);
    strict.strictEqual(String(served.body), '<p>ok</p>');
    strict.strictEqual(escaped.status, 403);
  });
});
