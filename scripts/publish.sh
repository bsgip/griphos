#!/usr/bin/env bash
#
# Publish a griphos release to crates.io and PyPI.
#
# Usage: scripts/publish.sh [--dry-run] [--testpypi] vX.Y.Z
#
#   --dry-run   Do all the checks (including `cargo publish --dry-run`), but don't publish anything.
#   --testpypi  Publish the Python package to TestPyPI instead of PyPI, and don't publish to crates.io.
#
# Run it from a checkout of the release tag, after pushing the tag and waiting for its "Python wheels" GitHub Actions
# run (.github/workflows/python-wheels.yml) to succeed. The wheels and sdist are downloaded from that run, so you
# can also test them first (e.g. `gh run download <run-id>`).
#
# It's safe to rerun, e.g. after a failure partway through: anything already published is skipped.
#
# Needs: git; gh, logged in (`gh auth login`); cargo, logged in to crates.io (`cargo login`); uv; and a PyPI API token
# in UV_PUBLISH_TOKEN (a TestPyPI token with --testpypi).

set -euo pipefail

workflow="python-wheels.yml"

die() {
    echo "error: $*" >&2
    exit 1
}

usage() {
    sed -n '5,8p' "$0" | sed 's/^# \{0,1\}//' >&2
    exit 1
}

dry_run=false
testpypi=false
tag=""
while [ $# -gt 0 ]; do
    case "$1" in
        --dry-run) dry_run=true ;;
        --testpypi) testpypi=true ;;
        v*) [ -z "$tag" ] || usage; tag="$1" ;;
        *) usage ;;
    esac
    shift
done
[ -n "$tag" ] || usage

for cmd in git gh cargo uv; do
    command -v "$cmd" >/dev/null || die "$cmd is not installed"
done
if ! $dry_run; then
    [ -n "${UV_PUBLISH_TOKEN:-}" ] || die "set UV_PUBLISH_TOKEN to your $($testpypi && echo TestPyPI || echo PyPI) API token"
fi

cd "$(git rev-parse --show-toplevel)"

echo "== Checking the local checkout"
tag_sha=$(git rev-parse --verify --quiet "$tag^{commit}") || die "tag $tag not found (try: git fetch --tags)"
[ "$(git rev-parse HEAD)" = "$tag_sha" ] || die "HEAD isn't at $tag (try: git checkout $tag)"
[ -z "$(git status --porcelain --untracked-files=no)" ] || die "there are uncommitted changes"
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
[ "$tag" = "v$version" ] || die "tag $tag doesn't match the version in Cargo.toml ($version)"
git ls-remote --exit-code --tags origin "refs/tags/$tag" >/dev/null || die "tag $tag hasn't been pushed to origin"

echo "== Finding the \"Python wheels\" run for $tag"
run_id=$(gh run list --workflow "$workflow" --event push --limit 100 \
    --json databaseId,headBranch,headSha,conclusion \
    --jq ".[] | select(.headBranch == \"$tag\" and .headSha == \"$tag_sha\" and .conclusion == \"success\")
        | .databaseId" | head -n 1)
[ -n "$run_id" ] || die "no successful $workflow run found for $tag (is it still running?)"
echo "Using run $run_id"

echo "== Downloading the wheels and sdist"
dist=$(mktemp -d)
trap 'rm -rf "$dist"' EXIT
gh run download "$run_id" --dir "$dist"
files=()
while IFS= read -r f; do
    files+=("$f")
done < <(find "$dist" -type f \( -name '*.whl' -o -name '*.tar.gz' \) | sort)
[ ${#files[@]} -gt 0 ] || die "the run has no wheels or sdist"
n_sdist=0
for f in "${files[@]}"; do
    name=$(basename "$f")
    echo "  $name"
    case "$name" in
        "griphos-$version.tar.gz") n_sdist=$((n_sdist + 1)) ;;
        "griphos-$version-"*.whl) ;;
        *) die "unexpected file $name (expected version $version)" ;;
    esac
done
[ $n_sdist -eq 1 ] || die "expected exactly one sdist"
uvx twine check --strict "${files[@]}"

# Whether this version of griphos is already on crates.io.
crate_published() {
    local out
    if out=$(cargo info -q "griphos@$version" --registry crates-io 2>&1); then
        return 0
    fi
    case "$out" in
        *"could not find \`griphos@$version\`"*) return 1 ;;
    esac
    die "couldn't check crates.io: $out"
}

publish_crate=false
if $testpypi; then
    target="TestPyPI"
elif crate_published; then
    echo "== griphos $version is already on crates.io, so it won't be published there again"
    target="PyPI"
else
    echo "== Checking the crates.io package"
    cargo publish -p griphos --dry-run
    publish_crate=true
    target="crates.io and PyPI"
fi
if $dry_run; then
    echo "== Dry run OK: griphos $version is ready to publish to $target"
    exit 0
fi

echo
read -r -p "Publish griphos $version to $target? This can't be undone. [y/N] " answer
[ "$answer" = "y" ] || [ "$answer" = "Y" ] || die "cancelled"

# --check-url makes reruns skip files that were already uploaded, e.g. after a partial failure.
if $testpypi; then
    echo "== Publishing to TestPyPI"
    uv publish --publish-url https://test.pypi.org/legacy/ --check-url https://test.pypi.org/simple/ "${files[@]}"
    echo "== Done: https://test.pypi.org/project/griphos/$version/"
else
    if $publish_crate; then
        echo "== Publishing to crates.io"
        cargo publish -p griphos
    fi
    echo "== Publishing to PyPI"
    uv publish --check-url https://pypi.org/simple/ "${files[@]}"
    echo "== Done: https://crates.io/crates/griphos/$version and https://pypi.org/project/griphos/$version/"
fi
