import type { AgentVerdict } from '../../../src/types/hooks/agent.js';
import type { LanguageId } from '../../../src/types/scan.js';
import { describe, it, strict } from 'poku';
import {
  analyze,
  analyzeFor,
  classify,
} from '../../../src/hooks/agent/agent.js';

const CLAUDE_SDK = 'import { query } from "@anthropic-ai/claude-agent-sdk";\n';

const CLAUDE_SDK_PYTHON = 'from claude_agent_sdk import query\n';

const expectAll = (
  verdict: AgentVerdict,
  cases: [snippet: string, language: LanguageId][]
): void => {
  for (const [snippet, language] of cases)
    it(`classifies ${JSON.stringify(snippet)} (${language}) as ${verdict}`, () => {
      strict.strictEqual(classify(snippet, language), verdict);
    });
};

const sections = (file: string, content: string): [number, number] => {
  const { findings, review } = analyze(file, content);

  return [findings.length, review.length];
};

describe('classify reports a Claude agent SDK call whose own arguments set no cap as uncapped', () => {
  expectAll('uncapped', [
    ['query({ prompt: "hi" })', 'javascript'],
    ['claude.query({ prompt: "hi" })', 'javascript'],
    ['query(prompt=user_input)', 'python'],
    ['ClaudeSDKClient()', 'python'],
  ]);
});

describe('classify reports a cap of zero, infinity, or nothing as no cap at all', () => {
  expectAll('uncapped', [
    ['query({ prompt, options: { maxTurns: 0 } })', 'javascript'],
    ['query({ prompt, options: { maxTurns: Infinity } })', 'javascript'],
    ['query({ prompt, options: { maxTurns: null } })', 'javascript'],
    ['query({ prompt, options: { maxBudgetUsd: undefined } })', 'javascript'],
    ['query(prompt=p, options=ClaudeAgentOptions(max_turns=0))', 'python'],
  ]);
});

describe('classify reports an explicit removal of a default cap as uncapped', () => {
  expectAll('uncapped', [
    ['AgentExecutor(agent=a, tools=t, max_iterations=None)', 'python'],
    [
      'executor = AgentExecutor(agent=a, tools=t, max_execution_time=None)',
      'python',
    ],
    ['analyst = Agent(role="analyst", goal="g", max_iter=None)', 'python'],
    ['Runner.run(agent, input, max_turns=None)', 'python'],
    ['AgentExecutor(agent=a, tools=t, max_iterations=float("inf"))', 'python'],
    ['Runner.run(agent, input, max_turns=math.inf)', 'python'],
  ]);
});

describe('classify reports a capped or single-shot call as safe', () => {
  expectAll('safe', [
    ['query({ prompt, options: { maxTurns: 5 } })', 'javascript'],
    ['query({ prompt, options: { maxBudgetUsd: 0.5 } })', 'javascript'],
    ['query({ prompt, options: { abortController } })', 'javascript'],
    ['query({ prompt, options: { maxTurns } })', 'javascript'],
    ['query(prompt=p, options=ClaudeAgentOptions(max_turns=5))', 'python'],
    [
      'ClaudeSDKClient(options=ClaudeAgentOptions(max_budget_usd=2.5))',
      'python',
    ],
    ['AgentExecutor(agent=a, tools=t)', 'python'],
    ['AgentExecutor(agent=a, tools=t, max_iterations=5)', 'python'],
    ['Runner.run(agent, input, max_turns=10)', 'python'],
  ]);
});

describe('classify follows the options a call passes to where the snippet declares them', () => {
  expectAll('safe', [
    [
      'const options = { maxTurns: 10 };\nquery({ prompt, options })',
      'javascript',
    ],
    [
      'const base = { maxBudgetUsd: 2 };\nconst args = { prompt, options: { ...base } };\nquery(args)',
      'javascript',
    ],
    [
      'opts = ClaudeAgentOptions(max_turns=5)\nquery(prompt=p, options=opts)',
      'python',
    ],
    [
      'base = {"max_turns": 5}\nquery(prompt=p, options=ClaudeAgentOptions(**base))',
      'python',
    ],
  ]);
});

describe('classify reports a call whose cap it cannot find as undetermined, never as proof', () => {
  expectAll('undetermined', [
    ['query({ prompt, options })', 'javascript'],
    ['query(args)', 'javascript'],
    ['query({ prompt, options: buildOptions() })', 'javascript'],
    [
      'const options = { allowedTools: ["Read"] };\nquery({ prompt, options })',
      'javascript',
    ],
    ['query(prompt=p, options=opts)', 'python'],
    ['ClaudeSDKClient(opts)', 'python'],
  ]);
});

