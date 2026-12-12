# Cryptography vulnerabilities

> - This knowledge extends your judgment. Apply what fits the project and keep reasoning beyond the list.
> - Source: OWASP, <https://cheatsheetseries.owasp.org/>.

## Rules

- This specialization audits and explains.
- By default, it never rewrites your code.

## What to look for

This terrain is the **cryptography itself**: the algorithm, mode, padding, and key that encrypt, sign, or digest data, the IV or nonce each encryption takes, how a MAC or digest is compared, the randomness behind every key and security token, and where each key lives. TLS for data in transit is `transport`, and password storage, which takes a slow salted hash such as Argon2 or bcrypt and never reversible encryption, is `access-control`.

### Deterministic pre-pass

Run the crypto hook first: call `lagune_read` with `command` set to `crypto` to scan the whole project, or add `arguments` set to `["--dir", "<DIR>"]` for a directory or `["--file", "<FILE>"]` for a single file. It reads source in the languages `--lang` takes: `javascript`, `python`, `go`, `java`, `kotlin`, `php`, `ruby`, `rust`, `csharp`, `c`, and `cpp`. **Weak cryptography found** lists DES, 3DES, RC4, Blowfish, RC2, ECB mode (including a **Java** or **Kotlin** cipher named with no mode), RSA with no padding, and **Node.js**'s IV-less `createCipher`: each is proof, and the hook exits non-zero. **Cryptography to review manually** holds leads to read by hand: an MD5 or SHA-1 digest, RSA encryption with PKCS#1 v1.5 padding, a non-cryptographic generator, and an equality check on a MAC or a signature. To score one construct, set `arguments` to `["--lang", "<LANGUAGE>", "--pattern", "<CODE>"]`, which prints `weak`, `review`, `invalid` (no cryptography), or `safe`, meaning only that it found nothing weak.

The hook reads source only, never a config or environment file, and misses an algorithm named through a variable. It never judges a key, an IV or nonce, a key size, a key derivation, a generator's seed, or whether a mode authenticates.

### Broken or homegrown algorithm

The code relies on a homegrown cipher or hash, such as XOR with a fixed key, on DES, 3DES, RC4, Blowfish, or RC2, or on MD5 or SHA-1 where collision or preimage resistance matters, such as a signature or a tamper check. MD5 or SHA-1 as a plain checksum or cache key is not a finding.

Safer shape: a current standard algorithm from a vetted library, such as AES for symmetric encryption, Curve25519 or RSA for asymmetric, and SHA-256 or stronger for a digest.

### Undersized or password-derived key

A key is too short for how long the data must stay secret, or comes from a passphrase directly, padded or cut to length, or through one fast hash such as SHA-256.

Safer shape: AES keys of at least 128 bits (ideally 256), RSA keys of at least 2048 bits, and a passphrase turned into a key only through a password-based KDF, such as Argon2id, scrypt, or PBKDF2 at a current work factor, with a random salt.

### ECB or unauthenticated cipher mode

The code encrypts in ECB, or in CBC or CTR with no MAC.

Safer shape: an authenticated mode (GCM or CCM), or CBC or CTR with a MAC over the IV and the ciphertext, checked before decrypting (Encrypt-then-MAC).

Does not close it:

- a strong cipher in ECB, such as AES-256-ECB,
- a MAC over the plaintext instead of the ciphertext,
- GCM whose plaintext the code uses before the tag verifies, such as **Node.js**'s `decipher.update()` output acted on before `decipher.final()` succeeds, or a decipher that never calls `setAuthTag()` or `final()`.

### Fixed or reused IV or nonce

An IV or nonce is a constant, or repeats under the same key, such as a GCM nonce drawn once at startup.

Safer shape: a fresh IV or nonce for every encryption, drawn by the library itself or, when the code sets it by hand, from a CSPRNG.

Does not close it: AES-GCM with a nonce that repeats under the same key.

### RSA encryption without OAEP

RSA encryption runs with no padding (textbook RSA). Neither PKCS#1 v1.5 signing nor raw RSA behind a vetted padding routine, such as OpenSSL's OAEP or PSS padding, is a finding.

