# Browser / client-side vulnerabilities

> - This knowledge extends your judgment. Apply what fits the project and keep reasoning beyond the list.
> - Source: OWASP, <https://cheatsheetseries.owasp.org/> and <https://owasp.org/www-community/attacks/>.

## Rules

- This specialization audits and explains.
- By default, it never rewrites your code.

## What to look for

This terrain is **what the browser renders, runs, and keeps for the app's origin**: markup and script built from untrusted values, response policies and headers, navigations, frames, windows, and messages, what script can read (storage, a `TRACE` echo), third-party code, extensions, and the client trusted for a transaction. A server redirect to a target the request supplies is `network`, CSRF and CORS are `http-request`, HSTS and mixed content are `transport`, a credential in front-end code is `secrets`, and a package the lockfile resolves is `dependency`.

### DOM-based XSS

The page writes a value it did not author into `innerHTML`, `outerHTML`, `document.write`, `insertAdjacentHTML`, `Range.createContextualFragment`, jQuery's `.html()` or `$(input)`, an `on...` attribute or handler property, a `javascript:` URL in `href`, `src`, or `action`, `eval`, `new Function`, or a string `setTimeout` or `setInterval`. Sources include `location` (`href`, `search`, `hash`), `document.referrer`, `window.name`, a `postMessage` payload, web storage, a server response, file text (OCR or any conversion), a parsed subtitle track (`.srt`, `.vtt`), a value an external crawler or service indexed, and any cached or stored response.

Safer shape: text through `textContent`, nodes through `createElement` and `append`, structured content parsed into data first, markup sanitized by **DOMPurify** right before the sink, a URL assigned only once `new URL` reads its protocol as `http:` or `https:`, and Trusted Types (`require-trusted-types-for 'script'`) enforcing them.

Does not close it: a regex or blocklist that strips `<script>` or `javascript:`, which `<img onerror>`, mixed case, and a split scheme pass.

### Reflected and stored XSS, by output context

The server or the rendering page places an untrusted value into HTML without its context's encoding: entities in the body and a quoted attribute, JavaScript escapes in a script or a JS string, percent-encoding in a URL component, CSS escapes in a CSS value. An event handler, a `<script>` body, a tag or attribute name, and a `style` block stay unsafe even encoded. Raw helpers skip escaping: `dangerouslySetInnerHTML`, `v-html`, `{@html}`, `bypassSecurityTrustHtml`, `|safe`, `<%-`, `{{{ }}}`, `html_safe`, `raw`, `@Html.Raw`, `th:utext`. Markup that runs no script still spoofs a login prompt, a message, or a link (content spoofing).

Safer shape: context-aware auto-escaping, never bypassed, script data passed as JSON with `<` escaped (`json_script`, `tojson`), and user formatting sanitized by **DOMPurify**.

Does not close it:

- a CSP or any control that blocks only script, or a WAF or interceptor,
- entity encoding in an unquoted attribute, a script, an event handler, or a URL,
- `JSON.stringify` written into a `<script>` block, which `</script>` ends.

### Weak Content Security Policy

`script-src` allows `'unsafe-inline'`, `'unsafe-eval'`, or a wildcard or broad host, or the policy sets no `object-src` or `base-uri`.

Safer shape: a header policy allowing scripts by a per-response nonce or hash (`script-src 'nonce-...' 'strict-dynamic'`), with `object-src 'none'` and `base-uri 'none'`.

Does not close it: `Content-Security-Policy-Report-Only`, or a nonce fixed in code or config.

### Response headers

An upload or JSON response sniffed into HTML or script without `X-Content-Type-Options: nosniff`, an uploaded HTML or SVG served inline from the app's origin, a token or private path in a URL under a loosened referrer policy (`unsafe-url` or `no-referrer-when-downgrade` set by header, `<meta name="referrer">`, or `referrerpolicy`), a frame granted the camera, microphone, geolocation, or payment it does not need, or cross-origin isolation the app needs without COEP. A missing `Referrer-Policy` is not a finding: current browsers default to `strict-origin-when-cross-origin`.

Safer shape: `nosniff` on every response, user files served with `Content-Disposition: attachment` or from a separate origin, `Referrer-Policy: strict-origin-when-cross-origin` or `no-referrer`, set and never loosened, a `Permissions-Policy` denying what frames do not need, and COEP `require-corp` with COOP where isolation is needed.

Does not close it: `nosniff` alone on a file served inline with its uploader's type.

### DOM clobbering

Injected `id` or `name` markup shadows a global or property the script trusts, such as `window.config` or `form.action` (`window.config || {}`).

