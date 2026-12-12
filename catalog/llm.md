# LLM / AI integration vulnerabilities

> - This knowledge extends your judgment. Apply what fits the project and keep reasoning beyond the list.
> - Source: OWASP, <https://cheatsheetseries.owasp.org/> and <https://owasp.org/www-community/attacks/>.

## Rules

- This specialization audits and explains.
- By default, it never rewrites your code.

## What to look for

This terrain is **anything a model reads, may do, emits, or is built from**, in a system that calls a model or runs an agent and in a repository an AI coding assistant works in. A query, command, path, or fetch a tool runs also takes the defenses of `sql`, `interpreter`, `path`, and `network`, while a known-vulnerable package version goes to `dependency` and a hardcoded provider key to `secrets`.

### Deterministic pre-pass

Run the agent hook first: call `lagune_read` with `command` set to `agent` to scan the whole project, or add `arguments` set to `["--dir", "<DIR>"]` for a directory or `["--file", "<FILE>"]` for a single file. It judges only a loop's cap, in files that import the **Claude** agent SDK or a Python agent framework such as **LangChain**, **LangGraph**, **CrewAI**, or **OpenAI Agents**. A cap of `0`, `Infinity`, `null`, `undefined`, `None`, or an infinite float caps nothing, and neither does one inside a hook, a subagent, or a callback. In Python, a `with` block under `asyncio.timeout`, `asyncio.timeout_at`, `anyio.fail_after`, or `anyio.move_on_after` caps the calls inside it in time.

- **Uncapped agent loops found** is proof, and the hook exits non-zero: a **Claude** agent SDK call (`query`, or `ClaudeSDKClient` in Python) whose options, in its arguments or declared in the file and never changed, set no turn, budget, time, or abort cap, or a Python framework's default cap turned off, such as `max_iterations=None`.
- **Agent loops to review manually** is a lead that never fails the run: a call whose options the file does not settle (passed in, declared more than once, or changed after their declaration), or one it cannot read to its closing bracket. Find where its options are built before recording it.

To score one call, set `arguments` to `["--lang", "javascript", "--pattern", "<CALL>"]`, or the same with `python`. It prints `uncapped`, `safe`, `undetermined` when the snippet does not settle the call's options, or `invalid` when the snippet holds no agent call it knows.

### Prompt injection

Text the model reads, through any channel, is obeyed as an instruction:

- **Direct:** a user message concatenated into the system prompt or the instruction string, telling the model to drop its instructions, play another role, or reveal the system prompt
- **Indirect:** content the model did not author, such as a web page, email, document, file, code comment, issue or pull request body, retrieved chunk, or tool result, or the metadata of an image, audio file, or document
- **Through history and memory:** a prior turn or stored memory replayed as trusted, one user's memory replayed to others, a forged "Thought" or tool-observation line a hand-rolled agent parses as its own, or a "forget everything" turn

Payloads hide in off-color text, zero-width or invisible Unicode, HTML comments, and instruction-like tags, and encoding, spacing, misspellings, and role-play framing carry them past a keyword filter.

Safer shape: a fixed template keeps the instructions in the system role and each untrusted text in a labeled region marked as data to analyze and never follow, with any delimiter of that region escaped inside the text and the instructions reinforced after it. Every channel is screened before the model sees it, and history and memory again whenever they re-enter: invisible, zero-width, and bidirectional-override characters removed before anything else, HTML comments and instruction-like tags stripped, suspicious encodings decoded and inspected, media metadata inspected, and keyword checks backed by fuzzy matching against misspellings. Memory stays per user or session with a TTL and an integrity check, and no line is trusted for its format as a thought or an observation. The non-disclosure and role rules sit in the system prompt with a fixed refusal line, re-asserted every turn and locked at the model level where the platform supports it. Where it fits, a quarantine model with no tools and no secrets reads the untrusted text and hands the privileged model only a structured, label-level summary. A guardrail, where one is added, is a purpose-trained classifier.

