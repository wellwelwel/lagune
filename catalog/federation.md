# Identity federation vulnerabilities

> - This knowledge extends your judgment. Apply what fits the project and keep reasoning beyond the list.
> - Source: OWASP, <https://cheatsheetseries.owasp.org/> and <https://owasp.org/www-community/attacks/>, with the **GitHub** Advisory Database entries GHSA-qwph-4952-7xr6, GHSA-hjrf-2m68-5959, and GHSA-6c5p-j8vq-pqhj for the JWT library releases.

## Rules

- This specialization audits and explains.
- By default, it never rewrites your code.

## What to look for

This terrain is a **proof of identity the application accepts**: a JWT it verifies, its own or another service's, an OAuth or OIDC flow it runs as a client or serves as a provider, with the tokens that flow returns, a SAML assertion, and a login or action one device approves for another, such as by a QR code or a push. The session issued on a verified proof, the authorization that follows, and account recovery are `access-control`, throttling guesses at the application's own credentials is `credential-endpoint`, a redirect after login is `network`, the XML parser under a SAML message is `xml`, and a signing secret written as a literal is also `secrets`.

### Deterministic pre-pass

Run the jwt hook first: call `lagune_read` with `command` set to `jwt` to scan the whole project, or add `arguments` set to `["--dir", "<DIR>"]` for a directory or `["--file", "<FILE>"]` for a single file. It reads each file by its language's JWT library, for `javascript` (TypeScript included), `python`, `go`, `java`, `kotlin`, `php`, `ruby`, `rust`, and `csharp`, judges only the algorithm pin, and names each file once, with a line for each kind of call it holds. **Unsafe JWT verification found** is proof, and the hook exits non-zero: an allowlist that holds `none`, mixes an asymmetric algorithm with HMAC, or reads the token's own `alg`, or signature checking switched off. **JWT verification to review manually** holds leads: a verify call with no allowlist the file can read, in the call or in a name it declares, or one that reads `alg` from a key or a config. A lead is a finding only once that `alg` comes from the token, or the release the lockfile resolves lets the token's `alg` choose for the key the call passes. **jsonwebtoken** 9 ties the algorithm to the key, **PyJWT** 2 and later refuse to verify without a list, and **ruby-jwt** accepts only `HS256` without one. **jsonwebtoken** before 9 accepts `none` when the key is empty, and verifies an asymmetric token as `HS256` when one key callback returns both kinds of key. **python-jose** without a list accepts any algorithm it supports, which before 3.4.0 lets an `HS256` token verify with an OpenSSH ECDSA public key. A Go `keyFunc` that checks `token.Method` pins the algorithm. To score one call, set `arguments` to `["--lang", "<LANGUAGE>", "--pattern", "<CALL>"]`: it prints `unsafe`, `unpinned`, `safe`, or `invalid` for a snippet with no verify call it knows, and exits non-zero only on `unsafe`.

### Algorithm or key the token picks

A verifier that lets the token's header choose accepts `alg: none`, and an `RS256` token re-signed as `HS256` with the server's public key as the HMAC secret. A key the header points at, through `jku`, `x5u`, or an embedded `jwk`, opens the same hole. Reading `kid` before verifying, to pick a key from a fixed set, is not a finding, while a `kid` that reaches a file path or a query is `path` or `sql`.

Safer shape: pin the algorithm in code, one family per key, and take the key from configuration: a secret, or the issuer's key set fetched from its configured URL and matched by `kid`.

Does not close it: rejecting `none` while the header still picks among the rest, an allowlist mixing an asymmetric algorithm with HMAC, or a vetted library whose verify call names no algorithm where it needs one.

### Token read without a verified signature

The code reads claims from a token it never verified. The checker flags verification switched off, such as PyJWT's `verify_signature: False` or Go's `ParseUnverified`, but never sees a token decoded with no verify call: **jsonwebtoken**'s `jwt.decode`, **jose**'s `decodeJwt`, or a payload base64-decoded by hand. A browser decoding its own token for display, while the server verifies it, is not a finding.

Safer shape: verify the signature before reading any claim, and act only on what the verify call returns.

### Claims left unchecked

A verify call that names no expected `iss` or `aud`, or skips `exp`, `nbf`, or `iat`, accepts a token from any signer the key trusts, one minted for another service and replayed here, or one expired, future-dated, or stale. The checker reads no claim.

Safer shape: the verify call names the expected `iss` and `aud` and checks `exp`, `nbf`, and `iat`, and the operation checks the subject and scopes it requires.

Does not close it: a pinned algorithm or a vetted library while the verify call names no expected `iss` and `aud`.

### Weak or shared HMAC secret

An `HS256` secret that is short, guessable, or hardcoded is brute-forced offline from one captured token, and a secret several services share lets each mint tokens the others accept.

Safer shape: a random secret of at least 256 bits for each service, read from the environment or a secret store.

Does not close it: an environment lookup that falls back to a literal.

### Callback without a bound `state`

Login CSRF: unless the callback compares an unguessable `state` tied to the user's session, an attacker completes the flow in the victim's browser with their own code, linking the attacker's account to the victim's session or fixing the session onto the attacker's identity.

Safer shape: a random `state` stored in the session, compared on the callback, used once, and a callback with a missing or different one rejected.

