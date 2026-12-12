import type { JwtVerdict } from '../../../src/types/hooks/jwt.js';
import type { LanguageId } from '../../../src/types/scan.js';
import { describe, it, strict } from 'poku';
import { analyze, analyzeFor, classify } from '../../../src/hooks/jwt/jwt.js';

const expectAll = (
  verdict: JwtVerdict,
  cases: [snippet: string, language: LanguageId][]
): void => {
  for (const [snippet, language] of cases)
    it(`classifies ${JSON.stringify(snippet)} (${language}) as ${verdict}`, () => {
      strict.strictEqual(classify(snippet, language), verdict);
    });
};

describe('classify proves an unsafe allowlist or disabled verification across languages', () => {
  expectAll('unsafe', [
    ['jwt.verify(t, k, { algorithms: ["none"] })', 'javascript'],
    ['jwt.verify(t, k, { algorithms: ["RS256", "HS256"] })', 'javascript'],
    ['jwt.verify(t, k, { algorithms: [decoded.header.alg] })', 'javascript'],
    ['jwt.decode(token, key, algorithms=["none"])', 'python'],
    ['jwt.decode(token, key, algorithms=[header["alg"]])', 'python'],
    ['jwt.decode(token, key, algorithms=header["alg"])', 'python'],
    ['jwt.decode(token, key, algorithms=[header.get("alg")])', 'python'],
    [
      'jwt.decode(token, key, algorithms=jwt.get_unverified_header(token)["alg"])',
      'python',
    ],
    ['JWT::decode($jwt, new Key($publicKeyPem, $header->alg))', 'php'],
    ['jwt.decode(token, key, options={"verify_signature": False})', 'python'],
    ['token, _, err := jwt.ParseUnverified(tokenString, claims)', 'go'],
    ['Jwts.parser().unsecured().build().parseClaimsJwt(jwt)', 'java'],
    ["JWT::decode($jwt, new Key($key, 'none'))", 'php'],
    ['JWT.decode(token, key, false)', 'ruby'],
    ['validation.insecure_disable_signature_validation();', 'rust'],
    [
      'var p = new TokenValidationParameters { RequireSignedTokens = false };',
      'csharp',
    ],
  ]);
});

describe('classify leads a verify with no allowlist it can read to a version check, never to proof', () => {
  expectAll('unpinned', [
    ['jwt.verify(token, secret)', 'javascript'],
    ['jwt.verify(token, key, options)', 'javascript'],
    ['jwt.verify(token, key, { algorithms: ALLOWED })', 'javascript'],
    ['jwt.decode(token, key)', 'python'],
    ['jwt.decode(token, key, algorithms=ALLOWED)', 'python'],
    ['token, err := jwt.Parse(tokenString, keyFunc)', 'go'],
    ['JWT.decode(token, key)', 'ruby'],
  ]);
});

describe('classify leads an alg read from a key or a config to a manual check, never to proof', () => {
  expectAll('unpinned', [
    [
      'jwt.verify(token, key.getPublicKey(), { algorithms: [key.alg] })',
      'javascript',
    ],
    ['jwt.verify(token, key, { algorithms: [config.jwt.alg] })', 'javascript'],
    ['jwt.decode(token, key, algorithms=[jwk["alg"]])', 'python'],
  ]);
});

describe("classify follows the token's own alg into the name that holds it", () => {
  expectAll('unsafe', [
    [
      'alg = jwt.get_unverified_header(token)["alg"]\njwt.decode(token, key, algorithms=[alg])',
      'python',
    ],
    [
      'const { alg } = jwt.decode(token, { complete: true }).header;\njwt.verify(token, key, { algorithms: [alg] })',
      'javascript',
    ],
  ]);
});

describe('classify never reads a comment inside an allowlist as part of it', () => {
  expectAll('safe', [
    [
      "jwt.verify(token, key, {\n  algorithms: [\n    'RS256', // never trust header.alg\n  ],\n})",
      'javascript',
    ],
    [
      'jwt.decode(\n    token,\n    key,\n    algorithms=["RS256",  # never header["alg"]\n    ],\n)',
      'python',
    ],
  ]);
});

describe('classify reads the allowlist where the snippet declares the options a verify passes', () => {
  expectAll('safe', [
    [
      'const options = { algorithms: ["RS256"] };\n\n\n\n\n\n\njwt.verify(token, key, options)',
      'javascript',
    ],
    [
      'const ALLOWED = ["RS256"];\njwt.verify(token, key, { algorithms: ALLOWED })',
      'javascript',
    ],
    [
      'const BASE = { algorithms: ["RS256"] };\njwt.verify(token, key, { ...BASE, audience })',
      'javascript',
    ],
    [
      'const options = { algorithms: ["RS256"] };\njwt.verify(token, key, options, (err, decoded) => {\n  if (err) {\n    return fail(err);\n  }\n\n  audit(decoded);\n  next(decoded);\n});',
      'javascript',
    ],
    [
      'var methods = []string{"RS256"}\njwt.Parse(s, keyFunc, jwt.WithValidMethods(methods))',
      'go',
    ],
    [
      'options = {"algorithms": ["RS256"]}\n\n\n\n\n\n\njwt.decode(token, key, **options)',
      'python',
    ],
  ]);
  expectAll('unsafe', [
    [
      'ALLOWED = ["RS256", "HS256"]\njwt.decode(token, key, algorithms=ALLOWED)',
      'python',
    ],
    [
      'const options = { algorithms: ["none"] };\n\n\n\n\n\n\njwt.verify(token, key, options)',
      'javascript',
    ],
    [
      'const ALLOWED = ["RS256", "HS256"];\njwt.verify(token, key, { algorithms: ALLOWED })',
      'javascript',
    ],
  ]);
});

