import type { AgentDialect, AgentRuntime } from '../../types/hooks/agent.js';
import type { LanguageId, LineRule } from '../../types/scan.js';
import { deepFreeze } from '../../core/collections.js';
import { isLanguageIn, languagesOf } from '../../core/scan/language.js';
import { javascriptTimeBounds, pythonTimeBounds } from './bounds.js';
import {
  javascriptCallCarriers,
  javascriptCarriesPrompt,
  javascriptValue,
  pythonCallCarriers,
  pythonCarriesPrompt,
  pythonValue,
} from './carriers.js';
import { blankTemplates } from './source.js';

const CLAUDE_AGENT_SDK_JAVASCRIPT =
  /(?:\bfrom\s{1,16}|\brequire\s{0,16}\(\s{0,16})["']@anthropic-ai\/claude-(?:agent|code)-sdk["']/;

const CLAUDE_AGENT_SDK_PYTHON =
  /(?:from|import)\s{1,16}claude_(?:agent|code)_sdk\b/;

const SDK_IMPORT: Partial<Record<LanguageId, RegExp>> = {
  javascript: CLAUDE_AGENT_SDK_JAVASCRIPT,
  python:
    /(?:from|import)\s{1,16}(?:langchain|langgraph|llama_index|crewai|autogen|agents|claude_agent_sdk|claude_code_sdk)\b/,
};

const MAX_TURNS_REMOVED =
  'agent with max_turns set to None or infinity: removes the turn limit, so the agent loop is unbounded (DoS / cost-burn)';

/** The Claude agent SDK runs its loop with no turn, budget, or time limit unless the call sets one */
const RUNTIMES: Partial<Record<LanguageId, readonly AgentRuntime[]>> =
  deepFreeze({
    javascript: [
      {
        imports: CLAUDE_AGENT_SDK_JAVASCRIPT,
        callees: [
          {
            pattern:
              /\bclaude\s{0,16}\.\s{0,16}query\s{0,16}\(|\.\s{0,16}query\s{0,16}\((?=\s{0,16}\{)|(?<![\w$.])(?<!\bfunction(?:\s{1,16}|\s{0,16}\*\s{0,16}))query\s{0,16}\((?=\s{0,16}[{A-Za-z_$])/g,
            takesPrompt: true,
          },
        ],
        uncapped:
          'agent runtime call without a step/turn/time/budget cap (maxTurns/maxBudgetUsd/abortController): DoS and cost-burn risk',
        undetermined:
          'agent runtime call whose options this file does not settle (passed in, declared more than once, or changed after their declaration): confirm a turn, budget, or time cap (maxTurns/maxBudgetUsd/abortController) reaches it',
        unreadable:
          'agent runtime call this hook cannot read to its closing bracket: confirm a turn, budget, or time cap (maxTurns/maxBudgetUsd/abortController) reaches it',
        reportedBy: null,
      },
    ],
    python: [
      {
        imports: CLAUDE_AGENT_SDK_PYTHON,
        callees: [
          {
            pattern:
              /(?<![\w.])(?<!\bdef\s{1,16})query\s{0,16}\(|\bclaude_(?:agent|code)_sdk\s{0,16}\.\s{0,16}query\s{0,16}\(/g,
            takesPrompt: true,
          },
          { pattern: /\bClaudeSDKClient\s{0,16}\(/g, takesPrompt: false },
        ],
        uncapped:
          'Claude agent SDK call with no effective max_turns or max_budget_usd: the agent loop is unbounded by default (DoS / cost-burn)',
        undetermined:
          'Claude agent SDK call whose options this file does not settle (passed in, declared more than once, or changed after their declaration): confirm max_turns or max_budget_usd reaches it',
        unreadable:
          'Claude agent SDK call this hook cannot read to its closing bracket: confirm max_turns or max_budget_usd reaches it',
        reportedBy: MAX_TURNS_REMOVED,
      },
    ],
  });

const unchanged = (content: string): string => content;

const DIALECTS: Partial<Record<LanguageId, AgentDialect>> = {
  javascript: {
    declarations:
      /(?<![\w$.])(?:const|let|var)\s{1,16}([A-Za-z_$][\w$]{0,128})\s{0,16}(?::[^=;]{0,256}?)?=(?![=>])\s{0,16}/g,
    writes: [
      /(?<![\w$.])(?<!\b(?:const|let|var)\s{1,16})([A-Za-z_$][\w$]{0,128})(?:\.[A-Za-z_$][\w$]{0,128}|\[[\w$"'. ]{0,256}\])?\s{0,16}(?:\*\*|<<|>>>?|&&|\|\||\?\?|[-+*/%&|^])?=(?![=>])/g,
      /\bObject\s{0,16}\.\s{0,16}assign\s{0,16}\(\s{0,16}([A-Za-z_$][\w$]{0,128})/g,
    ],
    structural: blankTemplates,
    callCarriers: javascriptCallCarriers,
    valueCarriers: javascriptValue,
    carriesPrompt: javascriptCarriesPrompt,
    timeBoundsOf: javascriptTimeBounds,
  },
  python: {
    declarations:
      /^[ \t]{0,64}([A-Za-z_]\w{0,128})[ \t]{0,16}(?::[^=\n]{0,256}?)?=(?!=)[ \t]{0,16}/gm,
    writes: [
      /(?<![\w.])([A-Za-z_]\w{0,128})(?:\.[A-Za-z_]\w{0,128}|\[[\w"'. ]{0,256}\])[ \t]{0,16}(?:\*\*|\/\/|<<|>>|[-+*/%&|^@])?=(?!=)/g,
      /\bsetattr\s{0,16}\(\s{0,16}([A-Za-z_]\w{0,128})/g,
      /(?<![\w.])([A-Za-z_]\w{0,128})\s{0,16}\.\s{0,16}(?:update|setdefault)\s{0,16}\(/g,
    ],
    structural: unchanged,
    callCarriers: pythonCallCarriers,
    valueCarriers: pythonValue,
    carriesPrompt: pythonCarriesPrompt,
    timeBoundsOf: pythonTimeBounds,
  },
};

/** The frameworks that cap their loop by default, where only turning the cap off is a finding */
const CAPPED_BY_DEFAULT: Partial<Record<LanguageId, RegExp>> = {
  python:
    /\bAgentExecutor\s{0,16}\(|\binitialize_agent\s{0,16}\(|\bcreate_(?:react|tool_calling|openai_tools|structured_chat)_agent\s{0,16}\(|\bCrew\s{0,16}\(|\bRunner\.run\w{0,8}\s{0,16}\(/,
};

/** Explicit removal of a default cap, by None or an infinite value */
const UNCAPPED_RULES: Partial<Record<LanguageId, LineRule[]>> = deepFreeze({
  python: [
    {
      regex:
        /\bmax_iterations\s{0,16}=\s{0,16}(?:None\b|math\s{0,16}\.\s{0,16}inf\b|float\s{0,16}\(\s{0,16}["']\+?[iI][nN][fF](?:[iI][nN][iI][tT][yY])?["']\s{0,16}\))/,
      detail:
        'agent with max_iterations set to None or infinity: removes the default step cap, so the tool loop is unbounded (DoS / cost-burn)',
    },
    {
      regex:
        /\bmax_execution_time\s{0,16}=\s{0,16}(?:None\b|math\s{0,16}\.\s{0,16}inf\b|float\s{0,16}\(\s{0,16}["']\+?[iI][nN][fF](?:[iI][nN][iI][tT][yY])?["']\s{0,16}\))/,
      detail:
        'agent with max_execution_time set to None or infinity: removes the time bound on the loop (a step cap, if set, still applies)',
    },
    {
      regex:
        /\bmax_iter\s{0,16}=\s{0,16}(?:None\b|math\s{0,16}\.\s{0,16}inf\b|float\s{0,16}\(\s{0,16}["']\+?[iI][nN][fF](?:[iI][nN][iI][tT][yY])?["']\s{0,16}\))/,
      detail:
        'agent with max_iter set to None or infinity: removes the default iteration cap, so the loop is unbounded',
    },
    {
      regex:
        /\bmax_turns\s{0,16}=\s{0,16}(?:None\b|math\s{0,16}\.\s{0,16}inf\b|float\s{0,16}\(\s{0,16}["']\+?[iI][nN][fF](?:[iI][nN][iI][tT][yY])?["']\s{0,16}\))/,
      detail: MAX_TURNS_REMOVED,
    },
  ],
});

export const SUPPORTED_LANGUAGES = languagesOf(SDK_IMPORT);

export const isSupportedLanguage = isLanguageIn(SUPPORTED_LANGUAGES);

export const sdkImportOf = (language: LanguageId): RegExp | null =>
  SDK_IMPORT[language] ?? null;

export const runtimesOf = (language: LanguageId): readonly AgentRuntime[] =>
  RUNTIMES[language] ?? [];

export const dialectOf = (language: LanguageId): AgentDialect | null =>
  DIALECTS[language] ?? null;

export const cappedByDefaultOf = (language: LanguageId): RegExp | null =>
  CAPPED_BY_DEFAULT[language] ?? null;

export const uncappedRulesOf = (language: LanguageId): LineRule[] =>
  UNCAPPED_RULES[language] ?? [];