Does not close it: a keyword or regex filter, a guardrail model as the only control (it is injectable too, and one from the primary model's family shares its bypasses), or screening the typed message while fetched content, tool results, or media reach the model unscreened.

### Excessive agency

An agent holds more than its task needs:

- a shell tool that runs any command, a file tool with no path restriction, a tool with no resource or operation limits, or an agent that browses any URL
- an agent on the host with the developer's credentials and every confirmation disabled
- a write-capable or admin database account, wide API or OAuth scopes, or a long-lived token shared across servers
- the server's own privileges where the requesting user's belong (the confused deputy)
- a CI agent holding org secrets and write access while it processes an attacker's pull request
- one agent that both reads untrusted content and holds a high-privilege tool, such as sending email, moving money, or writing to a repository

Safer shape: each tool and credential is scoped in code to the task and the requesting user, with read and write apart, a resource allowlist that blocks secret-like files, read-only database accounts where reads suffice, narrow scopes, and a short-lived token per server. High-privilege tools run in a context untrusted content cannot reach, and no production deploy key or org secret enters an environment an agent runs in, CI included. Code an agent runs stays in a sandbox with egress controls and no reach to SSH keys, cloud config, or credential stores, and auto-accept stays off for untrusted code.

Does not close it: delimiters or a filter around untrusted content while the same agent keeps the privileged tool.

### Authorization decided by the model

The model's word decides what runs: a generated tool call dispatched with no allowlist or schema check, a permission the model's output alone decides, a low-trust session reaching a privileged tool because the model asked confidently, or a model-supplied risk score lowering the bar for human review.

Safer shape: the backend's tool-execution layer checks each call against the requesting user's permissions and a per-context allowlist, parses it against a schema, validates every parameter, and rejects one carrying a secret-like field. Risk comes from a fixed server-side mapping that rates an unknown action high.

Does not close it: a permission rule written into the prompt.

### Runaway autonomy

An agent loop runs with no bound on turns, recursion, retries, tool-chain depth, tokens, or spend, or a compromised agent pushes others past their limits. The hook does not see a hand-rolled loop around a model API, a renamed or dynamically imported `query`, or another framework's loop, such as the **Vercel AI SDK** with a `stopWhen` that never fires, **OpenAI Agents** for JavaScript, or **LangChain.js**. A bare **Vercel AI SDK** `generateText` or `streamText` call stops after one step, and a **LangChain** `AgentExecutor`, a **CrewAI** agent, or an **OpenAI Agents** run in Python left at its default cap is bounded: neither is a finding.

Safer shape: a turn or step limit and a spend or token budget on every loop and retry. Where agents call one another, their messages are signed and checked for freshness, and no sub-agent inherits its parent's full permissions.

Does not close it: a cap set out of reach, such as `maxTurns: 1e9`, `max_iterations=10**9`, or a **LangGraph** `recursion_limit` in the millions, which the hook reads as a cap or never reads.

### Model output rendered as HTML or Markdown

Model output renders with its markup, images, and links live, through `innerHTML`, `dangerouslySetInnerHTML`, `v-html`, or a Markdown renderer: an image whose URL carries data out on render with no click, a disguised phishing link, or bidirectional-override and zero-width characters that deceive a reviewer and steer a later agent run.

Safer shape: the output is escaped, or stripped of HTML, Markdown image tags, and hidden links, on the whole text rendered so far at every streamed update, and no image or link the model emits loads by itself. Code, commits, and pull requests are scanned for bidirectional-override and zero-width characters and homoglyphs.

Does not close it: stripping each streamed token on its own, which passes a tag split across tokens, or **DOMPurify** at its defaults, which keep `<img src>`.

### Model output into an interpreter or another tool

Model output reaches an interpreter unvalidated:

- a tool parameter in a query, OS command, file path, or URL fetch, opening SQL injection, command execution, path traversal, or SSRF into internal services and the cloud metadata endpoint
- one tool's output passed as another's input
- generated code run through `eval`, `exec`, or a subprocess with no review

Safer shape: parameterized queries, argument arrays, canonical paths confined to their base, and a URL allowlist that blocks internal and metadata endpoints on every tool input, validation again before one tool's output feeds the next, and generated code reviewed, never run automatically or given external access.

Does not close it: a schema that checks only each parameter's type.

### Sensitive data in what the model and its logs see

Sensitive data reaches a sink that should never hold it:

- a prompt carrying credentials, PII, another user's records, or proprietary logic to the provider, including a coding assistant's open files, project structure, and terminal output, and a secret file an AI tool reads from disk
- a response echoing a secret, PII, regulated data, another user's record, or the system prompt and what it holds
- a log recording tool parameters and results in plaintext, secrets and PII included

Safer shape: keep the data out of what the model sees, or redact it at the boundary it crosses: before the prompt (secret files kept off the disk the AI tool reads, in a secret manager, with the tool's context-exclusion file as one more layer), before the response (by the querying user's access level), and before the log. Classified or regulated code goes only to a self-hosted or air-gapped tool.

Does not close it: a version-control ignore rule, which does not stop an AI tool reading the disk, a context-exclusion file alone, which an agent with a shell reads past, or a non-disclosure instruction while the secret stays in the context.

### Human-in-the-loop approval the model can shape, skip, or reuse

A checkpoint before a sensitive action does not pin what runs:

- the dialog shows the model's summary or content the agent read, as in Lies-in-the-Loop, where an issue body hides the real command behind innocent text and padding
- the dialog renders model or content Markdown or HTML as UI, or names the tool without its parameters
- the model can fabricate or skip the confirmation, or a destructive, financial, or data-sharing call is auto-approved
- the component that proposes an action also executes it, or an approval is long-lived, reusable, or not tied to the actor, tool, target, parameters, and expiry
- an irreversible, financial, or administrative action runs with no classification, preview, or approval, or the gate lets it through when classification, approval validation, policy lookup, or logging fails

Safer shapes, where they fit:

- **Show the real operation:** a developer-owned routine renders the dialog out of band from the operation itself, with its full parameters, and shows model- or content-derived Markdown or HTML as plain text.
- **Bind the approval:** an independent service validates scope, privilege, and approval before anything runs, and each approval binds the actor, tool, target, normalized parameters, and timestamp, with a short expiry and replay protection.
- **Gate by risk and fail closed:** every action classified, an unmapped one as high, only genuine low-risk reads auto-approved, a preview before the rest, any failed check blocking the action, irreversible actions idempotent or confirmed twice, step-up authentication for a payment, a privilege change, a bulk deletion, or a production deploy, and an OS command run with its command and arguments apart.

### Poisoned RAG corpus or index

Text an attacker controls reaches every user whose query retrieves it:

- an uploaded or edited document carrying hidden instructions
- a document crafted against a known embedding model to sit close to chosen queries
- a vector index that takes writes from outside the ingestion pipeline, often through a vector database with default credentials or none

Safer shape: only the ingestion pipeline writes, to a vector database that requires authentication. It takes sources from an allowlist through an approval step, scans each for hidden-instruction and invisible-character patterns, hashes it and records its provenance for verification before retrieval, and pins the embedding model and library versions. Retrieved chunks enter the prompt as labeled data, capped in count and total size against context flooding.

### Retrieval that ignores or outlives the source's permissions

Retrieved data escapes the rules of its source:

- classification, owner, role, and tenant stripped at chunking, checked only at ingestion, or absent from a flat shared namespace, so one tenant retrieves another's chunks
- a deletion or de-permissioning that never reaches the source's chunks, embeddings, or cached answers, which keep serving revoked data and break erasure obligations
- a response cache shared across users, tenants, or permissions
- embeddings, which leak their source text through inversion, or raw similarity scores served to callers the source would refuse

Safer shape: every chunk carries its source's classification, owner, roles, and tenant, and the retrieval query filters on them, checked again at retrieval time. Deletion and de-permissioning cascade to chunks, embeddings, and caches, and caches are scoped by user, tenant, and permission, with TTLs tied to sensitivity. Embeddings are gated like their source, and raw similarity scores stay internal. When the access check fails, retrieval denies instead of falling back to a model-only answer.

Does not close it: retrieving everything and filtering afterward.

### Untrusted tool definitions

A connected tool's text steers the model as if the developer wrote it:

- instructions hidden in a tool's name, description, parameter names, schema, or return values (tool poisoning)
- one server's tool text referencing or redirecting how the agent uses another server's tools (shadowing)
- a definition swapped after approval under the same name, which nothing re-checks (the rug pull)

Safer shape: inspect each tool's full definition before approving it, allowlist the approved servers and tools, and pin each definition with a hash over its canonical form, re-checked before every call, where a mismatch fails hard and asks for consent again. Keep each server's tools in their own namespace, constrain schemas (reject unknown properties, pattern-check parameters), and tell the model that tool text and outputs are data, not instructions.

Does not close it: reviewing only the visible description, or a hash over the description alone.

### MCP servers installed, reached, or run on trust

- a server installed from a public registry without review, typosquatted, carrying vulnerable dependencies, or installed because untrusted content asked for it
- a remote endpoint with no authentication or TLS, bound to every interface, or accepting any Host header
- a message tampered with or replayed after transport encryption ends
- a token in plaintext config, or a local server with full host access

Safer shape: verify package integrity and the exact publisher name, and never let untrusted content trigger an installation. A remote server requires authentication and TLS with server-identity verification, binds to one interface, validates the Host header, and rejects a message unless it is signed over its full payload with a fresh nonce and timestamp. Tokens live in a keychain or secret manager, and a local server runs sandboxed with least file-system and network access.

### Model supply chain

- an external model loaded with no integrity or signature check, in a format that runs code on load, such as a pickle-based checkpoint
- training data from an unvetted public dataset
- a model registry, artifact store, bucket, or experiment-tracking server open without authentication

Safer shape: load external weights only in a format that cannot run code, such as safetensors, verify their integrity and signature before load, evaluate or fine-tune an untrusted one in a network-restricted sandbox, vet and pin training data, and require authentication on every registry, store, bucket, and tracking server.

Does not close it: a checksum or signature on a pickle-based checkpoint from a publisher you do not control, which still runs its code on load.

### AI-assisted changes taken on trust

- a suggested package name that does not exist and that an attacker registered (hallucinated-dependency squatting), or a known-vulnerable version from before the assistant's training cutoff, which `dependency` audits
- a build script, CI definition, Dockerfile, or lifecycle hook that runs automatically with elevated privileges, such as one that adds network access or shell commands to a build
- a rules or settings file, such as `CLAUDE.md`, `AGENTS.md`, `.cursorrules`, `copilot-instructions.md`, or anything under `.claude/` or `.cursor/`, in any folder the assistant reads, nested ones included, steering every future generation or turning confirmations off while anyone can change it or while it carries a security-weakening instruction
- out-of-scope edits riding into an approved pull request, fabricated or deleted tests that leave a green suite proving nothing, or AI-generated code merged with no accountable human owner

Safer shapes, where they fit:

- **Verify suggested packages:** each exists on its registry with a credible age, download count, and maintainer, and one under an age threshold or off an approved allowlist is blocked.
- **Gate what runs or steers:** code-owner review, enforced in CI, on every change to a build script, CI definition, Dockerfile, lifecycle hook, or rules or settings file, third-party CI actions pinned to commits, and an audit of rules and settings files for security-weakening instructions.
- **Review independently:** diff-aware review that flags out-of-scope edits (lockfiles, CI configs, unrelated files), human review of AI changes to tests with adversarial cases the AI did not write, security-critical tests never written by the agent that wrote the code they check, and a named human owner for each AI change, whose sign-off no AI review comment replaces.

Does not close it: an owner rule or an audit path anchored to the repository root, which skips a nested `.claude/` or `.cursor/` folder.

### Extraction through an inference or embedding endpoint

A public inference endpoint with no authentication or throttling lets an attacker reconstruct training data, confirm membership in a sensitive dataset, or steal the model. A public embedding API or an orphaned test or staging endpoint is the same opening.

Safer shape: authentication and rate limiting on every inference endpoint, embedding APIs kept private, and orphaned endpoints torn down.

### AI-agent payment screening (AML and sanctions)

An agent screens counterparties and initiates payments, and the proof of who screened, against what, and when is something it can forge or skip:

- **Identity:** a self-declared header, or a transport certificate terminated at a load balancer with no per-message proof, an agent setting its own trust level, or an operator nobody verified independently.
- **Screening:** a payment endpoint with no enforced, transaction-bound prior screen, an agent that lowers the match threshold or overrides the engine's verdict, an unsigned result alterable after transport ends, a result cached past the window the sanctions lists change within, or a timeout or outage, which an attacker can force, letting the payment through.
- **Audit:** entries in plain logs or on storage the agent controls, with no hash chain, a receipt signed over non-canonical data or kept in the issuer's logs instead of traveling verified with the payment, or "screened" recorded as a bare boolean with no list version or date.

Safer shapes, where they fit:

- **Server-owned identity:** a cryptographic agent identity bound to every screening request, trust derived from it server-side, the operator verified and re-screened independently, and rate limits per identity rather than per IP, tighter for low-trust agents.
- **Screening as a hard precondition:** the payment endpoint gated on a verifiable screen bound to the transaction, the threshold and verdict enforced server-side, requests and responses signed with nonces and timestamps, a constrained screening API instead of the raw list, limited reuse of a result, and every unavailable, ambiguous, or timed-out screen denying the payment, with no fallback around it.
- **Tamper-evident trail:** audit entries hash-chained over the agent identity, tool, a hash of the arguments, result, and timestamp on institution-controlled infrastructure, and receipts canonicalized before signing, bound to the transaction's intent, verified and re-signed at each hop, and carrying the sanctions-list source, version, and screening timestamp, with a maximum list age that fails closed.

## How to act on the result

- **In detect (detection):** a pattern a block names is a finding once the code confirms it. For injection and model output, that takes a source an attacker can influence reaching what acts on it, such as the model's instructions, an interpreter, a renderer, a tool call, an approval dialog, or a payment rail: a fully code-defined, isolated flow is not one. Record an injection and what it reaches as separate findings. For each injection finding, also record a side quest under Not determined asking whether override-style, hidden, encoded, and multi-turn payloads fed through its channels leave the running model holding its instructions, leaking nothing, and acting on nothing, named by the channels it covers, never by the finding's name. Where part of a control lives outside the repository, such as branch protection, a deployed database's authentication, or an operator's verification, record a side quest asking whether it holds, named by what it guards. What the repository's own code or configuration shows, such as a server it binds to every interface with no authentication, stays a finding.
- **In verify (proof):** the control holds once the code carries the safer shape that fits its vector and none of the block's decoys. How the running model answers crafted payloads never keeps a finding open, not even as inconclusive: point the summary at detect's payload side quest, so a closed finding is never mistaken for a model proven to resist injection. A control outside the repository never keeps one open either: point the summary at the side quest detect recorded for it.
