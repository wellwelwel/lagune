// Stands in for test/integration/regex/__utils__.ts: workspaces persist under $PARITY_WORK/fixtures.
import { mkdir, mkdtemp, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';

const BASE = join(process.env.PARITY_WORK ?? '.', 'fixtures');

export const newWorkspace = async (): Promise<string> => {
  await mkdir(BASE, { recursive: true });

  return mkdtemp(join(BASE, 'ws-'));
};

export const writeFiles = async (
  workspace: string,
  files: Record<string, string>
): Promise<void> => {
  for (const [name, contents] of Object.entries(files)) {
    const target = join(workspace, name);

    await mkdir(dirname(target), { recursive: true });
    await writeFile(target, contents, 'utf8');
  }
};
