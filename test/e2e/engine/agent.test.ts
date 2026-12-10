import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { describe, it, strict } from 'poku';
import { newWorkspace, runEngine } from './__utils__.js';

await describe('the agent hook runs through the engine', async () => {
  await it('scores capped and uncapped agent calls', async () => {
    const workspace = await newWorkspace();

    const uncapped = await runEngine(workspace, [
      'read',
      'agent',
      '-l',
      'javascript',
      '-p',
      'query({ prompt })',
    ]);
    strict.strictEqual(uncapped.stdout.trim(), 'uncapped');
    strict.strictEqual(uncapped.code, 1);

    const safe = await runEngine(workspace, [
      'read',
      'agent',
      '-l',
      'javascript',
      '-p',
      'query({ prompt, options: { maxTurns: 5 } })',
    ]);
    strict.strictEqual(safe.stdout.trim(), 'safe');
    strict.strictEqual(safe.code, 0);

    const python = await runEngine(workspace, [
      'read',
      'agent',
      '-l',
      'python',
      '-p',
      'AgentExecutor(agent=a, tools=t, max_iterations=None)',
    ]);
    strict.strictEqual(python.stdout.trim(), 'uncapped');
    strict.strictEqual(python.code, 1);
  });

  await it('lists a call it cannot settle as a lead that never fails the run', async () => {
    const workspace = await newWorkspace();

    await writeFile(
      join(workspace, 'agent.ts'),
      'import { query } from "@anthropic-ai/claude-agent-sdk";\nexport const run = (prompt, options) => query({ prompt, options });\n',
      'utf8'
    );

    const scan = await runEngine(workspace, [
      'read',
      'agent',
      '--file',
      'agent.ts',
    ]);
    const snippet = await runEngine(workspace, [
      'read',
      'agent',
      '--lang',
      'javascript',
      '--pattern',
      'query({ prompt, options })',
    ]);

    strict(
      scan.stdout.startsWith('Agent loops to review manually:\n\nagent.ts\n')
    );
    strict.strictEqual(scan.code, 0);
    strict.strictEqual(snippet.stdout.trim(), 'undetermined');
    strict.strictEqual(snippet.code, 0);
  });
});
