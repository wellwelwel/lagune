# crypto hook: Detect weak cryptography

> Sweep a codebase for weak cryptographic primitives, or score a single snippet, from the command line.

Canonical: https://lagune.ai/docs/hooks/crypto
Last updated: 2026-12-12

The `crypto` hook flags **weak cryptographic primitives** at the call site: a deprecated cipher, an insecure mode, or a broken digest. It is **language-aware**, reading each file by its own rules so a Python construct is never flagged on a Rust file, and it is the deterministic engine behind the [`crypto` specialization](https://lagune.ai/docs/catalog), which you can run yourself in **scan** or **check** mode.

## Run it

**Scan the codebase**

```bash
npx lagune read crypto                # scans the whole project
npx lagune read crypto --dir src      # scans a directory
npx lagune read crypto --file hash.ts # scans a single file
```

**Check a snippet**

```bash
npx lagune read crypto --lang javascript --pattern 'createCipher("aes-256-cbc", k)' # => weak
npx lagune read crypto --lang python --pattern 'hashlib.md5(data)'                  # => review
npx lagune read crypto --lang go --pattern 'sha256.Sum256(data)'                    # => safe
```

The scan prints up to two sections. **Weak cryptography found** is the finding set (DES/3DES/RC4/Blowfish/RC2, ECB mode, textbook RSA with no padding): each is a broken cipher primitive, so the hook exits non-zero. **Cryptography to review manually** is a lead set it cannot judge alone: an MD5/SHA-1 digest (broken for security use, but legitimate as a plain checksum, so intent decides), a non-cryptographic RNG in a security context, a variable-time comparison of a MAC, digest, or signature, named alone or inside a compound name such as `expectedSignature`, other than one against a literal alone such as `null` or a quoted string, or RSA encryption with PKCS#1 v1.5 padding, which falls to a padding oracle only where a decryption error shows. A clean run prints `no weak cryptography found`.

## How to read the verdict

| Verdict   | Meaning                                                                                                                                                                                                   |
| --------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `weak`    | The snippet uses a broken cipher primitive (DES/3DES, RC4, Blowfish, RC2, ECB mode, or RSA with no padding).                                                                                              |
| `review`  | An intent-dependent construct: an MD5/SHA-1 digest, a non-cryptographic RNG in a security context, a variable-time comparison of a MAC, digest, or signature, or RSA encryption with PKCS#1 v1.5 padding. |
| `safe`    | The snippet uses crypto, and no weak primitive was found.                                                                                                                                                 |
| `invalid` | The snippet contains no recognizable cryptographic construct to judge.                                                                                                                                    |

### CLI options

| Option      | Value          | Description                                                                                              |
| ----------- | -------------- | -------------------------------------------------------------------------------------------------------- |
| `--pattern` | a code snippet | Check one snippet. Repeat to check several, one verdict per line.                                        |
| `--lang`    | a language     | Required with `--pattern`: one of javascript, python, go, java, kotlin, php, ruby, rust, csharp, c, cpp. |
| `--dir`     | a directory    | Scope a scan to a directory. Repeats and combines with `--file`.                                         |
| `--file`    | a file         | Scope a scan to a single file. Repeats and combines with `--dir`.                                        |

With no option it scans the whole project. `--pattern` needs `--lang` and cannot be combined with `--dir` or `--file`.

### Choose what it scans

It leaves out what **Git** ignores. To leave out more, or to scan what **Git** ignores, give `crypto` settings of its own:

```bash
npx lagune write add --ignore test/fixtures --checker crypto
```

```json
{
  "checkers": {
    "crypto": { "gitignore": false, "ignore": ["test/fixtures"] }
  }
}
```

[Configure the hooks](https://lagune.ai/docs/hooks/configure) covers every setting.

### Supported languages

The scan reads these languages, keyed by file extension, each checked against its own cryptographic APIs.

| Language                    | Weak ciphers (finding) & leads (review)                                                                                                                                                                                                             |
| --------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **JavaScript / TypeScript** | `createCipher`, `CryptoJS.DES/RC4`, quoted `*-ecb`, `RSA_NO_PADDING` at an RSA call; MD5/SHA-1 `createHash`/`subtle.digest`; `Math.random()`; `RSA_PKCS1_PADDING` at `publicEncrypt`/`privateDecrypt`                                               |
| **Python**                  | pycryptodome `DES/ARC4/Blowfish.new`, `algorithms.TripleDES`, `MODE_ECB`; `hashlib.md5/sha1`; `random.*`; `padding.PKCS1v15()` in `encrypt`/`decrypt`, `Crypto.Cipher.PKCS1_v1_5`                                                                   |
| **Go**                      | `des.NewCipher`, `rc4.NewCipher`, `blowfish.NewCipher`, `NewECBEncrypter`; `md5/sha1.Sum`; `math/rand`; `rsa.EncryptPKCS1v15`/`DecryptPKCS1v15`                                                                                                     |
| **Java / Kotlin**           | `Cipher.getInstance("DES"/…/ECB")` or with no mode (`"AES"`, which the default provider runs as ECB), `"RSA/…/NoPadding"`; `MessageDigest.getInstance("MD5")`, `HmacMD5`; `java.util.Random`; `Cipher.getInstance("RSA")` or `"RSA/…/PKCS1Padding"` |
| **PHP**                     | `openssl_encrypt("des-…"/"…-ecb")`, `mcrypt_*`, `OPENSSL_NO_PADDING` at an RSA call; `md5()`/`sha1()`, `hash("md5", …)`; `rand()`/`mt_rand()`; `openssl_public_encrypt`/`openssl_private_decrypt` without OAEP                                      |
| **Ruby**                    | `OpenSSL::Cipher.new("des-…")`, `:ECB`, `RSA::NO_PADDING` at an RSA call; `Digest::MD5/SHA1`; `rand()`/`Random`; `public_encrypt`/`private_decrypt` without OAEP                                                                                    |
| **Rust**                    | `Rc4::`, `Blowfish::`, `des::`, `ecb::`; `Md5::`, `Sha1::`, `Hmac<Md5>`; `SmallRng`/`XorShiftRng`; `Pkcs1v15Encrypt`                                                                                                                                |
| **C#**                      | `DES/TripleDES/RC2.Create`, `CipherMode.ECB`; `MD5/SHA1.Create`, `HMACMD5`; `new Random()`; `RSAEncryptionPadding.Pkcs1` or `Encrypt(…, false)`                                                                                                     |
| **C / C++**                 | OpenSSL `DES_*`/`RC4`/`EVP_des_*`, `EVP_*_ecb`, `RSA_NO_PADDING` at an RSA call without a padding routine; `MD5()`/`SHA1()`, `EVP_md5`; `rand()`/`random()`; `RSA_PKCS1_PADDING` at `RSA_public_encrypt`/`RSA_private_decrypt`                      |

**Best-effort, not exhaustive**

It reads source as text, so a primitive assembled at runtime, hidden behind an alias, or written in a form it does not recognize can slip past. Treat the table as a strong starting point, not a complete inventory.

**Tip**

The hook guarantees the floor (these constructs exist): key management, IV reuse, and RSA padding are judgment the [`crypto` specialization](https://lagune.ai/docs/catalog) still covers.

## Frequently Asked Questions

### How do I scan a codebase for weak cryptography?

Run the crypto hook with no flag. Broken ciphers and ECB mode are findings that exit non-zero. An MD5/SHA-1 digest is a review lead, since it is broken for security use but legitimate as a plain checksum.

### Does the crypto hook flag Math.random()?

Only as a review lead in a security context, never as an automatic finding, since randomness is legitimate for jitter or UI ordering.
