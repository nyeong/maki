#!/usr/bin/env bash
set -euo pipefail

zed_source="$(cd -- "$(dirname -- "$0")" && pwd -P)"
root="$(cd -- "$zed_source/../.." && pwd -P)"
build="$root/target/zed-dev"
extension="$build/extension"
grammar_repo="$build/grammar.git"

mkdir -p "$extension/src" "$extension/languages/maki"
if [[ ! -d "$grammar_repo" ]]; then
    git init --bare --quiet "$grammar_repo"
fi

# Zed clones the grammar by revision. Snapshot the current generated sources
# in the build directory so that uncommitted grammar edits can be tested.
grammar_git=(git -c core.fsmonitor=false --git-dir="$grammar_repo" --work-tree="$root")
"${grammar_git[@]}" add -A -- grammar/src
tree="$("${grammar_git[@]}" write-tree)"
if revision="$("${grammar_git[@]}" rev-parse --verify HEAD 2>/dev/null)"; then
    previous_tree="$("${grammar_git[@]}" rev-parse "$revision^{tree}")"
else
    previous_tree=""
fi
if [[ "$tree" != "$previous_tree" ]]; then
    commit_args=(commit-tree "$tree")
    if [[ -n "$previous_tree" ]]; then
        commit_args+=(-p "$revision")
    fi
    revision="$("${grammar_git[@]}" \
        -c user.name='Maki development' -c user.email='maki@localhost' \
        -c commit.gpgsign=false "${commit_args[@]}" -m 'Snapshot Maki grammar')"
    "${grammar_git[@]}" update-ref HEAD "$revision"
fi

cp "$zed_source/Cargo.toml" "$zed_source/Cargo.lock" "$extension/"
cp "$zed_source/src/lib.rs" "$extension/src/"
cp "$zed_source/languages/maki/config.toml" "$root/grammar/queries/"{highlights,outline}.scm \
    "$extension/languages/maki/"

python3 - "$zed_source/extension.toml" "$extension/extension.toml" "$grammar_repo" "$revision" <<'PY'
import sys
from pathlib import Path

source, manifest, grammar_repo = map(Path, sys.argv[1:4])
manifest.write_text(
    source.read_text(encoding="utf-8")
    + f'\n[grammars.maki]\nrepository = "{grammar_repo.as_uri()}"\n'
    + f'rev = "{sys.argv[4]}"\npath = "grammar"\n',
    encoding="utf-8",
)
PY

printf '%s\n' "$extension"
