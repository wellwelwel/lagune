# Inbound HTTP request vulnerabilities

> - This knowledge extends your judgment. Apply what fits the project and keep reasoning beyond the list.
> - Source: OWASP, <https://cheatsheetseries.owasp.org/> and <https://owasp.org/www-community/attacks/>.

## Rules

- This specialization audits and explains.
- By default, it never rewrites your code.

## What to look for

This terrain is **what a request claims about itself, and what a response announces about the server**: a state change or a login that a cross-site page makes the browser send, the `Origin` a cross-origin read presents, the preflight and `Origin` a raw client skips or forges, the client address a forwarding header asserts, the host an absolute URL is built from, and the software version a response header names. Other response hardening, such as CSP, framing (`X-Frame-Options`, `frame-ancestors`), `nosniff`, COOP, COEP, CORP, `Referrer-Policy`, and `Permissions-Policy`, is `browser`, HSTS is `transport`, a WebSocket handshake's `Origin` is `api-endpoint`, an OAuth callback's `state` is `federation`, and an open redirect to a target the request supplies, such as a `next` field, is `network`.

### Deterministic pre-pass

Run the cors hook first: call `lagune_read` with `command` set to `cors` to scan the whole project, or add `arguments` set to `["--dir", "<DIR>"]` for a directory or `["--file", "<FILE>"]` for a single file. **Origin-allowlist patterns to review manually:** lists each origin regex an attacker host may slip past, with its reasons. Each entry is a lead to read, and one whose only reason is `host open at the end` is false where the value is matched whole beyond the scan's reach, as **Java**'s `matcher(...).matches()` and **Starlette**'s `allow_origin_regex` (**FastAPI** included) do. The scan never changes the exit code. To score each origin a configuration allows, set `arguments` to `["--origin", "<ORIGIN>", "--origin", "<ORIGIN>"]`. It prints one verdict per origin: `wildcard` for `*` or any glob, `null`, or `safe`, which means only that the value is neither. It exits non-zero on `wildcard` or `null`, which matter on a response that sends credentials or that only the network position guards.

### Cross-site request forgery

A state-changing endpoint authorized by the session cookie alone fires for a form, an image, or a `fetch` on an attacker's page, whether it takes a `POST`, `PUT`, `PATCH`, or `DELETE`, or changes state on a `GET` (a bare `<img src>`). A login form with no token lets the attacker sign the victim into the attacker's account (login CSRF). XSS defeats every token, so preventing it is a prerequisite.

Safer shapes, where they fit:

- **Synchronizer token:** a token bound to the session, sent in a form field or a custom header, never in the URL or a `GET`, and a state-changing request rejected when it is absent or different. A login form binds it to a pre-login session.
- **Signed double-submit cookie,** for a stateless app: an HMAC, keyed by a server secret, over a per-login session value, sent in a readable cookie, resubmitted in a header or field, and checked by recomputing the HMAC over the current session's value.
- **No state change on `GET`, `HEAD`, or `OPTIONS`.**
- **Origin check as a layer:** accept only the target origin by equality, falling back to `Referer`, so a `null` origin or a request carrying neither header counts as cross-origin.
- **Other layers:** an explicit `SameSite` attribute and the `__Host-` prefix on the cookie, and re-authentication or a one-time code before a password change, a payout, or a privilege grant.

Does not close it:

- A secret in another cookie, accepting only `POST`, a multi-step flow, HTTPS, CORS, a CAPTCHA, or a `Referer` check alone.
- `SameSite` alone: `Lax` still sends the cookie on a top-level `GET`, a default `Lax` also on a top-level `POST` within two minutes of the cookie being set, and a sibling subdomain is same-site.
- A naive double-submit (a random cookie matched against itself), or a signed one the server never recomputes over the current session's value, which a cookie planted from a subdomain or by injection defeats.
- A token checked only when present, or one valid for any session.
- An endpoint that expects JSON while its parser also takes `text/plain` or a form body.
- A method override (`_method`, `X-HTTP-Method-Override`) honored on a `GET`, which turns a link into a `DELETE` or a `POST` past a token check that exempts safe methods and past `SameSite=Lax`.

### Reflected or loosely matched CORS origin

