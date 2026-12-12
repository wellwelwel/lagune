import type { LanguageId } from '../../../src/types/scan.js';
import { describe, it, strict } from 'poku';
import {
  analyze,
  analyzeFor,
  classify,
} from '../../../src/hooks/crypto/crypto.js';

const expectAll = (
  verdict: 'weak' | 'review' | 'safe' | 'invalid',
  cases: [snippet: string, language: LanguageId][]
): void => {
  for (const [snippet, language] of cases)
    it(`classifies ${JSON.stringify(snippet)} (${language}) as ${verdict}`, () => {
      strict.strictEqual(classify(snippet, language), verdict);
    });
};

describe('classify reports decidably weak ciphers as weak across languages', () => {
  expectAll('weak', [
    ['const c = crypto.createCipher("aes-256-cbc", key)', 'javascript'],
    ['createDecipher("aes192", key)', 'javascript'],
    ['const algo = "des-ede3-cbc"', 'javascript'],
    ['const mode = "aes-128-ecb"', 'javascript'],
    ['cipher = DES.new(key, DES.MODE_CBC, iv)', 'python'],
    ['enc = Cipher(algorithms.TripleDES(key), modes.CBC(iv))', 'python'],
    ['cipher = AES.new(key, AES.MODE_ECB)', 'python'],
    ['block, _ := des.NewCipher(key)', 'go'],
    ['Cipher c = Cipher.getInstance("DES/CBC/PKCS5Padding")', 'java'],
    ['Cipher c = Cipher.getInstance("AES");', 'java'],
    ['Cipher c = Cipher.getInstance("AES", "BC");', 'java'],
    ['val c = Cipher.getInstance("AES")', 'kotlin'],
    ['let cipher = Rc4::new(key.into());', 'rust'],
    ['using var des = DES.Create();', 'csharp'],
    ['$enc = openssl_encrypt($d, "des-ede3-cbc", $k);', 'php'],
    ["c = OpenSSL::Cipher.new('des-cbc')", 'ruby'],
  ]);
});

describe('classify reports MD5/SHA-1 digests as review across languages', () => {
  expectAll('review', [
    ['crypto.createHash("md5")', 'javascript'],
    ["createHash('sha1')", 'javascript'],
    ['h = hashlib.md5(data).hexdigest()', 'python'],
    ['sum := sha1.Sum(data)', 'go'],
    ['MessageDigest.getInstance("MD5")', 'java'],
    ['h = Digest::MD5.hexdigest(x)', 'ruby'],
    ['$h = md5($data);', 'php'],
    ['using var h = MD5.Create();', 'csharp'],
    ['MD5(data, len, out);', 'c'],
  ]);
});

describe('classify reports sound crypto usage as safe', () => {
  expectAll('safe', [
    ['crypto.createHash("sha256")', 'javascript'],
    ['crypto.createCipheriv("aes-256-gcm", key, iv)', 'javascript'],
    ['MessageDigest.getInstance("SHA-256")', 'java'],
    ['Cipher c = Cipher.getInstance("AES/GCM/NoPadding");', 'java'],
    ['KeyGenerator g = KeyGenerator.getInstance("AES");', 'java'],
    ['SecretKeySpec k = new SecretKeySpec(raw, "AES");', 'java'],
    ['token = secrets.token_hex(32)', 'python'],
    ['sum := sha256.Sum256(data)', 'go'],
  ]);
});

describe('classify reports snippets with no crypto construct as invalid', () => {
  expectAll('invalid', [
    ['const total = a + b', 'javascript'],
    ['return res.json({ ok: true })', 'javascript'],
    ['x = a + b', 'python'],
    ['', 'javascript'],
  ]);
});

