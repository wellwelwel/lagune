import { describe, it, strict } from 'poku';
import { analyze, classify } from '../../../src/hooks/infra/analyze.js';
import { infraKindOf } from '../../../src/hooks/infra/kind.js';

describe('infraKindOf recognizes IaC file types', () => {
  const cases: Array<[string, string | null]> = [
    ['infra/main.tf', 'terraform'],
    ['modules/vpc/network.tf.json', 'terraform'],
    ['Dockerfile', 'dockerfile'],
    ['docker/Dockerfile.prod', 'dockerfile'],
    ['build/app.dockerfile', 'dockerfile'],
    ['.github/workflows/ci.yml', 'github-actions'],
    ['.github/actions/setup/action.yaml', 'github-actions'],
    ['src/app.ts', null],
    ['config.yaml', null],
  ];

  for (const [path, kind] of cases)
    it(`maps ${path} to ${kind}`, () => {
      strict.strictEqual(infraKindOf(path), kind);
    });
});

describe('terraform findings', () => {
  it('flags a security group open to 0.0.0.0/0 on a sensitive port', () => {
    const tf = `resource "aws_security_group" "db" {
  ingress {
    from_port   = 5432
    to_port     = 5432
    cidr_blocks = ["0.0.0.0/0"]
  }
}`;
    strict.ok(analyze(tf, 'terraform').findings.length >= 1);
    strict.strictEqual(classify(tf, 'terraform'), 'public-ingress');
  });

  it('passes a security group open only on 443', () => {
    const tf = `ingress {
  from_port   = 443
  to_port     = 443
  cidr_blocks = ["0.0.0.0/0"]
}`;
    strict.strictEqual(analyze(tf, 'terraform').findings.length, 0);
  });

  it('flags a wildcard IAM action', () => {
    strict.strictEqual(
      classify('actions = ["*"]', 'terraform'),
      'iam-wildcard'
    );
  });

  it('flags encryption disabled under any encryption attribute, never one commented out or enabled', () => {
    const disabled = [
      'resource "aws_db_instance" "d" { storage_encrypted = false }',
      'resource "aws_ebs_volume" "v" { encrypted = false }',
      'resource "aws_elasticache_replication_group" "r" { at_rest_encryption_enabled = false }',
      'resource "aws_elasticsearch_domain" "e" { encrypt_at_rest { enabled = false } }',
    ].map((tf) => classify(tf, 'terraform'));
    const kept = [
      'resource "aws_db_instance" "d" { storage_encrypted = true }',
      '# storage_encrypted = false',
    ].map((tf) => analyze(tf, 'terraform').findings.length);

    strict.deepStrictEqual(disabled, Array(4).fill('encryption-disabled'));
    strict.deepStrictEqual(kept, [0, 0]);
  });

  it('treats an Allow statement with NotAction, NotResource, or NotPrincipal as a wildcard, never a Deny one', () => {
    const allows = [
      'policy = jsonencode({ Statement = [{ Effect = "Allow", NotAction = "iam:*", Resource = "arn:aws:s3:::b/*" }] })',
      'statement {\n  not_actions = ["iam:*"]\n  resources   = ["arn:aws:s3:::b"]\n}',
      '{"Statement":[{"Effect":"Allow","NotResource":"arn:aws:s3:::secret/*","Action":"s3:GetObject"}]}',
      'statement {\n  not_principals {\n    type        = "AWS"\n    identifiers = ["arn:aws:iam::1:root"]\n  }\n}',
    ].map((tf) => classify(tf, 'terraform'));
    const denies = [
      'statement {\n  effect      = "Deny"\n  not_actions = ["s3:GetObject"]\n  resources   = ["arn:aws:s3:::b/*"]\n}',
      '{"Statement":[{"Effect":"Deny","NotAction":["s3:GetObject"],"Resource":"*"}]}',
    ].map((tf) => analyze(tf, 'terraform').findings.length);

    strict.deepStrictEqual(allows, Array(4).fill('iam-wildcard'));
    strict.deepStrictEqual(denies, [0, 0]);
  });

  it('flags a public database and a public-write ACL, and advises on a public-read ACL', () => {
    const verdicts = [
      'resource "aws_db_instance" "d" { publicly_accessible = true }',
      'resource "aws_s3_bucket_acl" "a" { acl = "public-read-write" }',
      'resource "google_storage_bucket_acl" "g" { predefined_acl = "publicReadWrite" }',
      'resource "aws_s3_bucket_acl" "a" { acl = "public-read" }',
      'resource "aws_s3_bucket_acl" "a" { acl = "private" }',
      'resource "aws_db_instance" "d" { publicly_accessible = false }',
    ].map((tf) => classify(tf, 'terraform'));
    const readOnly = analyze(
      'resource "aws_s3_bucket_acl" "a" { acl = "public-read" }',
      'terraform'
    );

    strict.deepStrictEqual(verdicts, [
      'public-database',
      'public-write-acl',
      'public-write-acl',
      'public-read-acl',
      'safe',
      'safe',
    ]);
    strict.strictEqual(readOnly.findings.length, 0);
    strict.strictEqual(readOnly.advisory.length, 1);
  });

  it('flags a literal default on a secret-named variable, never one with no default or a reference', () => {
    const literal =
      'variable "db_password" {\n  sensitive = true\n  default   = "S3cr3tP4ss!xyz"\n}';
    const kept = [
      'variable "db_password" {\n  sensitive = true\n}',
      'variable "region" {\n  default = "us-east-1-long"\n}',
      'variable "api_token" {\n  default = "${var.other}"\n}',
    ].map((tf) => analyze(tf, 'terraform').findings.length);

    strict.strictEqual(classify(literal, 'terraform'), 'secret-in-data');
    strict.deepStrictEqual(kept, [0, 0, 0]);
  });

  it('reads a wildcard in a jsonencode object or a Principal object, and judges each statement by its own effect', () => {
    const wildcards = [
      'policy = jsonencode({ Statement = [{ Effect = "Allow", Action = "*", Resource = "*" }] })',
      'policy = jsonencode({ Statement = [{ Effect = "Allow", Principal = { AWS = "*" }, Action = "s3:GetObject" }] })',
      '{"Statement":[{"Effect":"Allow","Principal":{"AWS":"*"},"Action":"s3:GetObject"}]}',
      'statement {\n  effect    = "Allow"\n  actions   = ["*"]\n  resources = ["*"]\n}\nstatement {\n  effect    = "Deny"\n  actions   = ["s3:DeleteBucket"]\n}',
      'data "aws_iam_policy_document" "d" {\n  statement {\n    effect  = "Deny"\n    actions = ["s3:DeleteBucket"]\n  }\n  statement {\n    actions   = ["*"]\n    resources = ["*"]\n  }\n}',
    ].map((tf) => classify(tf, 'terraform'));
    const guardrails = [
      'statement {\n  effect    = "Deny"\n  actions   = ["*"]\n  resources = ["*"]\n  condition {\n    test = "Bool"\n  }\n}',
      '{"Statement":[{"Effect":"Deny","Principal":"*","Action":"s3:*","Resource":"*","Condition":{"Bool":{"aws:SecureTransport":"false"}}}]}',
    ].map((tf) => analyze(tf, 'terraform').findings.length);

    strict.deepStrictEqual(wildcards, Array(5).fill('iam-wildcard'));
    strict.deepStrictEqual(guardrails, [0, 0]);
  });

  it('flags a git module without a pinned ref', () => {
    strict.strictEqual(
      classify('source = "git::https://example.com/vpc.git"', 'terraform'),
      'unpinned-module'
    );
    strict.strictEqual(
      classify(
        'source = "git::https://example.com/vpc.git?ref=abc123"',
        'terraform'
      ),
      'safe'
    );
  });
});

