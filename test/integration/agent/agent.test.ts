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

describe('classify reports a call whose only cap sits inside a nested setting as uncapped', () => {
  expectAll('uncapped', [
    [
      'query({ prompt, options: { canUseTool: async (name, input, { signal }) => allow(signal) } })',
      'javascript',
    ],
    [
      'query({ prompt, options: { hooks: { PreToolUse: [{ hooks: [audit], timeout: 30 }] } } })',
      'javascript',
    ],
    [
      'query({ prompt, options: { agents: { reviewer: { prompt: "r", maxTurns: 3 } } } })',
      'javascript',
    ],
    ['query({ prompt: "Fix the flaky test (timeout: 5s)" })', 'javascript'],
    [
      'query(prompt=p, options=ClaudeAgentOptions(agents={"r": AgentDefinition(prompt="r", max_turns=3)}))',
      'python',
    ],
  ]);
});

describe('classify proves a call uncapped when the options the snippet declares for it hold no cap and never change', () => {
  expectAll('uncapped', [
    [
      'const options = { allowedTools: ["Read"] };\nquery({ prompt, options })',
      'javascript',
    ],
    [
      'const options = { maxTurns: 0 };\nquery({ prompt, options })',
      'javascript',
    ],
    [
      'opts = ClaudeAgentOptions(allowed_tools=["Read"])\nquery(prompt=p, options=opts)',
      'python',
    ],
  ]);
});

describe('classify reads a module-qualified Claude agent SDK call in Python like an imported one', () => {
  expectAll('uncapped', [
    ['claude_agent_sdk.query(prompt=p)', 'python'],
    ['claude_agent_sdk.ClaudeSDKClient()', 'python'],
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
      'const options = { allowedTools: ["Read"] };\noptions.maxTurns = limit;\nquery({ prompt, options })',
      'javascript',
    ],
    ['query({ prompt, options: { maxTurns: 3 }', 'javascript'],
    ['query(prompt=p, options=opts)', 'python'],
    ['ClaudeSDKClient(opts)', 'python'],
    [
      'opts = ClaudeAgentOptions(allowed_tools=["Read"])\nopts.max_turns = limit\nquery(prompt=p, options=opts)',
      'python',
    ],
  ]);
});

describe('classify reports a non-runtime or single-step call as invalid', () => {
  expectAll('invalid', [
    ['generateText({ model, tools, prompt })', 'javascript'],
    ['streamText({ model: openai("gpt-4"), tools })', 'javascript'],
    ['db.query("SELECT 1")', 'javascript'],
    ['pool.query({ text: "SELECT 1", values: [id] })', 'javascript'],
    ['apollo.query({ query: GET_ISSUE, variables: { id } })', 'javascript'],
    ['query(sql, [id])', 'javascript'],
    ['function query({ prompt }) {}', 'javascript'],
    [
      'class Agent { query({ prompt }) { return run({ prompt }); } }',
      'javascript',
    ],
    ['query("SELECT count(*) FROM orders")', 'python'],
    ['query(sql, order_id)', 'python'],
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

  it('never lets one capped declaration of a name cover another that sets no cap', () => {
    strict.deepStrictEqual(
      sections(
        'app.ts',
        `${CLAUDE_SDK}const a = async (prompt) => {\n  const options = { maxTurns: 3 };\n  for await (const m of query({ prompt, options })) {}\n};\nconst b = async (prompt) => {\n  const options = { allowedTools: ["Bash"] };\n  for await (const m of query({ prompt, options })) {}\n};`
      ),
      [0, 1]
    );
  });

  it('never reads a keyword argument laid on its own line as a declaration of the name', () => {
    strict.deepStrictEqual(
      sections(
        'agent.py',
        `${CLAUDE_SDK_PYTHON}async def a(text):\n    async for m in query(\n        prompt=text,\n        options=ClaudeAgentOptions(max_turns=3),\n    ):\n        print(m)\n\nasync def b(prompt, options):\n    async for m in query(prompt=prompt, options=options):\n        print(m)\n`
      ),
      [0, 1]
    );
  });

  it('reads a call whose prompt is a template literal spanning lines', () => {
    const prompt =
      'prompt: `Answer in order:\n1) correctness\n2) security\n${diff}`';

    strict.deepStrictEqual(
      [
        sections(
          'app.ts',
          `${CLAUDE_SDK}for await (const m of query({ ${prompt}, options: { maxTurns: 5 } })) {}`
        ),
        sections(
          'app.ts',
          `${CLAUDE_SDK}for await (const m of query({ ${prompt}, options: { allowedTools: ["Bash"] } })) {}`
        ),
      ],
      [
        [0, 0],
        [1, 0],
      ]
    );
  });

  it('reads a Python call inside a block that bounds it in time as capped, and only that call', () => {
    strict.deepStrictEqual(
      [
        sections(
          'agent.py',
          `${CLAUDE_SDK_PYTHON}async def run(p):\n    async with asyncio.timeout(120):\n        async for m in query(prompt=p):\n            print(m)\n`
        ),
        sections(
          'agent.py',
          `${CLAUDE_SDK_PYTHON}async def run(p):\n    with anyio.fail_after(120):\n        await warm_up()\n    async for m in query(prompt=p):\n        print(m)\n`
        ),
      ],
      [
        [0, 0],
        [1, 0],
      ]
    );
  });

  it('reports a Python call that turns its turn limit off once', () => {
    strict.strictEqual(
      analyzeFor(
        'python',
        `${CLAUDE_SDK_PYTHON}query(prompt=p, options=ClaudeAgentOptions(max_turns=None))`
      ).findings.length,
      1
    );
  });
});