describe('analyze splits weak findings from review leads per language', () => {
  it('flags a weak cipher as a finding, no review', () => {
    const result = analyzeFor(
      'javascript',
      'const c = crypto.createCipher("aes-256-cbc", key)'
    );

    strict.strictEqual(result.findings.length, 1);
    strict.strictEqual(result.review.length, 0);
  });

  it('reviews a python md5 digest, leaving intent to the reader', () => {
    const result = analyzeFor('python', 'h = hashlib.md5(x).hexdigest()');

    strict.strictEqual(result.findings.length, 0);
    strict.strictEqual(result.review.length, 1);
  });

  it('flags Math.random only in a security context, as review', () => {
    strict.strictEqual(
      analyzeFor('javascript', 'const token = Math.random().toString(36)')
        .review.length,
      1
    );
    strict.strictEqual(
      analyzeFor('javascript', 'const jitter = Math.random() * 100').review
        .length,
      0
    );
  });

  it('reads a security word inside a camelCase, acronym, or snake_case name, never a storage API or a reset that guards no secret', () => {
    const named = [
      'const resetToken = Math.random().toString(36)',
      'const reset_token = Math.random()',
      'const CSRFToken = Math.random()',
      'const sessionId = Math.random()',
      'const resetCode = Math.random()',
    ].map((code) => analyzeFor('javascript', code).review.length);
    const unrelated = [
      'const authorName = Math.random()',
      'const tokenizer = Math.random()',
      "const tabId = sessionStorage.getItem('tabId') ?? Math.random()",
      'function resetBall() {\n  ball.dx = (Math.random() - 0.5) * 8;\n}',
    ].map((code) => analyzeFor('javascript', code).review.length);

    strict.deepStrictEqual(named, [1, 1, 1, 1, 1]);
    strict.deepStrictEqual(unrelated, [0, 0, 0, 0]);
  });

  it('flags a non-crypto RNG only in a security context (php)', () => {
    strict.strictEqual(
      analyzeFor('php', '$token = mt_rand();').review.length,
      1
    );
    strict.strictEqual(
      analyzeFor('php', '$jitter = mt_rand();').review.length,
      0
    );
  });

  it('flags a timing-unsafe hmac comparison as review, not a finding', () => {
    const result = analyzeFor(
      'javascript',
      'if (hmac === expected) return true'
    );

    strict.strictEqual(result.findings.length, 0);
    strict.strictEqual(result.review.length, 1);
  });

  it('flags a variable-time comparison of a watched name, alone or inside a compound name in any case or operand order, never one against a whole literal or of a name that only describes it', () => {
    const compared: [string, LanguageId][] = [
      ['if (signature !== expected) throw x', 'javascript'],
      ['if (expectedSignature !== providedSignature) throw x', 'javascript'],
      ['if (receivedHmac === expectedHmac) ok()', 'javascript'],
      [
        "if (req.headers['x-hub-signature-256'] !== 'sha256=' + hmac.digest('hex')) deny()",
        'javascript',
      ],
      ['if signature == expected: ok()', 'python'],
      ['if expected_signature == signature_header: ok()', 'python'],
      ["if signature != 'sha256=' + digest: deny()", 'python'],
      ['if (signature.equals(expected)) ok();', 'java'],
      ['if (expectedSignature.equals(given)) ok();', 'java'],
      ['if (hmacHex.equals(expected)) ok();', 'java'],
      ['if (expectedMac != got) {}', 'kotlin'],
      ['if (macBytes.contentEquals(expected)) ok()', 'kotlin'],
      ['if sig != nil && signature == want { }', 'go'],
      ['if signatureHex != expected { }', 'go'],
      ['if req.SignatureHex != computed { }', 'go'],
      ['if ($expectedSignature === $given) {}', 'php'],
      ['if ($hmac_header == $calculated_hmac) {}', 'php'],
      ['return signature == expected', 'ruby'],
      ['if signature == expected {}', 'rust'],
      ['if (expectedSignature == given) {}', 'csharp'],
      ['if (payload.SignatureValue != computed) {}', 'csharp'],
      ['if (memcmp(computed_mac, expected, 32) == 0) {}', 'c'],
      ['if (signature == expected) {}', 'cpp'],
    ];
    const ignored: [string, LanguageId][] = [
      ['if (signature === undefined) throw x', 'javascript'],
      ['if (null === signature) throw x', 'javascript'],
      ['if (void 0 === signature) throw x', 'javascript'],
      ['if (hmac === null) ok()', 'javascript'],
      ['if (digest.length === 32) ok()', 'javascript'],
      ['if (el.tagName === "INPUT") ok()', 'javascript'],
      ['if (node.tagName === other.tagName) ok()', 'javascript'],
      ['if (latestTag !== currentTag) publish()', 'javascript'],
      ['return baseGetTag(value) == dateTag;', 'javascript'],
      ['if (device.macAddress === targetAddress) ok()', 'javascript'],
      ['if (stage === next) ok()', 'javascript'],
      ['if (key.equals("signature")) continue;', 'java'],
      ['if (SignatureMethod.RSA_SHA256.equals(signatureAlgorithm)) {}', 'java'],
      ['if (key.equals("signature")) continue', 'kotlin'],
      ['if mac_address == expected_address {}', 'rust'],
      ['if (CRYPTO_memcmp(mac, expected, 32) == 0) {}', 'c'],
      ['if (sodium_memcmp(mac, expected, 32) == 0) {}', 'c'],
    ];
    const verdicts = compared.map(([code, language]) =>
      classify(code, language)
    );
    const leads = ignored.map(
      ([code, language]) => analyzeFor(language, code).review.length
    );

    strict.deepStrictEqual(verdicts, Array(compared.length).fill('review'));
    strict.deepStrictEqual(leads, Array(ignored.length).fill(0));
  });

  it('flags RSA with no padding at an RSA call as weak and RSA encryption with PKCS#1 v1.5 as review, never a signature, a declaration, or raw RSA under a padding routine', () => {
    const textbook: [string, LanguageId][] = [
      ['Cipher c = Cipher.getInstance("RSA/ECB/NoPadding");', 'java'],
      ['val c = Cipher.getInstance("RSA/NONE/NoPadding")', 'kotlin'],
      [
        'crypto.publicEncrypt({ key, padding: RSA_NO_PADDING }, buf)',
        'javascript',
      ],
      ['openssl_public_encrypt($d, $out, $k, OPENSSL_NO_PADDING);', 'php'],
      ['key.public_encrypt(data, OpenSSL::PKey::RSA::NO_PADDING)', 'ruby'],
      ['RSA_public_encrypt(len, in, out, rsa, RSA_NO_PADDING);', 'c'],
    ];
    const pkcs1: [string, LanguageId][] = [
      ['Cipher c = Cipher.getInstance("RSA");', 'java'],
      ['Cipher c = Cipher.getInstance("RSA/ECB/PKCS1Padding");', 'java'],
      ['ct = pub.encrypt(msg, padding.PKCS1v15())', 'python'],
      ['ct, err := rsa.EncryptPKCS1v15(rand.Reader, pub, msg)', 'go'],
      ['openssl_public_encrypt($d, $out, $k);', 'php'],
      ['enc = key.public_encrypt(data)', 'ruby'],
      ['let ct = pub.encrypt(&mut rng, Pkcs1v15Encrypt, &data)?;', 'rust'],
      ['var ct = rsa.Encrypt(data, RSAEncryptionPadding.Pkcs1);', 'csharp'],
      [
        'crypto.publicEncrypt(\n  {\n    key,\n    padding: RSA_PKCS1_PADDING,\n  },\n  buf\n)',
        'javascript',
      ],
      ['RSA_public_encrypt(len, in, out, rsa, RSA_PKCS1_PADDING);', 'c'],
      [
        'static final String MODE = "RSA/ECB/PKCS1Padding";\nCipher c = Cipher.getInstance(MODE);',
        'java',
      ],
      [
        'private const val MODE = "RSA/ECB/PKCS1Padding"\nval c = Cipher.getInstance(MODE)',
        'kotlin',
      ],
      [
        'ct = public_key.encrypt(\n    message,\n    padding.PKCS1v15(),\n)',
        'python',
      ],
      [
        'const options = { key, padding: crypto.constants.RSA_PKCS1_PADDING };\nconst ct = crypto.publicEncrypt(options, data);',
        'javascript',
      ],
      ['var ct = rsa.Encrypt(data, false);', 'csharp'],
    ];
    const sound: [string, LanguageId][] = [
      ['Cipher.getInstance("RSA/ECB/OAEPWithSHA-256AndMGF1Padding");', 'java'],
      ['sig = priv.sign(msg, padding.PKCS1v15(), hashes.SHA256())', 'python'],
      [
        'sig = private_key.sign(\n    message,\n    padding.PKCS1v15(),\n    hashes.SHA256(),\n)',
        'python',
      ],
      ['sig, err := rsa.SignPKCS1v15(nil, priv, crypto.SHA256, h)', 'go'],
      [
        'openssl_public_encrypt($d, $o, $k, OPENSSL_PKCS1_OAEP_PADDING);',
        'php',
      ],
      [
        'openssl_public_encrypt(\n    $data,\n    $encrypted,\n    $key,\n    OPENSSL_PKCS1_OAEP_PADDING\n);',
        'php',
      ],
      ['#define RSA_NO_PADDING 3', 'c'],
      [
        'RSA_padding_add_PKCS1_OAEP_mgf1(em, klen, in, inlen, NULL, 0, md, md);\nRSA_public_encrypt(klen, em, out, rsa, RSA_NO_PADDING);',
        'c',
      ],
      [
        'RSA_padding_add_PKCS1_PSS_mgf1(rsa, em, tbs, md, md, saltlen);\nRSA_private_encrypt(RSA_size(rsa), em, sig, rsa, RSA_NO_PADDING);',
        'c',
      ],
      [
        'crypto.sign("sha256", data, { key, padding: RSA_PKCS1_PADDING })',
        'javascript',
      ],
      [
        'var ct = rsa.Encrypt(data, RSAEncryptionPadding.OaepSHA256);',
        'csharp',
      ],
    ];
    const verdictsOf = (cases: [string, LanguageId][]): string[] =>
      cases.map(([code, language]) => classify(code, language));

    strict.deepStrictEqual(
      verdictsOf(textbook),
      Array(textbook.length).fill('weak')
    );
    strict.deepStrictEqual(
      verdictsOf(pkcs1),
      Array(pkcs1.length).fill('review')
    );
    strict.ok(!verdictsOf(sound).some((verdict) => verdict !== 'safe'));
  });

  it('flags single-DES in a non-ECB mode as weak (javascript)', () => {
    strict.strictEqual(
      classify("crypto.createCipheriv('des-cbc', k, iv)", 'javascript'),
      'weak'
    );
  });

  it('does not treat a bare rand.Seed as a security-context PRNG (go)', () => {
    strict.strictEqual(
      classify('rand.Seed(time.Now().UnixNano())', 'go'),
      'safe'
    );
    strict.strictEqual(classify('salt := rand.Intn(n)', 'go'), 'review');
  });

  it('requires a whole word for a C# timing comparison', () => {
    strict.strictEqual(
      analyzeFor('csharp', 'if (algorithmDigestName == config) {}').review
        .length,
      0
    );
    strict.strictEqual(
      analyzeFor('csharp', 'if (hmac == expected) {}').review.length,
      1
    );
  });

  it('recognizes canonical safe crypto so it is not invalid', () => {
    strict.strictEqual(
      classify('cipher = AES.new(key, AES.MODE_GCM)', 'python'),
      'safe'
    );
    strict.strictEqual(classify('let c = Aes256Gcm::new(key)', 'rust'), 'safe');
  });

  it('still sees the security context after a closed block comment', () => {
    const result = analyzeFor(
      'javascript',
      '/* setup */\nconst token = Math.random().toString(36)'
    );

    strict.strictEqual(result.review.length, 1);
  });
});

describe('analyze dispatches by file extension and isolates languages', () => {
  it('routes a Go file to the Go rules', () => {
    strict.ok(
      analyze('cipher.go', 'block, _ := des.NewCipher(key)').findings.length >=
        1
    );
  });

  it('skips a file of an unknown extension', () => {
    const result = analyze('notes.txt', 'des.NewCipher(key)');

    strict.strictEqual(result.findings.length, 0);
    strict.strictEqual(result.review.length, 0);
  });

  it('does not read a JavaScript cipher under python', () => {
    strict.strictEqual(
      analyzeFor('python', 'createCipher("aes-256-cbc", key)').findings.length,
      0
    );
  });
});
