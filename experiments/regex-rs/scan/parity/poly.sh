#!/usr/bin/env bash
# Assembles a polyglot project from sources already on this machine (Python, Ruby, Perl, Go, Rust,
# C, and a few rarer languages), makes it a Git repository with nested ignores, tracked-but-ignored
# files, a configs file, and a pinned Ruby, then writes its job list. Paths that are missing are
# skipped. Usage: poly.sh <work>
set -euo pipefail

work="$1"
poly="$work/poly"

rm -rf "$poly"
mkdir -p "$poly/go" "$poly/misc" "$poly/rust" "$work/poly-results"
cd "$poly"

copy() { if [ -e "$1" ]; then cp -r "$1" "$2"; fi; }

copy /usr/lib/python3.12 python
copy /opt/ruby-3.3.6/lib/ruby/3.3.0 ruby
copy /usr/share/perl perl
copy /usr/include c
for crate in "$HOME"/.cargo/registry/src/index.crates.io-*/*; do copy "$crate" rust/; done
for part in regexp net text go cmd/go encoding strings html mime path; do
  if [ -e "/usr/local/go/src/$part" ]; then
    mkdir -p "go/$(dirname "$part")"
    cp -r "/usr/local/go/src/$part" "go/$part"
  fi
done
for file in /usr/share/bison/skeletons/lalr1.java /usr/share/bison/skeletons/*.cc \
  /usr/share/cmake-3.28/Modules/CMakeOBJCCompilerABI.m /usr/share/cmake-3.28/Modules/CMakeOBJCXXCompilerABI.mm \
  /usr/share/cmake-3.28/Modules/CheckIPOSupported/main.cpp /usr/lib/php/*/build/*.php \
  /opt/node22/lib/node_modules/npm/node_modules/node-gyp/lib/Find-VisualStudio.cs; do
  copy "$file" misc/
done
mkdir -p ruby && ln -s ruby/uri uri-link
printf '3.2.2\n' > .ruby-version
cat > .gitignore <<'IGNORE'
# comment line
*.h~
/python/test/
python/lib2to3/
**/testdata/
!go/regexp/testdata/
perl/**/unicore
\#hash
[abc]x.py
rust/*/tests/
rust/*/benches
  trailing-spaces-kept\ 
IGNORE
mkdir -p c misc .lagune
printf '*.h\n!stdio.h\n!/sys/\n' > c/.gitignore
printf 'regex*\n!regex.c\n' > misc/.gitignore
cat > .lagune/configs.json <<'CONFIGS'
{
  "$schema": "https://lagune.ai/schemas/configs.json",
  "checkers": {
    "ignore": ["perl/Pod", "python/[t]kinter", "go/net/**/*_test.go", "./ruby\\rdoc", "rust/*/examples"],
    "regex": { "gitignore": true },
    "secrets": { "ignore": ["x"] }
  }
}
CONFIGS
git init -q .
git add . >/dev/null 2>&1 || true
for path in python/re go/net/http/testdata c/stdio.h c/regex.h c/X11/X.h; do
  if [ -e "$path" ]; then git add -f "$path"; fi
done

node -e '
const [poly, out] = process.argv.slice(1);
const sets = [[], ["-d", "python", "-d", "ruby"], ["-d", "rust"], ["-d", "go/regexp"], ["-f", "c/stdio.h", "-d", "misc"],
  ["-d", "python/test"], ["-d", "perl", "-l", "5"], ["-d", "go/regexp/testdata", "-d", "go/net/http/testdata"],
  ["-d", "uri-link"], ["-f", "python/sitecustomize.py"], ["-d", "c"], ["-d", "go"]];
const jobs = sets.map((args, index) => ({ root: poly, args, out: `${out}/poly-results/${String(index).padStart(2, "0")}.json` }));
require("fs").writeFileSync(`${out}/poly-jobs.json`, JSON.stringify(jobs, null, 1));
' "$poly" "$work"
