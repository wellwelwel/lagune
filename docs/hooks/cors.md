# cors hook: Audit CORS origins

> Scan source for a bypassable CORS origin allowlist, or score a single origin value for over-permissive access, from the command line.

Canonical: https://lagune.ai/docs/hooks/cors
Last updated: 2026-12-12

The `cors` hook is the deterministic engine behind the [`http-request` specialization](https://lagune.ai/docs/catalog), and you can run it yourself. It works in two modes from one command: a **scan** that sweeps source for a **bypassable origin allowlist** (a host-validation regex an attacker host slips past), and a **score** that rates a single **CORS origin** value as `wildcard`, `null`, or `safe`.

## Scan a codebase

With no flag it scans the whole project.

**Whole project**

```bash
npx lagune read cors
```

**A directory**

```bash
npx lagune read cors --dir src/server
```

**A single file**

```bash
npx lagune read cors --file internal/auth/origin.go
```

It lists each bypassable allowlist under one header, grouped by file, and names every way an attacker host slips past it:

| Reason                            | Pattern                       | Value that passes                 |
| --------------------------------- | ----------------------------- | --------------------------------- |
| `greedy wildcard before the host` | `^https?://.+\.trusted\.com$` | `https://evil.io/x.trusted.com`   |
| `host open at the end`            | `^https://app\.example\.com`  | `https://app.example.com.evil.io` |
| `unescaped dot in the host`       | `^https://app.example.com$`   | `https://appxexample.com`         |

```text
Origin-allowlist patterns to review manually:

internal/auth/origin.go
  ^https?://.+\.trusted\.com (greedy wildcard before the host, host open at the end)
```

The host counts as closed when a `$`, a port, a path, or a group that requires one of them follows it. A call that matches the whole value, such as **Java**'s `matches` or **Python**'s `fullmatch`, closes it on its own. This is a review lead, not a closed finding: whether the regex gates a real trust decision is undecidable from the text, so a scan never changes the exit code. Read each and confirm the allowlist compares by full equality. When nothing is found, it prints a single line.

```bash
npx lagune read cors --dir src/clean
# => no bypassable origin allowlist found
```

## Score an origin

Pass each origin with `--origin`. The hook prints one word per origin and exits non-zero on any `wildcard` or `null`.

**One origin**

```bash
npx lagune read cors --origin '*'                       # => wildcard
npx lagune read cors --origin 'null'                    # => null
npx lagune read cors --origin 'https://app.example.com' # => safe
```

**Several origins**

Repeat `--origin` to score a whole allowlist in one call, one verdict per line, in order.

```bash
npx lagune read cors \
  --origin 'https://app.example.com' \
  --origin '*' \
  --origin 'null'
# => safe
# => wildcard
# => null
```

| Verdict    | Meaning                                                                          |
| ---------- | -------------------------------------------------------------------------------- |
| `safe`     | Not `*`, `null`, or a `*`-glob. It does not guarantee a well-formed origin.      |
| `wildcard` | `*`, a subdomain/host/port glob: any site (or a wide set) may read the response. |
| `null`     | The `null` origin, which sandboxed iframes and redirects can forge.              |

Only `safe` is an allow, and `--origin` is a value oracle: it judges the value, not the handler, so confirm the handler with the `http-request` specialization.

### CLI options

| Option     | Value       | Description                                                       |
| ---------- | ----------- | ----------------------------------------------------------------- |
| `--origin` | an origin   | Score one origin value. Repeat to score several, one per line.    |
| `--dir`    | a directory | Scope a scan to a directory. Repeats and combines with `--file`.  |
| `--file`   | a file      | Scope a scan to a single file. Repeats and combines with `--dir`. |

With no option it scans the whole project. `--origin` is the score mode and cannot be combined with `--dir` or `--file`.

### Choose what it scans

It leaves out what **Git** ignores. To leave out more, or to scan what **Git** ignores, give `cors` settings of its own:

```bash
npx lagune write add --ignore test/fixtures --checker cors
```

```json
{
  "checkers": {
    "cors": { "gitignore": false, "ignore": ["test/fixtures"] }
  }
}
```

[Configure the hooks](https://lagune.ai/docs/hooks/configure) covers every setting.

**What it does not cover**

The scan reads **bypassable regex** allowlists, and `--origin` scores origin **values**. Two source-level patterns stay out of reach: reflection of the request's `Origin` (the server echoes the incoming `Origin` back, or pairs it with credentials), and a permissive `endsWith`/substring allowlist. Recognize them in the code and treat them as the [`http-request` specialization](https://lagune.ai/docs/catalog) describes.

## Frequently Asked Questions

### Why is a null CORS origin dangerous?

Sandboxed iframes and some redirects send Origin: null, so an allowlist that trusts null grants those contexts read access. The cors hook flags it alongside the wildcard.

### How do I catch a bypassable CORS origin allowlist?

Run npx lagune read cors over the codebase. It flags a host-validation regex an attacker host slips past: a greedy wildcard before the trusted suffix, a host left open at the end so your-site.com.attacker.com passes, or an unescaped dot in the host.