describe('dockerfile findings and advisories', () => {
  it('flags a final image that explicitly runs as root', () => {
    strict.strictEqual(
      classify('FROM node:20\nUSER root\nRUN npm ci', 'dockerfile'),
      'root-user'
    );
  });

  it('does not flag a missing USER line (base-image default is unknown)', () => {
    const df = 'FROM gcr.io/distroless/nodejs:nonroot\nCOPY app /app';

    strict.strictEqual(analyze(df, 'dockerfile').findings.length, 0);
    strict.notStrictEqual(classify(df, 'dockerfile'), 'root-user');
  });

  it('does not flag a transient builder-stage USER root when the final stage is not root', () => {
    const df =
      'FROM node:20 AS build\nUSER root\nRUN apt-get install -y g++\n\nFROM gcr.io/distroless/nodejs:nonroot\nCOPY --from=build /app /app';

    strict.strictEqual(analyze(df, 'dockerfile').findings.length, 0);
  });

  it('flags a curl pipe into a shell without verification', () => {
    strict.strictEqual(
      classify('USER node\nRUN curl https://x.sh | sh', 'dockerfile'),
      'curl-pipe'
    );
  });

  it('flags every download piped or substituted into a shell, never one saved, checked, and then run', () => {
    const unverified = [
      'RUN curl -fsSL https://x.io/i.sh | /bin/sh',
      'RUN curl -fsSL https://x.io/i.sh | /usr/bin/env bash',
      'RUN wget -qO- https://x.io/i.sh | tee /tmp/i.sh | sh',
      'RUN bash -c "$(curl -fsSL https://x.io/i.sh)"',
      'RUN bash <(curl -fsSL https://x.io/i.sh)',
      'RUN curl -fsSL https://x.io/i.sh | sh && sha256sum /usr/bin/tool',
      'RUN echo "abc  /tmp/x" | sha256sum -c - && curl -fsSL https://x.sh | bash',
    ].map((dockerfile) => classify(dockerfile, 'dockerfile'));
    const kept = [
      'RUN curl -fsSL https://x.io/i.sh -o i.sh && echo "abc  i.sh" | sha256sum -c - && sh i.sh',
      'RUN curl -fsSL https://x.io/i.sh -o i.sh && sha256sum -c i.sh.sha256 && cat i.sh | sh',
      'RUN curl -fsSL https://x.io/key.gpg | gpg --dearmor -o /usr/share/keyrings/x.gpg',
    ].map((dockerfile) => analyze(dockerfile, 'dockerfile').findings.length);

    strict.deepStrictEqual(unverified, Array(7).fill('curl-pipe'));
    strict.deepStrictEqual(kept, [0, 0, 0]);
  });

  it('flags a secret-named ARG or ENV with a literal value, never a reference, a path, or a bare ARG', () => {
    const baked = [
      'ENV DB_PASSWORD=hunter2hunter2',
      'ARG API_TOKEN="abc123def456"',
      'ENV DB_PASSWORD hunter2hunter2',
      'ENV A=1 CLIENT_SECRET=s3cr3tvalue',
    ].map((dockerfile) => classify(dockerfile, 'dockerfile'));
    const kept = [
      'ARG NPM_TOKEN',
      'ENV DB_PASSWORD=$DB_PASSWORD',
      'ENV DB_PASSWORD_FILE=/run/secrets/db',
      'ENV TOKEN_URL=https://auth.example.com/token',
      'ENV NODE_ENV=production',
    ].map((dockerfile) => analyze(dockerfile, 'dockerfile').findings.length);

    strict.deepStrictEqual(baked, Array(4).fill('secret-in-data'));
    strict.deepStrictEqual(kept, [0, 0, 0, 0, 0]);
  });

  it('treats a mutable base tag as an advisory, not a finding', () => {
    const result = analyze('FROM node:20\nUSER node', 'dockerfile');

    strict.strictEqual(result.findings.length, 0);
    strict.strictEqual(result.advisory.length, 1);
    strict.strictEqual(
      classify('FROM node:20\nUSER node', 'dockerfile'),
      'mutable-tag'
    );
  });

  it('passes a digest-pinned, non-root image', () => {
    const df = 'FROM node@sha256:aaaa\nUSER node';

    strict.strictEqual(analyze(df, 'dockerfile').findings.length, 0);
    strict.strictEqual(analyze(df, 'dockerfile').advisory.length, 0);
  });
});

