# infra hook: Detect IaC misconfiguration

> Sweep Terraform, Dockerfiles, and GitHub Actions for misconfiguration, or score a single snippet, from the command line.

Canonical: https://lagune.ai/docs/hooks/infra
Last updated: 2026-12-12

The `infra` hook flags **infrastructure-as-code misconfiguration** that is decidable from the file: a network open to the world, a wildcard permission, a secret in a manifest, a root container, an untrusted value in a CI shell. It reads only IaC files (`.tf`/`.tf.json`/`.hcl`, `Dockerfile*` and `*.dockerfile`, and the YAML under `.github/workflows/` and `.github/actions/`). It is the deterministic engine behind the [`infra` specialization](https://lagune.ai/docs/catalog), in **scan** or **check** mode.

## Run it

**Scan the codebase**

```bash
npx lagune read infra                   # scans every IaC file
npx lagune read infra --dir infra       # scans a directory
npx lagune read infra --file Dockerfile # scans a single file
```

**Check a snippet**

Pass the snippet with `--pattern` and its kind with `--kind` (`terraform`, `dockerfile`, or `github-actions`).

```bash
npx lagune read infra --kind terraform  --pattern 'actions = ["*"]' # => iam-wildcard
npx lagune read infra --kind dockerfile --pattern 'FROM node:20'    # => mutable-tag
```

The scan prints up to three sections. **Infrastructure risks found** exits non-zero and holds the decidable defects (a `0.0.0.0/0` ingress on a sensitive port, inline or in a standalone `aws_security_group_rule` or `aws_vpc_security_group_ingress_rule`, an IAM statement that allows a wildcard action or a wildcard principal no condition scopes, or uses `NotAction` or `NotPrincipal`, in HCL, JSON, or a `jsonencode` object, a `Principal` object included, each judged by its own statement's effect, a provider credential in a resource attribute, the default of a secret-named variable, or a secret-named Dockerfile `ARG` or `ENV`, encryption switched off (`encrypted`, `storage_encrypted`, an `*_encryption_enabled` attribute, `encrypt_at_rest`, or `node_to_node_encryption` set to `false`, or `encryption_disabled` set to `true`), a database with `publicly_accessible = true`, a bucket ACL anyone can write, an unpinned git module, an image that explicitly runs as root, a download piped or substituted straight into a shell or an interpreter (`curl | sh`, `| /bin/sh`, `| sudo -E bash`, `| python3 -`, `| php`, `bash -c "$(curl …)"`, `bash <(curl …)`), which no checksum can cover, a CI script injection, which is an untrusted event field, a `workflow_run` branch included, or a `github.head_ref` a pull request or a calling workflow sets, in a `run:` or `script:` body, `permissions: write-all`). **Infrastructure to review manually** does not change the exit code and holds what the file cannot settle: any other literal bound to a secret-named name, a wildcard or `NotResource` resource outside a key policy, a wildcard principal a condition may scope, and a bucket ACL or policy anyone can read, which a static site may mean. **Infrastructure hardening advisories** does not change the exit code either: a mutable base tag and a tag-pinned action. A clean run prints `no infrastructure risks found`.

## How to read the verdict

The check mode prints the highest-severity tag it matched: a finding tag (for example `public-ingress`, `iam-wildcard`, `secret-in-data`, `public-database`, `public-write-acl`, `root-user`, `curl-pipe`, `script-injection`, `write-all`), a lead tag (`iam-broad-scope`, `possible-secret`, `public-read-acl`, `public-read-policy`), an advisory tag (`mutable-tag`, `unpinned-action`), or `safe`. Only a finding tag exits non-zero.

### CLI options

| Option      | Value                                           | Description                                                       |
| ----------- | ----------------------------------------------- | ----------------------------------------------------------------- |
| `--pattern` | a snippet                                       | Check one snippet. Requires `--kind`. Repeat for several.         |
| `--kind`    | `terraform` \| `dockerfile` \| `github-actions` | The kind the snippet is judged as.                                |
| `--dir`     | a directory                                     | Scope a scan to a directory. Repeats and combines with `--file`.  |
| `--file`    | a file                                          | Scope a scan to a single file. Repeats and combines with `--dir`. |

With no option it scans every IaC file in the project. `--pattern` cannot be combined with `--dir` or `--file`.

### Choose what it scans

It leaves out what **Git** ignores. To leave out more, or to scan what **Git** ignores, give `infra` settings of its own:

```bash
npx lagune write add --ignore examples --checker infra
```

```json
{
  "checkers": {
    "infra": { "gitignore": false, "ignore": ["examples"] }
  }
}
```

[Configure the hooks](https://lagune.ai/docs/hooks/configure) covers every setting.

**Tip**

The hook catches the blunt, decidable cases: absent encryption, `pull_request_target` exposure, and the right IAM scope are judgment the [`infra` specialization](https://lagune.ai/docs/catalog) still covers.

## Frequently Asked Questions

### What infrastructure files does the infra hook read?

Terraform/HCL (.tf, .tf.json, .hcl), Dockerfiles, and GitHub Actions workflow and action YAML under .github/. It reaches those files even though the source scanners skip them.