describe('classify reports a non-runtime or single-step call as invalid', () => {
  expectAll('invalid', [
    ['generateText({ model, tools, prompt })', 'javascript'],
    ['streamText({ model: openai("gpt-4"), tools })', 'javascript'],
    ['db.query("SELECT 1")', 'javascript'],
    ['function query({ prompt }) {}', 'javascript'],
    ['const x = 1', 'javascript'],
    ['', 'javascript'],
    ['result = session.query(User).all()', 'python'],
    ['def query(prompt):\n    return prompt', 'python'],
  ]);
});

describe('analyze only flags agent-SDK files', () => {
  it('flags an uncapped query loop in a Claude agent-SDK file', () => {
    strict.deepStrictEqual(
      sections(
        'app.ts',
        `${CLAUDE_SDK}for await (const m of query({ prompt: "hi" })) {}`
      ),
      [1, 0]
    );
  });

  it('passes a capped query call in a Claude agent-SDK file', () => {
    strict.deepStrictEqual(
      sections(
        'app.ts',
        `${CLAUDE_SDK}for await (const m of query({ prompt, options: { maxTurns: 4 } })) {}`
      ),
      [0, 0]
    );
  });

  it('does not flag a Vercel AI SDK tools call (single step by default)', () => {
    strict.deepStrictEqual(
      sections(
        'app.ts',
        'import { generateText } from "ai";\nawait generateText({ model, tools, prompt: "hi" });'
      ),
      [0, 0]
    );
  });

  it('flags an explicit cap removal in a python agent file', () => {
    const result = analyzeFor(
      'python',
      'from langchain.agents import AgentExecutor\nex = AgentExecutor(agent=a, tools=t, max_iterations=None)'
    );

    strict.strictEqual(result.findings.length, 1);
  });

  it('flags an explicit max_turns removal in a python agent file', () => {
    const result = analyzeFor(
      'python',
      'from agents import Runner\nawait Runner.run(agent, input, max_turns=None)'
    );

    strict.strictEqual(result.findings.length, 1);
  });

  it('passes a capped-by-default python agent call', () => {
    const result = analyzeFor(
      'python',
      'from langchain.agents import AgentExecutor\nex = AgentExecutor(agent=a, tools=t)'
    );

    strict.strictEqual(result.findings.length, 0);
  });

  it('ignores an explicit cap removal outside an agent file', () => {
    const result = analyzeFor('python', 'config = dict(max_iterations=None)');

    strict.strictEqual(result.findings.length, 0);
  });

  it('ignores a query call in a file with no agent SDK', () => {
    strict.deepStrictEqual(
      sections(
        'app.ts',
        'import { db } from "./db";\nawait query({ sql: "SELECT * FROM users" });'
      ),
      [0, 0]
    );
  });

  it('skips a file of an unknown extension', () => {
    strict.deepStrictEqual(sections('notes.txt', 'query({ prompt })'), [0, 0]);
  });
});

describe('analyze settles each call by what the file shows', () => {
  it('reads a cap the file declares in the options a call passes, instead of reporting the call', () => {
    strict.deepStrictEqual(
      sections(
        'app.ts',
        `${CLAUDE_SDK}const options = { maxTurns: 10 };\nfor await (const m of query({ prompt, options })) {}`
      ),
      [0, 0]
    );
  });

  it('leads a call whose options the file never declares to a manual check, never to a finding', () => {
    strict.deepStrictEqual(
      sections(
        'app.ts',
        `${CLAUDE_SDK}export const run = (prompt, options) => query({ prompt, options });`
      ),
      [0, 1]
    );
  });

  it('never lets the cap of the next call cover an uncapped one', () => {
    strict.deepStrictEqual(
      sections(
        'app.ts',
        `${CLAUDE_SDK}for await (const m of query({ prompt })) {}\nfor await (const m of query({ prompt, options: { maxTurns: 5 } })) {}`
      ),
      [1, 0]
    );
  });

  it('never reads a call written inside a string or a comment as a loop', () => {
    strict.deepStrictEqual(
      sections(
        'app.ts',
        `${CLAUDE_SDK}const usage = "for await (const m of query({ prompt }))";\n// query({ prompt })`
      ),
      [0, 0]
    );
  });

  it('flags a Claude agent SDK call in Python that sets no cap', () => {
    strict.deepStrictEqual(
      sections(
        'agent.py',
        `${CLAUDE_SDK_PYTHON}async def run(user_input):\n    async for message in query(prompt=user_input):\n        print(message)\n`
      ),
      [1, 0]
    );
  });
});