Safer shape: configuration in module-scoped constants or resolved by `document.getElementById`, never read off `window` or `document` by name, each value type-checked, and user markup sanitized with `id` and `name` blocked (**DOMPurify**'s `SANITIZE_NAMED_PROPS`, or the Sanitizer API).

Does not close it: a `typeof` or truthiness check, or **DOMPurify** at its defaults.

### CSS click trap

User HTML or CSS stretches a transparent link over the viewport, without frame or script, through a `style` attribute or stylesheet, a class the app's CSS positions, an open `<dialog>`, or an SVG drawn outside its box.

Safer shape: a sanitizer allowlist of formatting tags and attributes that cannot position, and for user CSS, only properties that cannot position or overlay.

Does not close it: **DOMPurify** at its defaults, a policy that only forbids `style`, or a sanitizer that removes only script.

### Clickjacking and cross-frame scripting

Another origin frames a page that takes a click or shows private data, to overlay or script it, and untrusted content framed from the app's origin or through `srcdoc` runs as the app unless sandboxed.

Safer shape: `frame-ancestors` (or `X-Frame-Options`) denying all but the origins that need it, and `sandbox` on every iframe of untrusted content.

Does not close it: a frame-busting script (`if (top !== self)`), `frame-ancestors` in a `<meta>` tag, `X-Frame-Options: ALLOW-FROM`, or a `sandbox` granting same-origin content both `allow-scripts` and `allow-same-origin`.

### Reverse tabnabbing

A `target="_blank"` link or a `window.open` call hands `window.opener` to a page the app does not control, which sends the tab to a phishing copy.

Safer shape: `rel="noopener noreferrer"` on every `target="_blank"` link, and `noopener,noreferrer` passed to `window.open`.

### Cross-window messaging (`postMessage`)

A `message` listener acts on `event.data` from any frame or opener without checking `event.origin`, or a `postMessage` sends sensitive data to the target origin `'*'`.

Safer shape: the receiver compares `event.origin` by equality against an allowlist and validates the data's shape, and the sender names the exact target origin.

Does not close it: a substring, `startsWith`, `endsWith`, or unanchored regex test on `event.origin`, which `https://app.example.com.evil.net` or `https://evilexample.com` passes.

### Client-side open redirect

The page navigates to a target from input, through `location.assign`, `location.href`, `location.replace`, `window.open`, or a link's `href`, to a hostile origin or a `javascript:` or `data:` URL.

Safer shape: a target picked by key from app-built paths, or parsed with `new URL(target, location.origin)` and followed only when its origin is allowlisted and its protocol is `http:` or `https:`.

Does not close it: a leading `/` check, which `//evil.com` and `/\evil.com` pass, or a `startsWith`, `includes`, or regex test on the raw string.

### Access decided by a redirect

A redirect alone keeps a user out: a client-side `location` change after the protected content was served, which a proxy or a scriptless client ignores, or a server redirect (`header('Location: ...')`, `res.redirect`) that execution runs past (execution after redirect). A redirect taken for some users only leaks through `history.length` (cross-site history manipulation).

Safer shape: access checked on the server before any protected content or action, and execution stopped at the redirect (`exit`, `return`).

Does not close it: content hidden until a browser check passes.

### Secrets in script-readable storage

Any script on the origin, one XSS included, reads the tokens, session ids, and personal data in `localStorage`, `sessionStorage`, or a cookie without `HttpOnly`, and a value read back from them never makes a security decision.

Safer shape: session and auth tokens in `HttpOnly`, `Secure`, `SameSite` cookies.

Does not close it: `sessionStorage`, a cookie without `HttpOnly`, or encryption with a key the page holds.

### Cross-site tracing (`TRACE`)

A server that answers `TRACE` or `TRACK` echoes the request back to script, a cookie set `HttpOnly` included.

Safer shape: `TRACE` and `TRACK` disabled on every server and proxy in front of the app (**Apache**'s `TraceEnable off`).

Does not close it: the `HttpOnly` flag, or browsers refusing `TRACE` from `fetch` and `XMLHttpRequest`.

### Third-party script

A vendor tag, widget, or library from a host the app does not control runs with the page's privileges, as does an outdated client library (**RetireJS** flags it).

Safer shapes, where they fit: Subresource Integrity (`integrity` with `crossorigin`) on every third-party script, vendor code in a `sandbox`ed iframe under CSP, fed through a data layer, and patched client libraries.

Does not close it: a CSP that allowlists the vendor's host.

### Man-in-the-browser

A malicious extension or a Trojan in the browser reads and rewrites the page, its form fields, cookies, and storage, and falsifies what the user sees.

Safer shape: every state-changing action validated and authorized on the server, and a high-value one confirmed out of band, as a server-issued summary the user re-approves on a separate channel.

Does not close it: validation or a confirmation in the same page.

### Browser extension

When the project is an extension: permissions beyond its use (`<all_urls>`, broad `tabs`), remote code it loads or `eval`s, a `chrome.runtime` message acted on before its sender is checked, a secret in `localStorage`, or a secret or sensitive data handed to a web page's script, rendered into its DOM, or run in its pollutable context, the app's own pages included.

Safer shape: least-privilege permissions, code shipped and updated only through the store, the sender (`sender.id`, `sender.url`) checked on every message, secrets in the extension storage API used only by its own requests, and sensitive data shown only in its own UI (popup, options page, side panel).

Does not close it: a sender check before a reply that still hands the page a secret.

### Cross-site leaks

Another site learns a private yes-or-no fact, such as being signed in, owning an id, or being an admin, from an embedded resource's `onload` or `onerror`, the frame count of a window it opened, a `focus` or `blur` an `id` fragment fires, or cache timing.

Safer shapes, where they fit, on each user-dependent endpoint: Fetch Metadata rejecting a cross-site `Sec-Fetch-Site` or an `iframe` `Sec-Fetch-Dest`, CORP and COOP with framing denied, an unguessable per-user token in a sensitive URL, and `Cache-Control: no-store`.

Does not close it: `SameSite` alone.

## How to act on the result

- **In detect (detection):** when a proxy, CDN, or host configured outside the repository serves the app, record once under Not determined a side quest asking whether its responses carry the headers these blocks name and refuse `TRACE`, named by what they guard, never by a finding's name.
- **In verify (proof):** the control holds once the code carries its block's safer shape and none of its decoys everywhere the finding reaches. A header or method set outside the repository never keeps a finding open, not even as inconclusive: point the summary at detect's side quest for it.
