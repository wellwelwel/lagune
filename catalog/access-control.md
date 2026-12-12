# Access control vulnerabilities

> - This knowledge extends your judgment. Apply what fits the project and keep reasoning beyond the list.
> - Source: OWASP, <https://cheatsheetseries.owasp.org/> and <https://owasp.org/www-community/attacks/>.

## Rules

- This specialization audits and explains.
- By default, it never rewrites your code.

## What to look for

This terrain is **who the caller is and what they may reach**, decided on the server: signup, login, second factor, and recovery, the stored password, the email and phone, the session, and the check on each object, function, asset, field, tenant, setting, and sensitive action a request reaches. Throttling guesses is `credential-endpoint`, a JWT, OAuth, OIDC, or SAML proof is `federation`, cross-site request forgery and a reset link built from the request's host are `http-request`, a token kept in web storage is `browser`, and row-level security a connection bypasses is `sql`, or `supabase` for **Supabase**.

### Object reached by its reference (IDOR)

A handler serves or changes the object a request names by id, filename, or key without checking the caller may reach it, as when `GET /invoices/1043` returns any user's invoice. The same hole sits in an update, delete, or export beside a checked read, and in a child loaded by its own id under a checked parent (`/projects/7/tasks/99`).

Safer shape: the query that loads or changes the object keyed on the session's identity as well as its reference (`where id = ? and owner_id = ?`) on every method and path, a child loaded through its checked parent, or a per-user map from the caller's handle to the real id.

Does not close it: an unguessable reference such as a UUID, or a check on the read alone, on the parent alone, or on the list while the single fetch loads by id.

### Privileged function reached directly (forced browsing)

A privileged page, endpoint, or action answers a caller whose role the server never checks: an admin area guarded only by not linking to it, a predictable path, a leftover debug or backup endpoint, a method the UI never sends (a `PUT` beside the `GET` it checks), or a method override (`_method`, `X-HTTP-Method-Override`) applied after a check keyed on the original method.

Safer shape: deny by default, one server-side gate in the application that every route and method passes, checking the session's role or permission, and no unused, debug, or backup endpoint.

Does not close it:

- a hidden link or button, or a route guard in the browser,
- authorization only in edge middleware or a gateway, bypassed by a path its matcher misses (another case, a trailing slash, an encoded character, a `;` parameter), a call straight to the handler, a header the gateway sets and the handler trusts, or the `x-middleware-subrequest` header an unpatched **Next.js** honors (CVE-2025-29927).

### Role map in a static asset

A stylesheet served without its page's authorization names each role's features in its selectors (`.addUsers`, `.deleteAdmin`, `.exportUserData`), or names the role itself, such as `AdministratorStyling.css`.

Safer shape: the asset authorized like its page, and selectors that never name the feature they gate, scoped per component or renamed at build time (CSS Modules, JSS, scoped CSS).

### Client value trusted for a decision (parameter tampering)

A security or business decision rests on a value the client sends in a field, hidden input, query string, cookie, or header, such as a `price`, `quantity`, `discount`, `role`, `isAdmin`, `account_id`, or `userId`. A setting the caller should not control, such as a feature flag, a quota, a notification target, or another account's preference, is stored as sent (setting manipulation).

Safer shape: the value derived on the server (the price looked up by product id, the actor taken from the session, the total computed), a value the client legitimately sends checked against what that caller may set, and round-trip state kept on the server or signed and verified.

Does not close it: a hidden, read-only, or disabled field, a check in the browser, or round-trip state only encoded, such as base64 JSON in a cookie.

### Over-posted field bound to the record (mass assignment)

A handler binds the request body onto a model, so a signup also writes the `role: "admin"`, `emailVerified: true`, or `balance: 9999` its payload carries. Its sinks include `Object.assign(user, req.body)`, a spread of `req.body`, `create(req.body)` or `update(req.body)`, **Prisma**'s `data: req.body`, **Rails**' `permit!`, **Laravel**'s empty `$guarded`, and **Django**'s `fields = '__all__'` on a `ModelForm` or serializer.

Safer shape: an explicit allowlist of fields per operation (a DTO or input type, `permit`, `pick`), with authorization-bearing fields, such as `role` or `owner`, set only by code that checks permission.

Does not close it: a block-list (`omit`, `except`, `exclude`, a `$guarded` list).

### Data crossing tenants

A query, cache key, search index, file path, background job, export, or pooled connection left unscoped serves one tenant's records to another, as does a tenant taken from a `tenant_id`, header, or subdomain the request supplies, unchecked against the caller's membership.

Safer shape: the tenant taken from the session's membership and applied to every data path, ideally enforced below the application (row-level security, a schema or database per tenant, a query layer that refuses an unscoped read).