describe('github-actions findings and advisories', () => {
  it('flags an untrusted event field in a run block', () => {
    const wf =
      'jobs:\n  x:\n    steps:\n      - run: echo "${{ github.event.issue.title }}"';

    strict.strictEqual(classify(wf, 'github-actions'), 'script-injection');
  });

  it('does not flag an event field an outsider cannot shape', () => {
    const wf =
      'jobs:\n  x:\n    steps:\n      - run: echo "${{ github.event.pull_request.number }}"';

    strict.strictEqual(classify(wf, 'github-actions'), 'safe');
  });

  it('flags github.head_ref in a run block and an event field in a github-script body, never one mapped into env', () => {
    const headRef = 'run: echo "${{ github.head_ref }}"';
    const githubScript = `- uses: actions/github-script@0123456789abcdef0123456789abcdef01234567
  with:
    script: |
      const title = "\${{ github.event.issue.title }}"`;
    const mapped = `env:
  BRANCH: \${{ github.head_ref }}
run: echo "$BRANCH"`;

    strict.strictEqual(classify(headRef, 'github-actions'), 'script-injection');
    strict.strictEqual(
      classify(githubScript, 'github-actions'),
      'script-injection'
    );
    strict.strictEqual(analyze(mapped, 'github-actions').findings.length, 0);
  });

  it('flags permissions: write-all', () => {
    strict.strictEqual(
      classify('permissions: write-all', 'github-actions'),
      'write-all'
    );
  });

  it('treats a tag-pinned action as an advisory', () => {
    const wf = 'steps:\n  - uses: actions/checkout@v4';

    strict.strictEqual(analyze(wf, 'github-actions').findings.length, 0);
    strict.strictEqual(classify(wf, 'github-actions'), 'unpinned-action');
  });

  it('passes a sha-pinned action', () => {
    const wf =
      'steps:\n  - uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683';

    strict.strictEqual(classify(wf, 'github-actions'), 'safe');
  });
});

