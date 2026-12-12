import { describe, it, strict } from 'poku';
import { HOOK_DEADLINE_SECONDS } from '../../../src/core/hook-deadline.js';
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

  it('flags encryption disabled under any encryption attribute, never one commented out, enabled, or an extra layer over the platform encryption', () => {
    const disabled = [
      'resource "aws_db_instance" "d" { storage_encrypted = false }',
      'resource "aws_ebs_volume" "v" { encrypted = false }',
      'resource "aws_elasticache_replication_group" "r" { at_rest_encryption_enabled = false }',
      'resource "aws_elasticsearch_domain" "e" { encrypt_at_rest { enabled = false } }',
      'resource "aws_opensearch_domain" "o" { node_to_node_encryption { enabled = false } }',
      'resource "aws_codebuild_project" "b" { artifacts { encryption_disabled = true } }',
    ].map((tf) => classify(tf, 'terraform'));
    const kept = [
      'resource "aws_db_instance" "d" { storage_encrypted = true }',
      '# storage_encrypted = false',
      'resource "azurerm_storage_account" "s" { infrastructure_encryption_enabled = false }',
      'resource "azurerm_kubernetes_cluster" "k" { default_node_pool { host_encryption_enabled = false } }',
      'resource "azurerm_kusto_cluster" "k" { double_encryption_enabled = false }',
    ].map((tf) => analyze(tf, 'terraform').findings.length);

    strict.deepStrictEqual(disabled, Array(6).fill('encryption-disabled'));
    strict.deepStrictEqual(kept, [0, 0, 0, 0, 0]);
  });

  it('treats an Allow statement with NotAction or NotPrincipal as a wildcard and one with NotResource as a lead, never a Deny one', () => {
    const allows = [
      'policy = jsonencode({ Statement = [{ Effect = "Allow", NotAction = "iam:*", Resource = "arn:aws:s3:::b/*" }] })',
      'statement {\n  not_actions = ["iam:*"]\n  resources   = ["arn:aws:s3:::b"]\n}',
      'statement {\n  not_principals {\n    type        = "AWS"\n    identifiers = ["arn:aws:iam::1:root"]\n  }\n}',
      '{"Statement":[{"Effect":"Allow","NotResource":"arn:aws:s3:::secret/*","Action":"s3:GetObject"}]}',
    ].map((tf) => classify(tf, 'terraform'));
    const denies = [
      'statement {\n  effect      = "Deny"\n  not_actions = ["s3:GetObject"]\n  resources   = ["arn:aws:s3:::b/*"]\n}',
      '{"Statement":[{"Effect":"Deny","NotAction":["s3:GetObject"],"Resource":"*"}]}',
    ].map((tf) => classify(tf, 'terraform'));

    strict.deepStrictEqual(allows, [
      'iam-wildcard',
      'iam-wildcard',
      'iam-wildcard',
      'iam-broad-scope',
    ]);
    strict.deepStrictEqual(denies, ['safe', 'safe']);
  });

  it('flags a public database and a public-write ACL, and leads a public-read ACL to a manual check', () => {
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
    strict.strictEqual(readOnly.review.length, 1);
  });

  it('reads a wildcard in a jsonencode object or a Principal object, and judges each statement by its own effect', () => {
    const wildcards = [
      'policy = jsonencode({ Statement = [{ Effect = "Allow", Action = "*", Resource = "*" }] })',
      'policy = jsonencode({ Statement = [{ Effect = "Allow", Principal = { AWS = "*" }, Action = "s3:PutObject" }] })',
      '{"Statement":[{"Effect":"Allow","Principal":{"AWS":"*"},"Action":"sts:AssumeRole"}]}',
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

describe('an IAM wildcard earns the tier its statement supports', () => {
  it('leads a resource wildcard, or a principal wildcard a condition may scope, to a manual check', () => {
    const leads = [
      'policy = jsonencode({\n  Statement = [{\n    Effect   = "Allow"\n    Action   = ["ecr:GetAuthorizationToken", "logs:PutLogEvents"]\n    Resource = "*"\n  }]\n})',
      'data "aws_iam_policy_document" "exec" {\n  statement {\n    actions   = ["ecr:GetAuthorizationToken"]\n    resources = ["*"]\n  }\n}',
      'assume_role_policy = jsonencode({\n  Statement = [{\n    Effect    = "Allow"\n    Principal = { AWS = "*" }\n    Action    = "sts:AssumeRole"\n    Condition = { StringEquals = { "aws:PrincipalOrgID" = "o-a1b2c3d4e5" } }\n  }]\n})',
      'data "aws_iam_policy_document" "queue" {\n  statement {\n    effect = "Allow"\n    principals {\n      type        = "*"\n      identifiers = ["*"]\n    }\n    actions   = ["sqs:SendMessage"]\n    resources = ["arn:aws:sqs:*:*:queue"]\n    condition {\n      test     = "ArnEquals"\n      variable = "aws:SourceArn"\n      values   = [aws_s3_bucket.bucket.arn]\n    }\n  }\n}',
      '{"Statement":[{"Effect":"Deny","Principal":"*","Action":"execute-api:Invoke","Resource":"execute-api:/*","Condition":{"StringNotEquals":{"aws:sourceVpce":"vpce-1a2b3c4d"}}},{"Effect":"Allow","Principal":"*","Action":"execute-api:Invoke","Resource":"execute-api:/*"}]}',
    ].map((tf) => classify(tf, 'terraform'));

    strict.deepStrictEqual(leads, Array(5).fill('iam-broad-scope'));
  });

  it('stays silent on the resource of a key policy and on a policy that only caps what IAM grants', () => {
    const capped = [
      'resource "aws_kms_key" "k" {\n  policy = jsonencode({\n    Statement = [{\n      Effect    = "Allow"\n      Principal = { AWS = "arn:aws:iam::111122223333:root" }\n      Action    = "kms:*"\n      Resource  = "*"\n    }]\n  })\n}',
      'resource "aws_organizations_policy" "allow_list" {\n  content = jsonencode({\n    Statement = [{ Effect = "Allow", Action = ["s3:*", "ec2:*"], Resource = "*" }]\n  })\n}',
      'resource "aws_vpc_endpoint_policy" "e" {\n  policy = jsonencode({\n    "Statement" : [{ "Effect" : "Allow", "Principal" : { "AWS" : "*" }, "Action" : ["dynamodb:*"], "Resource" : "*" }]\n  })\n}',
    ].map((tf) => classify(tf, 'terraform'));

    strict.deepStrictEqual(capped, ['safe', 'safe', 'safe']);
  });

  it('flags a principal wildcard inside a key policy', () => {
    const tf =
      'resource "aws_kms_key" "k" {\n  policy = jsonencode({\n    Statement = [{ Effect = "Allow", Principal = { AWS = "*" }, Action = "kms:Decrypt", Resource = "*" }]\n  })\n}';

    strict.strictEqual(classify(tf, 'terraform'), 'iam-wildcard');
  });

  it('leads a bucket policy that lets anyone read its objects to a manual check, as a public-read ACL', () => {
    const tf =
      'resource "aws_s3_bucket_policy" "site" {\n  policy = jsonencode({\n    Statement = [{ Effect = "Allow", Principal = "*", Action = "s3:GetObject", Resource = "arn:aws:s3:::site/*" }]\n  })\n}';
    const verdict = classify(tf, 'terraform');
    const analysis = analyze(tf, 'terraform');

    strict.strictEqual(verdict, 'public-read-policy');
    strict.strictEqual(analysis.findings.length, 0);
    strict.strictEqual(analysis.review.length, 1);
  });

  it('judges a crafted policy of Deny statements inside the hook deadline', () => {
    const statement = `{ effect = "Deny"\n${'Action = "*"\n'.repeat(1500)}}\n`;
    const started = performance.now();
    const verdict = classify(statement.repeat(200), 'terraform');
    const elapsed = performance.now() - started;

    strict.strictEqual(verdict, 'safe');
    strict(
      elapsed < HOOK_DEADLINE_SECONDS * 1000,
      `the judgment ran for ${elapsed}ms`
    );
  });
});

describe('a secret-named literal earns the tier the secrets checker gives it, on every path', () => {
  const providerToken = `ghp_${'a1B2c3D4e5F6'.repeat(3)}`;

  it('proves a provider credential bound to a secret-named ARG, ENV, attribute, or variable default', () => {
    const verdicts = [
      classify(`ENV GITHUB_TOKEN=${providerToken}`, 'dockerfile'),
      classify(`ARG GITHUB_TOKEN="${providerToken}"`, 'dockerfile'),
      classify(
        `resource "github_actions_secret" "s" {\n  token = "${providerToken}"\n}`,
        'terraform'
      ),
      classify(
        `variable "github_token" {\n  default = "${providerToken}"\n}`,
        'terraform'
      ),
    ];

    strict.deepStrictEqual(verdicts, Array(4).fill('secret-in-data'));
  });

  it('leads any other literal bound to a secret-named ARG, ENV, attribute, or variable default to a manual check', () => {
    const dockerfiles = [
      'ENV DB_PASSWORD=hunter2hunter2',
      'ARG API_TOKEN="abc123def456"',
      'ENV DB_PASSWORD hunter2hunter2',
      'ENV A=1 CLIENT_SECRET=s3cr3tvalue',
      'ENV POSTGRES_PASSWORD=postgres',
      'ENV DB_HOST=db \\\n    DB_PASSWORD=hunter2hunter2',
    ].map((dockerfile) => classify(dockerfile, 'dockerfile'));
    const terraform = [
      'variable "db_password" {\n  sensitive = true\n  default   = "S3cr3tP4ss!xyz"\n}',
      'resource "aws_db_instance" "d" {\n  db_password = "s3cr3tLiteralValue"\n}',
    ].map((tf) => classify(tf, 'terraform'));

    strict.deepStrictEqual(dockerfiles, Array(6).fill('possible-secret'));
    strict.deepStrictEqual(terraform, Array(2).fill('possible-secret'));
  });

  it('stays silent on a placeholder, a public value, a reference, or a name that only mentions a secret', () => {
    const dockerfiles = [
      'ENV KC_DB_PASSWORD=<DBPASSWORD>',
      'ENV AUTH_TOKEN=changeme',
      'ARG NEXT_PUBLIC_MAPBOX_TOKEN=pk.eyJ1IjoiYWNtZSJ9.Zm9vYmFy',
      'ENV DB_SECRET_ARN=arn:aws:secretsmanager:us-east-1:123456789012:secret:prod/db',
      'ARG NPM_TOKEN',
      'ENV DB_PASSWORD=$DB_PASSWORD',
      'ENV DB_PASSWORD_FILE=/run/secrets/db',
      'ENV TOKEN_URL=https://auth.example.com/token',
      'ENV NODE_ENV=production',
    ].map((dockerfile) => classify(dockerfile, 'dockerfile'));
    const terraform = [
      'variable "db_password" {\n  default = "changeme"\n}',
      'variable "db_password" {\n  sensitive = true\n}',
      'variable "api_token" {\n  default = "${var.other}"\n}',
      'variable "token_url" {\n  default = "https://auth.example.com/oauth/token"\n}',
      'variable "db_password_secret_name" {\n  default = "prod-db-password"\n}',
      'variable "region" {\n  default = "us-east-1-long"\n}',
      'resource "x" "y" {\n  password_policy = "strict-mode"\n}',
    ].map((tf) => classify(tf, 'terraform'));

    strict.deepStrictEqual(dockerfiles, Array(9).fill('safe'));
    strict.deepStrictEqual(terraform, Array(7).fill('safe'));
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

  it('flags every download piped or substituted into a shell or an interpreter, never one saved, checked, and then run, or parsed as data', () => {
    const unverified = [
      'RUN curl -fsSL https://x.io/i.sh | /bin/sh',
      'RUN curl -fsSL https://x.io/i.sh | /usr/bin/env bash',
      'RUN wget -qO- https://x.io/i.sh | tee /tmp/i.sh | sh',
      'RUN bash -c "$(curl -fsSL https://x.io/i.sh)"',
      'RUN bash <(curl -fsSL https://x.io/i.sh)',
      'RUN curl -fsSL https://x.io/i.sh | sh && sha256sum /usr/bin/tool',
      'RUN echo "abc  /tmp/x" | sha256sum -c - && curl -fsSL https://x.sh | bash',
      'RUN curl -sS https://getcomposer.org/installer | php -- --install-dir=/usr/local/bin',
      'RUN curl -sSL https://install.python-poetry.org | python3 -',
      'RUN curl -fsSL https://deb.nodesource.com/setup_lts.x | sudo -E bash -',
    ].map((dockerfile) => classify(dockerfile, 'dockerfile'));
    const kept = [
      'RUN curl -fsSL https://x.io/i.sh -o i.sh && echo "abc  i.sh" | sha256sum -c - && sh i.sh',
      'RUN curl -fsSL https://x.io/i.sh -o i.sh && sha256sum -c i.sh.sha256 && cat i.sh | sh',
      'RUN curl -fsSL https://x.io/key.gpg | gpg --dearmor -o /usr/share/keyrings/x.gpg',
      `RUN curl -s https://api.github.com/repos/x/y/releases/latest | python3 -c "import sys, json; print(json.load(sys.stdin)['tag_name'])"`,
    ].map((dockerfile) => analyze(dockerfile, 'dockerfile').findings.length);

    strict.deepStrictEqual(unverified, Array(10).fill('curl-pipe'));
    strict.deepStrictEqual(kept, [0, 0, 0, 0]);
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

  it("reads a run block only up to its step's next key, so a value mapped into env after it stays silent", () => {
    const steps = [
      'on: pull_request_target\njobs:\n  x:\n    steps:\n      - run: |\n          echo "$BRANCH"\n        env:\n          BRANCH: ${{ github.head_ref }}',
      'on: pull_request_target\njobs:\n  x:\n    steps:\n      - run: |\n          echo "$TITLE"\n        env:\n          TITLE: ${{ github.event.pull_request.title }}',
    ].map((wf) => classify(wf, 'github-actions'));

    strict.deepStrictEqual(steps, ['safe', 'safe']);
  });

  it('flags a branch name from workflow_run.head_branch interpolated into a run block', () => {
    const wf =
      'on: workflow_run\njobs:\n  x:\n    steps:\n      - run: echo "${{ github.event.workflow_run.head_branch }}"';

    strict.strictEqual(classify(wf, 'github-actions'), 'script-injection');
  });

  it('reads github.head_ref only where a pull request or a calling workflow sets it', () => {
    const steps =
      'jobs:\n  x:\n    steps:\n      - run: echo "${{ github.head_ref || github.ref_name }}"';
    const verdicts = [
      'on:\n  push:\n    branches: [main]',
      'on: [push, pull_request_target]',
      'on:\n  workflow_call:',
    ].map((triggers) => classify(`${triggers}\n${steps}`, 'github-actions'));

    strict.deepStrictEqual(verdicts, [
      'safe',
      'script-injection',
      'script-injection',
    ]);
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
