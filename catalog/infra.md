# Infrastructure-as-code vulnerabilities

> - This knowledge extends your judgment. Apply what fits the project and keep reasoning beyond the list.
> - Source: OWASP, <https://cheatsheetseries.owasp.org/>, and provider hardening guides.

## Rules

- This specialization audits and explains.
- By default, it never rewrites your code.

## What to look for

This terrain is the **infrastructure a project declares as code** in Terraform, Dockerfiles, and **GitHub Actions** workflows: a network, bucket, or permission open wider than its use, a secret, encryption off, a root image, unverified code, or a CI step handed an outsider's input or an over-broad token. How a running container is contained is `container`, and a function's trigger and IAM wiring is `serverless`.

### Deterministic pre-pass

Call `lagune_read` with `command` set to `infra`, adding `--dir` or `--file` to `arguments` to narrow it, or `--kind` (`terraform`, `dockerfile`, `github-actions`) and `--pattern` to score one snippet. It reads Terraform (`.tf`, `.tf.json`, `.hcl`), Dockerfiles, and the workflow and action YAML under `.github`. **Infrastructure risks found** exits non-zero, **Infrastructure to review manually** holds leads, and **Infrastructure hardening advisories** is posture.

### Access wider than its use

An ingress rule admits `0.0.0.0/0` or `::/0` to a sensitive port, a database is `publicly_accessible`, a bucket's ACL or policy lets anyone write or read, or an `Allow` statement grants `"*"` as an action, resource, or principal, or uses `NotAction`, `NotResource`, or `NotPrincipal`. Public read suits a static site and is a finding for a bucket holding private data. A `"*"` resource is required by an action **AWS** cannot scope to a resource, such as `ecr:GetAuthorizationToken`, and is the key itself in a key policy, while an SCP or a VPC endpoint policy only caps grants. Judge grants wider than the app needs.

Safer shape: admit each port only from the group or private range that needs it, keep databases and buckets private, and name each action and resource ARN the app uses.

Does not close it: a non-standard port, `authenticated-read`, or a service wildcard such as `iam:*`.

### Secret in a manifest

A literal credential sits in a resource attribute, a variable's `default`, or a Dockerfile `ARG` or `ENV`. A committed `terraform.tfstate` holds every managed secret, and a `COPY . .` with no `.dockerignore` copies `.env` into the image.

Safer shape: read it from a secret store or a build secret mount (`RUN --mount=type=secret`), keep state in a remote backend, and `.env` out of the build context.

Does not close it: moving the literal into a tracked `.tfvars` file, or a bare `ARG` the build fills with `--build-arg`.

### Encryption left off

A store sets an encryption attribute such as `encrypted` to `false`, or leaves encryption to an off default or a sibling module, which the hook never sees. Switching off a layer over always-on platform encryption, such as **Azure**'s infrastructure or host encryption, is not encryption off.

Safer shape: set encryption on for every store.

Does not close it: deleting the `false` line.

### Container running as root

The final stage's last `USER` is `root` or `0`. A final stage with no `USER` on a root base image, like most official ones, runs as root too, unseen by the hook.

Safer shape: end the final stage with a `USER` naming an unprivileged user.

Does not close it: deleting the `USER root` line.

### Unverified third-party code

A **Git** module source lacks `?ref=` set to a commit, or a downloaded script runs with no `sha256sum -c` or signature check. A final `FROM` with no `@sha256:` digest and an action pinned to a tag or branch are advisories.

Safer shape: pin modules and actions to a commit SHA and images to a digest, and verify a download against a checksum or key the repository pins.

Does not close it: a script saved to a file first, or a checksum only printed or fetched beside the script.

### Script injection in a workflow

A `run:` or `script:` body splices an outsider's text through `${{ }}`, such as an issue or pull request title, a comment, or a branch name (`github.head_ref`).

Safer shape: map the value into `env:` and read it as a variable (`"$TITLE"`, `process.env.TITLE`).

Does not close it: `${{ env.TITLE }}` or `toJSON()` in the body, or writing it to `$GITHUB_ENV` or `$GITHUB_OUTPUT`, where a newline sets another variable such as `NODE_OPTIONS`.

### Privileged workflow

A workflow sets `permissions: write-all`, or a `pull_request_target` or `workflow_run` job holding secrets, a write token, or `id-token: write` checks out the pull request's code and runs it, or unpacks its artifact into the workspace and runs or trusts it. Read the trigger, the checkout or download, and the steps that hold a secret together.

Safer shape: read-only `permissions` at the top, each job granted only its scopes, the pull request's code built only under `pull_request`, and its artifacts read as data outside the workspace.

Does not close it: `persist-credentials: false`.

### Self-hosted runner for fork pull requests

A public repository runs a job a fork pull request triggers on a self-hosted runner. A private repository's runner is not a finding, and one of unknown visibility goes under Not determined.

Safer shape: GitHub-hosted runners for every job a fork pull request triggers, or an ephemeral self-hosted runner with no internal network or credentials, behind approval for every outside contributor.

Does not close it: approval only for first-time contributors, or a persistent runner reused across jobs.

## How to act on the result

- **In detect (detection):** each entry under **Infrastructure risks found** is a finding, a lead under **Infrastructure to review manually** becomes one only once reading confirms it, and an advisory goes to the user, never a finding by itself. Also record side quests under Not determined, each named by the resource, never by the finding's name: whether the applied infrastructure or rebuilt image matches each Terraform or Dockerfile finding's tightened declaration, whether each secret in a manifest was rotated, and, unless the repository is private, whether each self-hosted runner a fork pull request reaches is ephemeral, isolated, and behind approval for every outside contributor.
- **In verify (proof):** the control holds once the declaration carries its block's safer shape, neither the code nor the record shows one of its decoys, and the hook lists no risk for it. The applied infrastructure, a rebuilt image, a runner's host, and a rotation lie outside the repository and never keep a finding open, not even as inconclusive: point the summary at detect's side quest for each.