describe('terraform ingress is scoped per block and range-aware', () => {
  it('does not flag 443 open to the world when a separate block opens 5432 internally', () => {
    const tf = `resource "aws_security_group" "web" {
  ingress {
    from_port   = 443
    to_port     = 443
    cidr_blocks = ["0.0.0.0/0"]
  }
  ingress {
    from_port   = 5432
    to_port     = 5432
    cidr_blocks = ["10.0.0.0/8"]
  }
  egress {
    from_port   = 0
    to_port     = 0
    protocol    = "-1"
    cidr_blocks = ["0.0.0.0/0"]
  }
}`;

    strict.strictEqual(analyze(tf, 'terraform').findings.length, 0);
  });

  it('reads a standalone ingress rule resource, never an egress one or a safe port', () => {
    const open = [
      'resource "aws_security_group_rule" "ssh" {\n  type        = "ingress"\n  from_port   = 22\n  to_port     = 22\n  cidr_blocks = ["0.0.0.0/0"]\n}',
      'resource "aws_vpc_security_group_ingress_rule" "ssh" {\n  from_port   = 22\n  to_port     = 22\n  ip_protocol = "tcp"\n  cidr_ipv4   = "0.0.0.0/0"\n}',
      'resource "aws_vpc_security_group_ingress_rule" "all" {\n  ip_protocol = "-1"\n  cidr_ipv6   = "::/0"\n}',
    ].map((tf) => classify(tf, 'terraform'));
    const kept = [
      'resource "aws_security_group_rule" "out" {\n  type        = "egress"\n  from_port   = 22\n  to_port     = 22\n  cidr_blocks = ["0.0.0.0/0"]\n}',
      'resource "aws_vpc_security_group_ingress_rule" "web" {\n  from_port   = 443\n  to_port     = 443\n  cidr_ipv4   = "0.0.0.0/0"\n}',
    ].map((tf) => analyze(tf, 'terraform').findings.length);

    strict.deepStrictEqual(open, Array(3).fill('public-ingress'));
    strict.deepStrictEqual(kept, [0, 0]);
  });

  it('flags an ingress that opens every port (0-65535) to the world', () => {
    const tf = `resource "x" "y" {
  ingress {
    from_port   = 0
    to_port     = 65535
    cidr_blocks = ["0.0.0.0/0"]
  }
}`;

    strict.strictEqual(classify(tf, 'terraform'), 'public-ingress');
  });

  it('flags an ingress with protocol "-1" open to the world', () => {
    const tf = `resource "x" "y" {
  ingress {
    protocol    = "-1"
    cidr_blocks = ["0.0.0.0/0"]
  }
}`;

    strict.strictEqual(classify(tf, 'terraform'), 'public-ingress');
  });

  it('flags a dynamic "ingress" content block open to the world on 22', () => {
    const tf = `dynamic "ingress" {
  for_each = var.rules
  content {
    from_port   = 22
    to_port     = 22
    cidr_blocks = ["0.0.0.0/0"]
  }
}`;

    strict.strictEqual(classify(tf, 'terraform'), 'public-ingress');
  });

  it('scopes the list form so a safe open block is not paired with a sensitive closed one', () => {
    const tf = `ingress = [
  { from_port = 443,  to_port = 443,  cidr_blocks = ["0.0.0.0/0"] },
  { from_port = 5432, to_port = 5432, cidr_blocks = ["10.0.0.0/8"] },
]`;

    strict.strictEqual(analyze(tf, 'terraform').findings.length, 0);
  });
});