Does not close it: a scoped primary query beside an unscoped cache, index, file, job, or export.

### Sensitive action without a bound re-authentication

A payment, a transfer, a privilege change, or a bulk delete runs on the session alone, behind a confirmation the client can skip, or on an approval not bound to the operation.

Safer shape: step-up authentication (the password again, a second factor, a signed confirmation) checked on the server, bound to the actor, operation, target, normalized parameters, timestamp, and a short expiry, used once, the operation computed and shown by the server, and an irreversible action idempotent or confirmed again when repeated.

Does not close it: a confirmation dialog in the browser, or a code checked for the user but not for this operation.

### Password stored recoverably

Passwords are stored in plaintext, encrypted, under a fast or unsalted hash (`MD5`, `SHA-1`, `SHA-256`) or a home-grown scheme, or below the work factors that follow. A fast hash of a high-entropy random token, such as an API key, is not a finding.

Safer shape: **Argon2id** with at least 19 MiB and 2 iterations, else **scrypt** at N=2^17, r=8, p=1 or **bcrypt** at cost 10 or more, or **PBKDF2**-HMAC-SHA256 at 600,000 iterations where FIPS-140 requires it, with the library's salt and constant-time verify, the input length capped, an optional pepper outside the database, and each stored hash upgraded at the next login.

Does not close it:

- a salt or a pepper on a fast hash, or a strong hash for new passwords while stored fast hashes stay valid,
- **bcrypt** over a pepper or username placed before the password, past its 72-byte limit, or over a raw pre-hash not base64-encoded, whose null byte ends the input.

### Login on a single factor

A sensitive account, such as an administrator's, signs in with a password alone, or the session counts as signed in before the second factor is checked.

Safer shape: a second factor offered to every user and required for sensitive roles, app-based or hardware over SMS, the session granted only once it passes.

### Recovery weaker than the login

A "forgot password" flow trusts a security question whose answer is public or guessable, a reset link or code that is long-lived, reusable, predictable, or stored in plain text, or one sent to an address the request supplies or to a destination just changed.

Safer shape: a single-use, expiring, unpredictable reset token, stored only as its hash, sent only to the account's verified destination, and voided once used or the password changes, with no security question.

### Response that reveals whether an account exists

Login, reset, or signup answers differently, in message, status, or timing, for an account that exists and one that does not.

Safer shape: one message ("if the account exists, we sent a link"), status, and timing across login, reset, and signup.

Does not close it: a uniform message while only a known account pays for the password hash.

### Email or phone trusted unverified

An email or phone serves as identity before the user proves they control it, such as to sign in, link an account, or join an organization by its domain. A verified contact or the payout account is replaced without confirmation.

Safer shape: the address normalized, then proven with a signed, expiring, single-use link or code before it is trusted, and a change of contact or payout account confirmed out of band, at both the old and the new address for a contact.

### Session id or reset token an attacker can predict

A session id or a reset link's token comes from too little entropy or a guessable pattern, such as a counter, a timestamp, a hash of the user id, or `Math.random()`.

Safer shape: the framework's own session id, or at least 64 bits of entropy from a cryptographically secure generator.

### Session fixation

The session id survives the login, a step-up, or a role change, including an id planted beforehand through a URL parameter or a cookie set from a sibling subdomain.

Safer shape: a new id issued at every privilege change, the login above all, and an id the server never issued refused.

### Session id exposed to capture

The session cookie lacks `HttpOnly`, `Secure`, or a `SameSite` of `Lax` or `Strict`, or carries a `Domain` wider than its host, or the id travels in the URL.

Safer shape: the id never in the URL, and in a browser only in a cookie set `HttpOnly`, `Secure`, `SameSite`, and host-only (`__Host-`).

### Session that outlives its use

A session never expires, outlives logout, or survives a password change or reset.

Safer shape: idle and absolute timeouts, the session invalidated on the server at logout, and every other session ended when the password or a credential changes.

Does not close it: a logout that only clears the cookie or token in the browser.

## How to act on the result

- **In detect (detection):** each pattern a block names is a finding once the code confirms it, named by its block. Where findings compound, such as an IDOR beside a session that never expires, say so in each. For each tenant finding, also record a side quest under Not determined asking whether the running application refuses one tenant's user another tenant's records, named by the data, never by the finding's name.
- **In verify (proof):** the control holds once the code carries its block's safer shape and none of its decoys on every route, method, and data path to the same object, function, or tenant, and no client value still selects an object, drives a decision, crosses a tenant, or stands in for identity. Whether the running application refuses a cross-tenant request never keeps a finding open, not even as inconclusive: point the summary at detect's side quest.