Safer shape: OAEP padding.

Does not close it: PKCS#1 v1.5 padding, or **Java**'s bare `RSA` transformation, whose default padding is not OAEP.

### Predictable randomness

A security value, such as an encryption key, an IV, a nonce, a session ID, or a CSRF or password-reset token, comes from a non-cryptographic generator. The hook flags a generator only within three lines of a security word, alone or inside a name such as `resetToken`, so an invite code escapes it. A cosmetic use, such as UI ordering or retry jitter, is not a finding, even when the hook lists it.

| Language                     | Unsafe                                                   | CSPRNG                                                              |
| ---------------------------- | -------------------------------------------------------- | ------------------------------------------------------------------- |
| **JavaScript** / **Node.js** | `Math.random()`                                          | `crypto.randomBytes()`, `crypto.randomInt()`, `crypto.randomUUID()` |
| **Python**                   | the `random` module                                      | the `secrets` module                                                |
| **Java**                     | `java.util.Random`, `Math.random()`, `ThreadLocalRandom` | `java.security.SecureRandom`, `UUID.randomUUID()`                   |
| **PHP**                      | `rand()`, `mt_rand()`, `uniqid()`, `lcg_value()`         | `random_bytes()`, `random_int()`                                    |
| **Ruby**                     | `rand()`, `Random`                                       | `SecureRandom`                                                      |
| **Go**                       | `math/rand`                                              | `crypto/rand`                                                       |
| **Rust**                     | `XorShiftRng`                                            | `ChaChaRng` and the other `rand` CSPRNGs                            |
| **.NET** / **C#**            | `Random()`                                               | `RandomNumberGenerator`                                             |
| **C**                        | `rand()`, `random()`                                     | `getrandom(2)`                                                      |

Safer shape: draw every security value from the language's CSPRNG in the table.

Does not close it: a CSPRNG seeded with a fixed value, such as `SecureRandom.getInstance("SHA1PRNG")` given `setSeed()` before its first use, or a UUID not drawn by a CSPRNG, above all a version-1 UUID.

### MAC or digest compared in variable time

The code checks a MAC, a signature, a digest, or a secret token such as an API key or a reset token with `==`, `equals`, `memcmp`, or another comparison that stops at the first differing byte. The hook flags one only on a value named `hmac`, `digest`, or `signature`, alone or inside a name such as `expectedSignature`, and on `mac` or `tag` in some languages, so a compared token escapes it. Such a name holding no secret, such as a release tag, is not a finding.

Safer shape: a constant-time comparison, such as `crypto.timingSafeEqual`, `hmac.compare_digest`, `MessageDigest.isEqual`, `hash_equals`, `hmac.Equal` or `subtle.ConstantTimeCompare`, `Rack::Utils.secure_compare`, `CryptographicOperations.FixedTimeEquals`, or `CRYPTO_memcmp`.

### Exposed key or key stored with its data

The key is:

- written in source or a config, or committed to **Git**,
- stored beside the data it protects, in the same database or directory,
- stored in plaintext,
- held in an environment the project exposes, such as through a reachable `phpinfo()` page or a debug endpoint that dumps it, and that exposure is the finding.

Safer shape: the code reads the key at runtime from the environment or a secret store. An HSM, a cloud KMS, a vault, or envelope encryption under a key held on another system hardens a key for stored data further, but no finding requires it.

Does not close it: moving the key into a config, or into a file or table beside the data.

### One key for several purposes

One key serves several purposes, such as encryption and signing or authentication.

Safer shape: an independent key for each purpose.

## How to act on the result

- **In detect (detection):** each entry under **Weak cryptography found** is a finding, and so is each lead its block confirms. For each key written in source or committed to **Git**, also record a side quest under Not determined asking whether it has been rotated, named by what the key protects, never by its value or the finding's name.
- **In verify (proof):** the control holds once the code carries its block's safer shape and none of its decoys, and no other block's pattern remains on the same data: strong AES with its key in the working tree stays open, and so does a well-kept key behind `Math.random()` tokens. Whether a key that reached a commit was rotated never keeps the finding open, not even as inconclusive: point the summary at detect's rotation side quest.