The origin in `Access-Control-Allow-Origin` reads a response that sends credentials (`Access-Control-Allow-Credentials: true`), or one only the network position guards, such as an internal API or an admin page on a private address. That origin is the attacker's when the server echoes the request's `Origin`, or when its allowlist admits `*` or a subdomain glob, `null`, a substring or `startsWith` match (`your-site.com.attacker.com`), an `endsWith` match (`attacker-your-site.com`), or a regex with `.+` before the host, no `$` after it, or an unescaped dot in it (`app-your-site.com`). The checker never sees an echo or a string match. An allowed subdomain someone else can serve, through a takeover or user content, hands them the trust.

Safer shape: an exact allowlist compared by full equality, with `Access-Control-Allow-Credentials: true` sent only for its origins and no stale or wildcard-subdomain entry.

Does not close it: a suffix match on `.your-site.com`, or a regex anchored at both ends that keeps `.+` before the suffix.

### Authorization resting on the preflight or the `Origin`

Only a browser sends the preflight (`OPTIONS` with `Access-Control-Request-Method` and `-Headers`) and an honest `Origin`, while a raw client such as `curl` or an intercepting proxy skips the first and forges the second. An endpoint that authorizes in its preflight handler, trusts a request because it would need a preflight or followed one, or grants access because of its `Origin` serves that client unchecked.

Safer shape: authorize the actual request by its session, its CSRF token, and the methods and headers it permits, whether a preflight came first or not.

### Client address from a forwarding header

The code takes the client's address from `X-Forwarded-For`, `X-Real-IP`, `True-Client-IP`, `CF-Connecting-IP`, `Client-IP`, `Forwarded`, or a variant, and keys a security decision on it: an allowlist for internal or loopback callers (`X-Forwarded-For: 127.0.0.1`), a rate limit or lockout the caller resets by rotating the value, a geo or fraud gate, or an audit log, where a value rendered unescaped in an admin view is stored XSS.

Safer shape: set the framework's trusted-proxy setting to the known proxy hops and take the entry the outermost of them appended, or the socket peer when no proxy is in front. Pair an IP gate with the authenticated identity, and escape the value before logging or rendering it.

Does not close it: a trusted-proxy setting that trusts every hop, such as **Express**'s `trust proxy` set to `true`, the leftmost `X-Forwarded-For` entry, or a header the proxy in front passes through instead of setting.

### Absolute URL built from the request's host

The code builds an absolute URL from `Host`, `X-Forwarded-Host`, `X-Forwarded-Server`, or `Forwarded: host=`: a password-reset, confirmation, or invite link, or a redirect or page a shared cache stores without keying on that header. A redirect to the host the browser itself sent, such as **nginx**'s `return 301 https://$host$request_uri` with no shared cache in front, is not a finding.

Safer shape: build absolute URLs from a configured canonical base URL. Where the host must come from the request, check the value used against an exact allowlist, and read a forwarding host header only from the trusted proxy hops.

Does not close it:

- A host allowlist that admits any host, such as `ALLOWED_HOSTS = ['*']` or an empty **Rails** `config.hosts`, its production default.
- A flag that reads `X-Forwarded-Host` while no proxy in front sets it, such as **Express**'s `trust proxy` feeding `req.hostname`, or **Django**'s `USE_X_FORWARDED_HOST` beside an allowlist that admits any host.
- A `Host` check while the link builder reads a forwarding header.

### Version banner in a response header

A response names the server's software and version: `Server: Apache/2.4.41`, `X-Powered-By: PHP/7.2.4`, `X-AspNet-Version`, `X-AspNetMvc-Version`, and similar banners. A public, self-documenting API that publishes its version on purpose is not a finding.

Safer shape: strip or blank each banner at the app or proxy layer, or drop its version.

Does not close it: a banner shortened but still carrying a version, such as `Apache/2.4`.

## How to act on the result

- **In detect (detection):** each place the server trusts what a request claims about itself, or names its version, is a finding. A scan lead becomes one once you confirm its regex decides which origin the server trusts. When the code reads a client address or a host behind a proxy, record once under Not determined a side quest asking which proxies front the application in production, whether each sets the forwarding headers or passes the caller's values through, and whether the application is reachable only through them, named by what they guard, never by a finding's name.
- **In verify (proof):** the control holds once the code carries its block's safer shape and none of its decoys. The token, the origin, the client address, and the host are separate fields, so closing one proves nothing about the others. Score every origin the control still allows and scan its allowlist: `wildcard`, `null`, or a lead that is not false keeps it open. The deployed proxy chain never keeps a finding open, not even as inconclusive: point the summary at detect's side quest for it.
