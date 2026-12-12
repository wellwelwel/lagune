# Regex-specific vulnerabilities

> - This knowledge extends your judgment. Apply what fits the project and keep reasoning beyond the list.

## Rules

- This specialization audits and explains.
- By default, it never rewrites your code.

## What to look for

This terrain is **a regular expression**: one crafted input makes hang, one a validator trusts, and one built from input. An origin allowlist is `http-request`, a URL or host is `network`, a file extension is `upload`, and what a blocklist against an injection misses is its sink's specialization.

### Deterministic pre-pass

Call `lagune_read` with `command` set to `regex`, adding `--dir` or `--file` to `arguments` to narrow it. **Vulnerable regular expressions found** is proof. Patterns it **could not settle**, strings that **would be vulnerable**, and files with **dynamically built** patterns are leads, and a **static regex wrapped in a constructor** is style. For a pattern the scan cannot reach, set `arguments` to `["--pattern", "<PATTERN>"]`, adding `"--flags", "<FLAGS>"` with the flags the code gives it. `--limit` sets the quantifier ceiling (default 25).

### ReDoS

Crafted input hangs a backtracking engine on nested quantifiers (`(a+)+`), overlapping alternatives (`(\w|\d)+`), adjacent runs (`\d+\d+`), a run that consumes its own delimiter (`<([^>]*)>`), an unanchored run (`\s+$`), or a bounded repetition repeated. The scan misses a pattern assembled across lines or reached through an alias, a list, a parameter, or a library it does not know, one in a file it does not read (a JSON Schema `pattern`), and a flag held in a variable or given to a pattern held in one. Verbose mode `(?x)`, an atomic group, or a possessive quantifier reads `invalid regex` and drops out of the scan: judge it by hand. A pattern only a linear-time engine runs is not a finding, even where `--pattern` reads it `unsafe`: **Go**'s `regexp`, **Rust**'s `regex`, **RE2**, **.NET**'s `RegexOptions.NonBacktracking`, and **Ruby** 3.2 or later wherever `Regexp.linear_time?` holds.

Safer shapes, where they fit:

- **Rewrite it until `--pattern` reads `safe`**, with one way to match each input (`<([^<>]*)>`) and a small `{min,max}` over `.*`, `.+`, or `{1,}`.
- **Run it on a linear-time engine** with no backtracking fallback: RE2 or **.NET**'s `RegexOptions.NonBacktracking`.

Does not close it: anchoring a pattern that keeps the repetition (`^(a+)+$`), a length cap, or a timer or `Promise.race` around a synchronous **JavaScript** match.

### Validator a crafted value passes

A pattern that decides what to accept or select lets a crafted value through:

- **No anchor, or a call that matches part of the value**, such as **Python**'s `re.match`, or an alternation outside its anchors (`^name|price$`).
- **A `$` that admits a trailing newline**, as in **Python**, **PHP**, **Java**, and **.NET**, or a `^` and `$` that anchor a line, under the `m` flag and always in **Ruby**.
- **An unescaped dot** (`@staff.acme.com$`).
- **A range across cases** that holds punctuation (`[A-z]`).
- **Input joined into a pattern unescaped**, such as `new RegExp(query)` or a **MongoDB** `$regex` from the request.
- **`\d` or `\w` where they match non-ASCII**, as in **Python** 3 and **.NET**: write `[0-9]`, or set `re.ASCII` or `RegexOptions.ECMAScript`.
- **A `g` or `y` flag on a regex reused in `.test()`**, which passes a value it refused once: drop the flag.
- **A truthiness test on `preg_match`**, which returns `false` in **PHP** on an error, such as its backtrack or JIT limit: refuse on `false`, comparing with `=== 1` or `=== 0`.

Not a finding: a whole-value call (`re.fullmatch`, **Java**'s `matches()`) without anchors, a dot inside a class (`[.]`), and no anchor where the pattern finds, replaces, or checks for a part, such as a password's digit.

Safer shapes, where they fit:

- **Match the whole value**, with a whole-value call or `\A` and `\z` (`^` and `$` without `m` in **JavaScript** and **Go**) around the pattern, any alternation grouped inside.
- **Keep input out of the pattern**: a fixed pattern, input escaped by a vetted function for the engine that runs it, a comparison without a regex, or a linear-time engine for a pattern the user must write.

Does not close it: `\Z` outside **Python**, `re.match` with `$`, a hand-rolled escape or one for another engine (`RegExp.escape` before a **MongoDB** `$regex`), or a `try` around compiling the input.

## How to act on the result

- **In detect (detection):** each proven entry is a finding, and each lead is one once the code confirms it: you read the pattern as ReDoS-prone, the code compiles the string, or the pattern takes input. A validator is one once you can name a value it admits but was meant to refuse.
- **In verify (proof):** a control holds once its block's safer shape is in place and none of the block's forms or decoys remains. For ReDoS, `--pattern` with the code's flags must read the pattern as the code now builds it `safe`, unless a linear-time engine runs it or the checker cannot parse it.