describe('terraform, dockerfile, and github-actions coverage gaps', () => {
  it('flags a wildcard IAM action written as a JSON array', () => {
    const tf =
      'policy = jsonencode({ Statement = [{ Effect = "Allow", "Action": ["*"], "Resource": "arn" }] })';

    strict.strictEqual(classify(tf, 'terraform'), 'iam-wildcard');
  });

  it('flags a hardcoded secret in a prefixed attribute name', () => {
    const tf = `resource "aws_db_instance" "d" {
  db_password = "s3cr3tLiteralValue"
}`;

    strict.strictEqual(classify(tf, 'terraform'), 'secret-in-data');
  });

  it('does not flag a non-secret attribute that ends in a keyword', () => {
    const tf = `resource "x" "y" {
  password_policy = "strict-mode"
}`;

    strict.strictEqual(analyze(tf, 'terraform').findings.length, 0);
  });

  it('does not flag a final stage that installs as root then drops privilege', () => {
    const df =
      'FROM node:20\nUSER root\nRUN apt-get install -y g++\nUSER node\nCMD ["node"]';

    strict.notStrictEqual(classify(df, 'dockerfile'), 'root-user');
  });

  it('does not flag a github.event value mapped into env: and used as $VAR in run:', () => {
    const wf = `jobs:
  b:
    steps:
      - env:
          TITLE: \${{ github.event.issue.title }}
        run: echo "$TITLE"`;

    strict.notStrictEqual(classify(wf, 'github-actions'), 'script-injection');
  });

  it('flags default_branch interpolated into a run block', () => {
    const wf = `jobs:
  b:
    steps:
      - run: echo "\${{ github.event.repository.default_branch }}"`;

    strict.strictEqual(classify(wf, 'github-actions'), 'script-injection');
  });
});

describe('terraform comments hide only what they enclose', () => {
  const openIngress = `resource "aws_security_group" "db" {
  ingress {
    from_port   = 5432
    to_port     = 5432
    cidr_blocks = ["0.0.0.0/0"]
  }
}`;

  it('does not flag an ingress rule inside a block comment', () => {
    strict.strictEqual(
      analyze(`/*\n${openIngress}\n*/`, 'terraform').findings.length,
      0
    );
  });

  it('does not flag an ingress line commented out with // in a CRLF file', () => {
    const tf = [
      'resource "aws_security_group" "db" {',
      '  ingress {',
      '    from_port   = 5432',
      '    to_port     = 5432',
      '    // cidr_blocks = ["0.0.0.0/0"]',
      '  }',
      '}',
    ].join('\r\n');

    strict.strictEqual(analyze(tf, 'terraform').findings.length, 0);
  });

  it('still flags an open ingress after a wildcard ARN that never closes a comment', () => {
    const tf = `data "aws_iam_policy_document" "read" {
  statement {
    actions   = ["s3:GetObject"]
    resources = ["arn:aws:s3:::assets/*"]
  }
}

${openIngress}`;

    strict.strictEqual(classify(tf, 'terraform'), 'public-ingress');
  });
});

describe('dockerfile curl-pipe reads the stage the download feeds', () => {
  const cases: Array<[string, string, 'curl-pipe' | 'safe']> = [
    [
      'a download piped into sh',
      'RUN curl -fsSL https://x.sh | sh',
      'curl-pipe',
    ],
    [
      'a download piped into sudo bash',
      'RUN wget -qO- https://x.sh | sudo bash',
      'curl-pipe',
    ],
    [
      'a long download command piped into zsh',
      `RUN curl ${'-H "X: y" '.repeat(80)}https://x.sh | zsh`,
      'curl-pipe',
    ],
    [
      'a download piped into a JSON reader',
      'RUN curl -fsSL https://x/api.json | jq .name',
      'safe',
    ],
    [
      'a download piped into a tool named after a shell',
      'RUN curl -fsSL https://x.sh | shellcheck -',
      'safe',
    ],
  ];

  for (const [description, run, verdict] of cases)
    it(`reads ${description} as ${verdict}`, () => {
      strict.strictEqual(classify(`USER node\n${run}`, 'dockerfile'), verdict);
    });
});
