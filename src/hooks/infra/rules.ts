import type {
  InfraKind,
  InfraRule,
  InfraVerdict,
} from '../../types/hooks/infra.js';
import { deepFreeze } from '../../core/collections.js';
import {
  bakesSecretIntoImage,
  hasCurlPipe,
  hasMutableFrom,
  runsAsRoot,
} from './dockerfile.js';
import { hasScriptInjection, hasUnpinnedUses } from './github-actions.js';
import {
  disablesEncryption,
  exposesDatabase,
  grantsPublicRead,
  grantsPublicWrite,
  hasIamWildcard,
  hasPublicIngress,
  hasSecretInData,
  hasUnpinnedModule,
} from './terraform.js';

export const RULES: Record<InfraKind, InfraRule[]> = deepFreeze({
  terraform: [
    {
      tag: 'public-ingress',
      severity: 'finding',
      detail:
        'security group / NACL ingress open to 0.0.0.0/0 on a sensitive port',
      test: hasPublicIngress,
    },
    {
      tag: 'iam-wildcard',
      severity: 'finding',
      detail:
        'IAM policy grants a wildcard Action / Resource / Principal ("*"), or allows everything but a list through NotAction / NotResource / NotPrincipal',
      test: hasIamWildcard,
    },
    {
      tag: 'secret-in-data',
      severity: 'finding',
      detail:
        'a literal secret value in a resource attribute or a secret-named variable default: use a secret store',
      test: hasSecretInData,
    },
    {
      tag: 'encryption-disabled',
      severity: 'finding',
      detail:
        'encryption explicitly disabled (encrypted, storage_encrypted, *_encryption_enabled, or encrypt_at_rest set to false)',
      test: disablesEncryption,
    },
    {
      tag: 'public-database',
      severity: 'finding',
      detail:
        'database reachable from the internet (publicly_accessible = true)',
      test: exposesDatabase,
    },
    {
      tag: 'public-write-acl',
      severity: 'finding',
      detail: 'bucket ACL lets anyone write (public-read-write)',
      test: grantsPublicWrite,
    },
    {
      tag: 'public-read-acl',
      severity: 'advisory',
      detail:
        'bucket ACL lets anyone read (public-read or authenticated-read): confirm the bucket is meant to be public, such as a static site',
      test: grantsPublicRead,
    },
    {
      tag: 'unpinned-module',
      severity: 'finding',
      detail: 'module sourced from git without a commit-pinned ?ref=<sha>',
      test: hasUnpinnedModule,
    },
  ],
  dockerfile: [
    {
      tag: 'root-user',
      severity: 'finding',
      detail: 'final image sets USER root (or USER 0)',
      test: runsAsRoot,
    },
    {
      tag: 'secret-in-data',
      severity: 'finding',
      detail:
        'a secret-named ARG or ENV with a literal value, kept in the image history: use RUN --mount=type=secret',
      test: bakesSecretIntoImage,
    },
    {
      tag: 'curl-pipe',
      severity: 'finding',
      detail: 'RUN pipes a downloaded script into a shell without verification',
      test: hasCurlPipe,
    },
    {
      tag: 'mutable-tag',
      severity: 'advisory',
      detail:
        'final FROM uses a mutable tag (or is untagged), not a @sha256 digest',
      test: hasMutableFrom,
    },
  ],
  'github-actions': [
    {
      tag: 'script-injection',
      severity: 'finding',
      detail:
        'untrusted github.event field or github.head_ref interpolated into a run: or script: body',
      test: hasScriptInjection,
    },
    {
      tag: 'write-all',
      severity: 'finding',
      detail: 'workflow grants permissions: write-all',
      test: (content) => /permissions\s{0,16}:\s{0,16}write-all/i.test(content),
    },
    {
      tag: 'unpinned-action',
      severity: 'advisory',
      detail: 'uses: an action pinned to a tag/branch, not a full commit SHA',
      test: hasUnpinnedUses,
    },
  ],
});

export const FINDING_TAGS: ReadonlySet<InfraVerdict> = new Set(
  Object.values(RULES)
    .flat()
    .filter((rule) => rule.severity === 'finding')
    .map((rule) => rule.tag)
);
