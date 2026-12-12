# jwt hook: Detect unsafe and unpinned JWT verification

> Sweep a codebase for JWT verification with an unsafe or missing algorithm pin, or score a single call, from the command line.

Canonical: https://lagune.ai/docs/hooks/jwt
Last updated: 2026-12-12

The `jwt` hook flags **JWT verification without an algorithm pin**, the algorithm-confusion hole where a verifier trusts the token's own `alg` header, and **verification turned off entirely**. It is **language-aware**, reading each file by its own JWT library, and it is the deterministic engine behind the [`federation` specialization](https://lagune.ai/docs/catalog), which you can run yourself in **scan** or **check** mode.

## Run it

**Scan the codebase**

```bash
npx lagune read jwt                # scans the whole project
npx lagune read jwt --dir src      # scans a directory
npx lagune read jwt --file auth.ts # scans a single file
```

**Check a call**

```bash
npx lagune read jwt --lang javascript --pattern 'jwt.verify(token, secret)'                         # => unpinned
npx lagune read jwt --lang python --pattern 'jwt.decode(t, k, options={"verify_signature": False})' # => unsafe
npx lagune read jwt --lang python --pattern 'jwt.decode(t, k, algorithms=["HS256"])'                # => safe
```

Each file under **Unsafe JWT verification found** holds a verify call that accepts an unsafe allowlist (`none`, an asymmetric algorithm mixed with HMAC, or the token's own `alg`, such as `[header.alg]`, written in the call or in a name the file declares) or disables signature checking outright, with one line for each kind it holds. That is proof, so the hook exits non-zero. A verify call with no allowlist the file can read, in the call or in a name it declares, or one that reads `alg` from a key or a config, is listed under **JWT verification to review manually** and never fails the run: whether it is a risk depends on where that `alg` comes from and on what the resolved release does with the key the call passes. **jsonwebtoken** 9 ties the algorithm to the key, **PyJWT** 2 and later require a list, and **ruby-jwt** accepts only `HS256` without one, while **jsonwebtoken** before 9 accepts `none` when the key is empty and **python-jose** before 3.4.0 can verify an `HS256` token with an OpenSSH ECDSA public key, so confirm the release the lockfile resolves. A clean run prints `no unsafe or unpinned JWT verification found`.

## How to read the verdict

| Verdict    | Meaning                                                                                                                                                        |
| ---------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `unsafe`   | A verify call with an unsafe allowlist, including one read from the token's own header, or with verification disabled.                                         |
| `unpinned` | A verify call with no allowlist the snippet can read, or one that reads `alg` from a key or a config, where the library may need one. A lead, never a failure. |
| `safe`     | A verify call that pins a sound algorithm allowlist, or whose library pins it implicitly.                                                                      |
| `invalid`  | The snippet contains no recognizable verify call to judge.                                                                                                     |

### CLI options

| Option      | Value          | Description                                                                                      |
| ----------- | -------------- | ------------------------------------------------------------------------------------------------ |
| `--pattern` | a code snippet | Check one call. Repeat to check several, one verdict per line.                                   |
| `--lang`    | a language     | Required with `--pattern`: one of javascript, python, go, java, kotlin, php, ruby, rust, csharp. |
| `--dir`     | a directory    | Scope a scan to a directory. Repeats and combines with `--file`.                                 |
| `--file`    | a file         | Scope a scan to a single file. Repeats and combines with `--dir`.                                |

With no option it scans the whole project. `--pattern` needs `--lang` and cannot be combined with `--dir` or `--file`.

### Choose what it scans

It leaves out what **Git** ignores. To leave out more, or to scan what **Git** ignores, give `jwt` settings of its own:

```bash
npx lagune write add --ignore test/fixtures --checker jwt
```

```json
{
  "checkers": {
    "jwt": { "gitignore": false, "ignore": ["test/fixtures"] }
  }
}
```

[Configure the hooks](https://lagune.ai/docs/hooks/configure) covers every setting.

### Supported languages

The scan reads these libraries, keyed by file extension. Because some pin the algorithm implicitly (a missing explicit list is sound), the "no allowlist ⇒ unpinned" lead applies only where the library may expect an explicit one, so a correctly-configured call is never flagged.

| Language                    | Library                 | Leads a no-allowlist call as unpinned?                          | Always flags                                    |
| --------------------------- | ----------------------- | --------------------------------------------------------------- | ----------------------------------------------- |
| **JavaScript / TypeScript** | jsonwebtoken, jose      | Yes for **jsonwebtoken**, no for **jose** (key-derived)         | `none`, asymmetric+HMAC mix                     |
| **Python**                  | PyJWT, python-jose      | Yes (PyJWT requires it, python-jose defaults `algorithms=None`) | `none`, `verify_signature: False`               |
| **Go**                      | golang-jwt              | Yes (no `WithValidMethods` or `token.Method` check)             | `none`, `ParseUnverified`                       |
| **Ruby**                    | ruby-jwt                | Yes                                                             | `none`, `verify = false`                        |
| **Java / Kotlin**           | jjwt, nimbus            | No (key-derived)                                                | `none`, an unsigned/`unsecured` parser          |
| **PHP**                     | firebase/php-jwt        | No (`Key` carries the alg)                                      | `none`                                          |
| **Rust**                    | jsonwebtoken            | No (`Validation` requires one)                                  | `none`, `insecure_disable_signature_validation` |
| **C#**                      | Microsoft.IdentityModel | No (multi-line params)                                          | `none`, `RequireSignedTokens = false`           |

**Tip**

The hook decides only the algorithm pin: the claim, key, and flow checks are judgment the [`federation` specialization](https://lagune.ai/docs/catalog) still covers.

## Frequently Asked Questions

### What is JWT algorithm confusion?

A verifier that reads the algorithm from the token header lets an attacker swap RS256 for HS256 and sign with the public key. Pinning a sound algorithm allowlist in code prevents it. The jwt hook fails on an unsafe allowlist or disabled verification, and leads a call with no allowlist to a check of the library version.
