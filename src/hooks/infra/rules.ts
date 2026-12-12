import type {
  InfraJudge,
  InfraKind,
  InfraReading,
  InfraRule,
  InfraVerdict,
} from '../../types/hooks/infra.js';
import type { SeverityDetail } from '../../types/scan.js';
import { deepFreeze } from '../../core/collections.js';
import {
  hasCurlPipe,
  hasMutableFrom,
  imageSecretVerdictsOf,
  runsAsRoot,
} from './dockerfile.js';
import { hasScriptInjection, hasUnpinnedUses } from './github-actions.js';
import {
  disablesEncryption,
  exposesDatabase,
  grantsPublicRead,
  grantsPublicWrite,
  hasPublicIngress,
  hasUnpinnedModule,
  iamVerdictsOf,
  manifestSecretVerdictsOf,
} from './terraform.js';

const inContent =
  (matches: (content: string) => boolean) =>
  ({ content }: InfraReading): boolean =>
    matches(content);

const judgedRule = (
  tag: InfraVerdict,
  { severity, detail }: SeverityDetail
): InfraRule => ({
  tag,
  severity,
  detail,
  test: ({ judged }) => judged.has(tag),
});

export const JUDGES: Record<InfraKind, InfraJudge> = deepFreeze({
  terraform: (content) => [
    ...iamVerdictsOf(content),
    ...manifestSecretVerdictsOf(content),
  ],
  dockerfile: imageSecretVerdictsOf,
  'github-actions': () => [],
});

export const RULES: Record<InfraKind, InfraRule[]> = deepFreeze({
  terraform: [
    {
      tag: 'public-ingress',
      severity: 'finding',
      detail:
        'security group / NACL ingress open to 0.0.0.0/0 on a sensitive port',
      test: inContent(hasPublicIngress),
    },
    judgedRule('iam-wildcard', {
      severity: 'finding',
      detail:
        'IAM policy grants a wildcard Action or Principal ("*"), or allows everything but a list through NotAction or NotPrincipal',
    }),
    judgedRule('iam-broad-scope', {
      severity: 'review',
      detail:
        'IAM statement allows a wildcard Resource or NotResource, or a wildcard Principal a condition may scope: confirm the actions need "*" or the condition limits who it admits',
    }),
    judgedRule('secret-in-data', {
      severity: 'finding',
      detail:
        'a provider credential in a resource attribute or a secret-named variable default: use a secret store',
    }),
    judgedRule('possible-secret', {
      severity: 'review',
      detail:
        'literal bound to a secret-named resource attribute or variable default: confirm it is a real credential, and move any secret to a secret store',
    }),
    {
      tag: 'encryption-disabled',
      severity: 'finding',
      detail:
        'encryption explicitly disabled (encrypted, storage_encrypted, *_encryption_enabled, encrypt_at_rest, or node_to_node_encryption set to false, or encryption_disabled set to true)',
      test: inContent(disablesEncryption),
    },
    {
      tag: 'public-database',
      severity: 'finding',
      detail:
        'database reachable from the internet (publicly_accessible = true)',
      test: inContent(exposesDatabase),
    },
    {
      tag: 'public-write-acl',
      severity: 'finding',
      detail: 'bucket ACL lets anyone write (public-read-write)',
      test: inContent(grantsPublicWrite),
    },
    {
      tag: 'public-read-acl',
      severity: 'review',
      detail:
        'bucket ACL lets anyone read (public-read or authenticated-read): confirm the bucket is meant to be public, such as a static site',
      test: inContent(grantsPublicRead),
    },
    judgedRule('public-read-policy', {
      severity: 'review',
      detail:
        'bucket policy lets anyone read (Principal "*" with only s3:GetObject): confirm the bucket is meant to be public, such as a static site',
    }),
    {
      tag: 'unpinned-module',
      severity: 'finding',
      detail: 'module sourced from git without a commit-pinned ?ref=<sha>',
      test: inContent(hasUnpinnedModule),
    },
  ],
  dockerfile: [
    {
      tag: 'root-user',
      severity: 'finding',
      detail: 'final image sets USER root (or USER 0)',
      test: inContent(runsAsRoot),
    },
    judgedRule('secret-in-data', {
      severity: 'finding',
      detail:
        'a provider credential in an ARG or ENV, kept in the image history: use RUN --mount=type=secret',
    }),
    judgedRule('possible-secret', {
      severity: 'review',
      detail:
        'literal bound to a secret-named ARG or ENV, kept in the image history: confirm it is a real credential, and pass any secret with RUN --mount=type=secret',
    }),
    {
      tag: 'curl-pipe',
      severity: 'finding',
      detail:
        'RUN pipes a downloaded script into a shell or an interpreter without verification',
      test: inContent(hasCurlPipe),
    },
    {
      tag: 'mutable-tag',
      severity: 'advisory',
      detail:
        'final FROM uses a mutable tag (or is untagged), not a @sha256 digest',
      test: inContent(hasMutableFrom),
    },
  ],
  'github-actions': [
    {
      tag: 'script-injection',
      severity: 'finding',
      detail:
        'untrusted github.event field or github.head_ref interpolated into a run: or script: body',
      test: inContent(hasScriptInjection),
    },
    {
      tag: 'write-all',
      severity: 'finding',
      detail: 'workflow grants permissions: write-all',
      test: inContent((content) =>
        /permissions\s{0,16}:\s{0,16}write-all/i.test(content)
      ),
    },
    {
      tag: 'unpinned-action',
      severity: 'advisory',
      detail: 'uses: an action pinned to a tag/branch, not a full commit SHA',
      test: inContent(hasUnpinnedUses),
    },
  ],
});

export const FINDING_TAGS: ReadonlySet<InfraVerdict> = new Set(
  Object.values(RULES)
    .flat()
    .filter((rule) => rule.severity === 'finding')
    .map((rule) => rule.tag)
);
