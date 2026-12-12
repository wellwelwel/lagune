# agent hook: Detect uncapped agent loops

> Sweep a codebase for agent/LLM calls with no step or time cap, or score a single call, from the command line.

Canonical: https://lagune.ai/docs/hooks/agent
Last updated: 2026-12-12

The `agent` hook flags **agent runtimes that loop with no turn, budget, or time cap**, the runaway-autonomy hole that turns a crafted input into unbounded cost or prompt-injection escalation. It is **language-aware**, covering the two agent-framework ecosystems: **JavaScript** (the **Claude** agent SDK `query` runtime) and **Python** (the **Claude** agent SDK, **LangChain**, **LangGraph**, **CrewAI**, **OpenAI Agents**). It is the deterministic engine behind the [`llm` specialization](https://lagune.ai/docs/catalog), which you can run yourself in **scan** or **check** mode.

## Run it

**Scan the codebase**

```bash
npx lagune read agent                # scans the whole project
npx lagune read agent --dir src/ai   # scans a directory
npx lagune read agent --file chat.ts # scans a single file
```

**Check a call**

```bash
npx lagune read agent --lang javascript --pattern 'query({ prompt })'                           # => uncapped
npx lagune read agent --lang javascript --pattern 'query({ prompt, options: { maxTurns: 5 } })' # => safe
npx lagune read agent --lang javascript --pattern 'query({ prompt, options })'                  # => undetermined
npx lagune read agent --lang python --pattern 'AgentExecutor(agent=a, max_iterations=None)'     # => uncapped
```

Every line under **Uncapped agent loops found** is a loop the code proves unbounded, in a file that imports an agent SDK: a **Claude** agent SDK call, in **JavaScript** or **Python**, whose options set no turn, budget, or time cap, since that runtime has none by default, or an explicit removal of a framework's default cap, such as `max_iterations=None` or an infinite value (**Python**, capped by default). Either exits non-zero. A cap of `0`, `Infinity`, `null`, or `undefined` caps nothing, and neither does one inside a hook, a subagent, or a callback. In **Python**, a `with` block under `asyncio.timeout`, `asyncio.timeout_at`, `anyio.fail_after`, or `anyio.move_on_after` caps the calls inside it in time. When a call takes its options from a variable, the hook reads every value the file gives it: a cap in each settles the call, and literal options with none, never changed afterwards, prove it uncapped. A call it cannot settle that way, or cannot read to its closing bracket, is listed under **Agent loops to review manually**, a lead that never fails the run. The **Vercel** AI SDK `generateText`/`streamText` default to a single step (`stopWhen: stepCountIs(1)`), so a bare call there cannot loop and is not flagged, and a database or **GraphQL** client's `query(...)` is never mistaken for an agent call. A clean run prints `no uncapped agent loops found`.

## How to read the verdict

| Verdict        | Meaning                                                                                                                                                                                              |
| -------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `uncapped`     | A **Claude** agent SDK call whose options, in its arguments or declared in the snippet and never changed, set no cap, or an explicit cap removal (`None` or infinity, **Python**).                   |
| `safe`         | A call that sets a cap, in its arguments, in what the snippet declares for them, or by a block that bounds it in time (**Python**), a single-step generation, or a capped-by-default framework call. |
| `undetermined` | A call whose options the snippet does not settle (passed in, declared more than once, or changed after their declaration), or one it cannot read to its closing bracket.                             |
| `invalid`      | The snippet contains no recognizable agent call to judge.                                                                                                                                            |

### CLI options

| Option      | Value          | Description                                                       |
| ----------- | -------------- | ----------------------------------------------------------------- |
| `--pattern` | a code snippet | Check one call. Repeat to check several, one verdict per line.    |
| `--lang`    | a language     | Required with `--pattern`: `javascript` or `python`.              |
| `--dir`     | a directory    | Scope a scan to a directory. Repeats and combines with `--file`.  |
| `--file`    | a file         | Scope a scan to a single file. Repeats and combines with `--dir`. |

With no option it scans the whole project. `--pattern` needs `--lang` and cannot be combined with `--dir` or `--file`.

### Choose what it scans

It leaves out what **Git** ignores. To leave out more, or to scan what **Git** ignores, give `agent` settings of its own:

```bash
npx lagune write add --ignore test/fixtures --checker agent
```

```json
{
  "checkers": {
    "agent": { "gitignore": false, "ignore": ["test/fixtures"] }
  }
}
```

[Configure the hooks](https://lagune.ai/docs/hooks/configure) covers every setting.

**Best-effort, not exhaustive**

A hand-rolled agent loop, in any language, is beyond a static scan. Treat this as a strong floor, not a complete inventory.

**Tip**

The hook decides only the cap: capability scoping, trust mixing, and authorization are judgment the [`llm` specialization](https://lagune.ai/docs/catalog) still covers.

## Frequently Asked Questions

### Why cap an agent loop?

An uncapped agent can be driven into unbounded recursion, cost, or prompt-injection escalation. Setting maxTurns, maxBudgetUsd, or an abortController (max_turns or max_budget_usd in Python) bounds it, and the agent hook flags a query runtime call that sets none.