describe('classify reports a soundly or implicitly pinned verify as safe', () => {
  expectAll('safe', [
    ['jwt.verify(token, secret, { algorithms: ["HS256"] })', 'javascript'],
    ['await jwtVerify(token, key, { algorithms: ["RS256"] })', 'javascript'],
    ['await jwtVerify(token, JWKS)', 'javascript'],
    ['jwt.decode(token, key, algorithms=["HS256"])', 'python'],
    ['jwt.Parse(t, kf, jwt.WithValidMethods([]string{"RS256"}))', 'go'],
    [
      'jwt.Parse(s, func(token *jwt.Token) (interface{}, error) {\n\tif _, ok := token.Method.(*jwt.SigningMethodHMAC); !ok {\n\t\treturn nil, errUnexpected\n\t}\n\treturn secret, nil\n})',
      'go',
    ],
    ['Jwts.parser().verifyWith(key).build().parseSignedClaims(jwt)', 'java'],
    ["JWT::decode($jwt, new Key($key, 'HS256'))", 'php'],
    ["JWT.decode(token, key, true, { algorithm: 'HS256' })", 'ruby'],
    [
      'decode::<Claims>(&token, &key, &Validation::new(Algorithm::HS256))',
      'rust',
    ],
  ]);
});

describe('classify reports a snippet with no verify call as invalid', () => {
  expectAll('invalid', [
    ['jwt.sign(payload, secret)', 'javascript'],
    ['jwt.encode(payload, key, algorithm="HS256")', 'python'],
    ['JWT decoded = JWT.decode(token);', 'java'],
    ['const x = 1', 'javascript'],
    ['', 'javascript'],
  ]);
});

describe('classify never flags ordinary same-name calls', () => {
  for (const [snippet, language] of [
    ['mockService.verify(payload);', 'java'],
    ['logger.info("verifying token with RS256")', 'java'],
    ['const decoded = jwt.decode(token);', 'javascript'],
    ['requests.get(url, verify=False)', 'python'],
    ['admin.auth().verifyIdToken(idToken)', 'javascript'],
  ] as [string, LanguageId][])
    it(`leaves ${JSON.stringify(snippet)} (${language}) unflagged`, () => {
      strict(!['unsafe', 'unpinned'].includes(classify(snippet, language)));
    });
});

describe('analyze flags an unpinned verify across its option window', () => {
  it('leads a JS verify whose options omit the algorithms pin to a manual check', () => {
    const result = analyze(
      'auth.ts',
      'const payload = jwt.verify(token, secret, {\n  audience: "app",\n  issuer: "me",\n})'
    );

    strict.deepStrictEqual(
      [result.findings.length, result.review.length],
      [0, 1]
    );
  });

  it('reads an allowlist declared far above the verify that passes it', () => {
    const result = analyze(
      'auth.ts',
      'const VERIFY = { algorithms: ["RS256"], audience: "app" };\n\n\n\n\n\n\nexport const check = (token) => jwt.verify(token, PUBLIC_KEY, VERIFY);'
    );

    strict.deepStrictEqual(
      [result.findings.length, result.review.length],
      [0, 0]
    );
  });

  it('never lets a pin declared for one verify clear another that passes the same name', () => {
    const result = analyze(
      'auth.ts',
      "exports.verifyAccess = (token) => {\n  const options = { algorithms: ['RS256'] };\n  return jwt.verify(token, PUBLIC_KEY, options);\n};\n\nexports.verifyLegacy = (token) => {\n  const options = { audience: 'legacy' };\n  return jwt.verify(token, LEGACY_SECRET, options);\n};"
    );

    strict.deepStrictEqual(
      [result.findings.length, result.review.length],
      [0, 1]
    );
  });

  it('never reads a keyword argument of one decode as a declaration another decode passes', () => {
    const result = analyze(
      'auth.py',
      'def verify_access(token):\n    return jwt.decode(\n        token,\n        key=PUBLIC_KEY,\n        algorithms=["RS256"],\n    )\n\ndef verify_legacy(token, key):\n    return jwt.decode(token, key)'
    );

    strict.deepStrictEqual(
      [result.findings.length, result.review.length],
      [0, 1]
    );
  });

  it('passes a JS verify that pins algorithms in the option window', () => {
    const result = analyze(
      'auth.ts',
      'const payload = jwt.verify(token, secret, {\n  algorithms: ["RS256"],\n})'
    );

    strict.strictEqual(result.findings.length, 0);
  });

  it('routes a Go file to the Go rules', () => {
    strict.strictEqual(
      analyzeFor('go', 'token, err := jwt.Parse(tokenString, keyFunc)').review
        .length,
      1
    );
  });

  it('skips a file of an unknown extension', () => {
    strict.strictEqual(
      analyze('notes.txt', 'jwt.verify(token, secret)').findings.length,
      0
    );
  });
});