Does not close it: a `state` sent but never compared, checked only for presence or format, or a fixed value.

### Loosely matched `redirect_uri`

The provider, or the application where it serves as one, sends the code or token to the `redirect_uri` it accepts, so a loose match delivers it to the attacker, and so does an open redirect on a registered host or a registered path the attacker controls.

Safer shape: compare the whole `redirect_uri` exactly with a value registered for the client.

Does not close it: a substring, prefix, suffix, wildcard, or regex match, or a check of the host alone.

### Authorization response intercepted

A public client, such as a mobile or single-page app, that redeems a code with no PKCE lets whoever intercepts the code redeem it, and the implicit flow (`response_type=token`) puts the access token in the URL fragment, where history, `Referer`, and logs keep it. A client secret shipped in a public client is public.

Safer shape: the authorization-code flow with PKCE (`S256`) for every client, and the client secret only on a server.

### Code redeemed at the wrong provider (mix-up)

A client that works with more than one provider, such as one a tenant registers for its own sign-on, and redeems each code at whichever provider the session names lets an attacker's provider forward the user to an honest one and receive the honest provider's code at its own token endpoint. A client with a single provider is not a finding.

Safer shape: keep the issuer the request went to beside `state`, let no two providers share an issuer, and reject an authorization response whose `iss` (RFC 9207) is missing or not exactly that issuer, or give each provider a `redirect_uri` of its own and redeem a code only at the provider whose callback received it.

Does not close it: `state`, PKCE, or `nonce`, the ID token's `iss` checked after the code is redeemed, or a `redirect_uri` for each provider while the callback still redeems at the provider the session names.

### Identity read from an unvalidated token

Reading the user, such as their email, from an ID token the code never validated, or accepting an access token or the `userinfo` it unlocks as proof of who the user is, logs in whoever holds a token issued to another client: token substitution, the confused deputy. An access token the server redeemed in its own code exchange, then used to read the user's profile, is not a finding.

Safer shape: validate the ID token as the JWT blocks above ask, with `aud` equal to this client's ID and any `nonce` the flow sent matched, and use an access token only to call the API it was issued for.

### Scopes beyond the feature

Requesting broad scopes for a sign-in, or treating a scope the user granted as the application's own authorization decision, hands over more than the feature needs.

Safer shape: the narrowest scopes, and the authorization decision made by the application.

### Assertion the signature does not cover

The code reads the subject from an assertion no verified signature covers: an unsigned assertion, an unsigned assertion inside a signed response, or a forged one that XML Signature Wrapping (XSW) places around or beside the signed one, which a lookup such as `getElementsByTagName("Assertion")[0]` or `//Assertion` returns instead. An XML comment inside the `NameID` (`admin@example.com<!---->.evil.com`) leaves the signature valid and truncates the name for code that reads only its first text node.

Safer shape: require a signature over the assertion itself, consume exactly the element it covers, reject a message holding more than one assertion, accept only the standard canonicalization and transforms, and read the `NameID`'s whole text, as a maintained SAML library does.

### Signature checked with the wrong key

The verifier trusts the certificate the message carries in its `KeyInfo`, any certificate, or a key other than the identity provider's.

Safer shape: verify against the identity provider's certificate pinned in configuration.

### Assertion conditions not enforced

A stale, replayed, or misdirected assertion passes when the code skips `NotBefore` and `NotOnOrAfter`, `AudienceRestriction`, `Recipient`, or `InResponseTo`, or forgets the assertion IDs it already accepted.

Safer shape: enforce the validity window, `AudienceRestriction` equal to this service provider, `Recipient` equal to the assertion consumer URL, and `InResponseTo` matching a request you sent, and reject an assertion ID already seen.

Does not close it: a maintained library with any of these checks switched off in its options.

### Cross-device approval (QRLjacking)

A login or action one device approves for another, by scanning a QR code or answering a push, binds the approver's account to whichever session asked. In QRLjacking, the attacker relays the QR code of their own waiting session through a phishing page, and the victim's authenticated app logs the attacker in.

Safer shape: the approving device names the operation, the requesting device, and its location, and asks for an explicit approval. A push asks for a matching code the requesting screen shows. The challenge expires quickly, is bound to the session that asked, and is refused when answered far from where it was issued.

Does not close it: a short expiry or a single-use code alone, which a live relay outruns.

## How to act on the result

- **In detect (detection):** each place the application grants identity on a proof it does not fully verify is a finding. Record each of these under Not determined as a side quest, finding or not, named by the provider or by what the secret signs, never by a finding's name: whether a provider that matches an OAuth or OIDC `redirect_uri` registers only the exact values the application uses, and whether the value deployed for each HMAC secret read from the environment or a secret store is long, random, and reused nowhere else.
- **In verify (proof):** the control holds once the code carries its block's safer shape and none of its decoys, refusing each forged, swapped, or replayed proof the block names, never merely accepting a genuine login. Settle a checker lead only where it falls on a control in the record, since an entry on code no control covers is detect's to map. Where a provider matches the `redirect_uri` or a secret comes from the environment, neither the provider's registration nor the deployed value keeps a finding open, not even as inconclusive: point the summary at detect's side quest for each, so the user never mistakes a closed finding for a provider proven to match exactly or a secret proven strong.
