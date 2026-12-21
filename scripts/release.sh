#!/usr/bin/env bash
# Cut a themed reactor release, from a clean main to verified registries.
#
#   scripts/release.sh <version> --theme <features|performance|correctness|security|maintenance> \
#       --notes <changelog-notes.md>
#
# Steps: validate -> bump one group version + CHANGELOG + release state ->
# cargo gate --full -> release/<version> PR -> wait checks -> squash merge ->
# wait main CI + Pages -> push the five tags one per push in dependency order,
# waiting for each publish workflow -> verify crates.io, npm, GitHub releases,
# docs.rs and the live Pages build.json. `--dry-run` prints the plan without
# edits. Re-running with the version already on main resumes at the publish
# step and finishes any missing tags and the verification.
#
# The theme sequence and merge-window rules live in docs/RELEASE-STRATEGY.md.
# This script executes the mechanical steps only; it never chooses the theme
# or writes the release notes.
set -euo pipefail

usage() {
    cat <<'EOF'
usage: scripts/release.sh <version> --theme <features|performance|correctness|security|maintenance> --notes <file> [--dry-run]

Cut one themed release of the pdf2 group (library, renderer, CLI, wasm crate,
npm package) from main and publish all five artefacts.

  <version>     new group version, e.g. 1.12.0 (must be SemVer and newer)
  --theme       release window: features | performance | correctness | security | maintenance
  --notes FILE  markdown body for the new CHANGELOG.md section
  --dry-run     validate and print the plan without changing anything

See docs/RELEASE-STRATEGY.md for the release sequence and merge-window rules.
EOF
}

die() {
    printf 'release: %s\n' "$*" >&2
    exit 1
}

step() {
    printf '\n==> %s\n' "$*" >&2
}

VERSION=""
THEME=""
NOTES=""
DRY_RUN=0
TODAY="$(date -u +%F)"

while [ "$#" -gt 0 ]; do
    case "$1" in
        --theme)
            [ "$#" -ge 2 ] || { usage >&2; exit 2; }
            THEME="$2"
            shift 2
            ;;
        --notes)
            [ "$#" -ge 2 ] || { usage >&2; exit 2; }
            NOTES="$2"
            shift 2
            ;;
        --dry-run)
            DRY_RUN=1
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        -*)
            usage >&2
            exit 2
            ;;
        *)
            [ -z "$VERSION" ] || { usage >&2; exit 2; }
            VERSION="$1"
            shift
            ;;
    esac
done

[ -n "$VERSION" ] && [ -n "$THEME" ] || { usage >&2; exit 2; }
case "$THEME" in
    features|performance|correctness|security|maintenance) ;;
    *) die "--theme must be features, performance, correctness, security or maintenance (got '$THEME')" ;;
esac
case "$VERSION" in
    [0-9]*.[0-9]*.[0-9]*) ;;
    *) die "version '$VERSION' is not SemVer (expected X.Y.Z)" ;;
esac
case "$VERSION" in
    *[!0-9A-Za-z.-]*) die "version '$VERSION' contains unsupported characters" ;;
esac

ROOT="$(git rev-parse --show-toplevel 2>/dev/null)" || die "not inside a git checkout"
cd "$ROOT"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/pdf2-release.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT

# --- preconditions ---------------------------------------------------------

step "checking the tree"
[ -z "$(git status --porcelain)" ] || die "working tree is not clean; commit or stash first"
BRANCH="$(git symbolic-ref --short HEAD 2>/dev/null || true)"
[ "$BRANCH" = "main" ] || die "must run from main (currently '${BRANCH:-detached}')"
git fetch --quiet origin main --tags
git merge-base --is-ancestor HEAD origin/main || die "local main has commits not on origin/main"
HEAD_SHA="$(git rev-parse HEAD)"
ORIGIN_SHA="$(git rev-parse origin/main)"
[ "$HEAD_SHA" = "$ORIGIN_SHA" ] || die "main is not up to date with origin/main; run git pull --ff-only"

OLD="$(awk '
    /^\[workspace\.package\]/ { inside = 1; next }
    /^\[/ { if (inside) exit }
    inside && $1 == "version" { gsub(/"/, "", $3); print $3; exit }
' Cargo.toml)"
[ -n "$OLD" ] || die "could not read [workspace.package] version from Cargo.toml"

RESUME=0
if [ "$OLD" = "$VERSION" ]; then
    RESUME=1
else
    # Ensure VERSION is newer than OLD on the numeric major.minor.patch part.
    old_base="${OLD%%-*}"
    new_base="${VERSION%%-*}"
    IFS=. read -r old_major old_minor old_patch <<EOF
$old_base
EOF
    IFS=. read -r new_major new_minor new_patch <<EOF
$new_base
EOF
    [ -n "${old_major:-}" ] && [ -n "${old_minor:-}" ] && [ -n "${old_patch:-}" ] \
        && [ -n "${new_major:-}" ] && [ -n "${new_minor:-}" ] && [ -n "${new_patch:-}" ] \
        || die "could not compare versions '$OLD' -> '$VERSION'"
    newer=0
    if [ "$new_major" -gt "$old_major" ]; then
        newer=1
    elif [ "$new_major" -eq "$old_major" ] && [ "$new_minor" -gt "$old_minor" ]; then
        newer=1
    elif [ "$new_major" -eq "$old_major" ] && [ "$new_minor" -eq "$old_minor" ] && [ "$new_patch" -gt "$old_patch" ]; then
        newer=1
    fi
    [ "$newer" -eq 1 ] || die "version $VERSION is not newer than the current $OLD"
    if [ "$THEME" = "maintenance" ]; then
        [ "$new_major" -eq "$old_major" ] && [ "$new_minor" -eq "$old_minor" ] \
            && [ "$new_patch" -eq "$((old_patch + 1))" ] \
            || die "maintenance release must bump only the patch version ($old_major.$old_minor.$((old_patch + 1))), got $VERSION"
    fi
    if grep -q "^## \[$VERSION\]" CHANGELOG.md; then
        die "CHANGELOG.md already has a section for $VERSION"
    fi
fi

if [ "$RESUME" -eq 0 ]; then
    [ -n "$NOTES" ] || die "--notes <file> is required for a new release"
    [ -f "$NOTES" ] || die "notes file '$NOTES' does not exist"
    [ -s "$NOTES" ] || die "notes file '$NOTES' is empty"
    NOTES="$(cd "$(dirname "$NOTES")" && pwd)/$(basename "$NOTES")"
fi

TAGS="pdf2-v$VERSION render-v$VERSION cli-v$VERSION wasm-v$VERSION npm-v$VERSION"
if [ "$RESUME" -eq 0 ]; then
    for tag in $TAGS; do
        if git ls-remote --exit-code --tags origin "$tag" >/dev/null 2>&1; then
            die "tag $tag already exists on origin; versions are never reused"
        fi
    done
    if [ -n "$(git branch --list "release/$VERSION")" ]; then
        die "local branch release/$VERSION already exists"
    fi

    step "checking the crates.io version quota"
    for crate in pdf2 pdf2-render pdf2-cli pdf2-wasm; do
        if ! report="$(curl -fsS -A 'pdf2-release' \
            "https://crates.io/api/v1/crates/$crate/versions" | python3 -c '
import datetime, json, sys
limit = int(sys.argv[1])
now = datetime.datetime.now(datetime.timezone.utc)
recent = []
for version in json.load(sys.stdin).get("versions", []):
    stamp = version.get("created_at")
    if not stamp:
        continue
    created = datetime.datetime.fromisoformat(stamp.replace("Z", "+00:00"))
    if (now - created).total_seconds() < 86400:
        recent.append((created, version.get("num", "?")))
if len(recent) >= limit:
    recent.sort()
    frees = recent[0][0] + datetime.timedelta(hours=24)
    print(f"{len(recent)} versions in the last 24h (limit {limit}); oldest is {recent[0][1]}, next slot frees at {frees:%Y-%m-%dT%H:%M:%SZ}")
    raise SystemExit(1)
' "${CRATES_IO_DAILY_VERSION_LIMIT:-20}")"; then
            die "crates.io blocks another $crate version now: ${report:-could not read the version list}"
        fi
    done
fi

if [ "$DRY_RUN" -eq 1 ]; then
    step "dry run"
    if [ "$RESUME" -eq 1 ]; then
        printf 'version %s is already on main (resume mode): would push missing tags among [%s], then verify registries and releases.\n' "$VERSION" "$TAGS"
    else
        printf 'would bump the group version %s -> %s (theme: %s)\n' "$OLD" "$VERSION" "$THEME"
        printf 'would add CHANGELOG.md section [%s] dated %s from %s\n' "$VERSION" "$TODAY" "$NOTES"
        printf 'would update the state table in docs/RELEASING.md\n'
        printf 'would run: cargo gate --full\n'
        printf 'would commit on release/%s, open and squash-merge the PR after checks\n' "$VERSION"
        printf 'would tag and push one per push: %s\n' "$TAGS"
        printf 'would verify crates.io, npm, GitHub releases, docs.rs and Pages build.json\n'
    fi
    exit 0
fi

# --- local release commit --------------------------------------------------

if [ "$RESUME" -eq 0 ]; then
    step "bumping the group version $OLD -> $VERSION and writing CHANGELOG.md"
    git switch -c "release/$VERSION"
    for manifest in Cargo.toml crates/*/Cargo.toml; do
        perl -pi -e "s/version = \"\Q$OLD\E\"/version = \"$VERSION\"/g" "$manifest"
    done
    perl -pi -e "s/\"version\": \"\Q$OLD\E\"/\"version\": \"$VERSION\"/g" crates/pdf2-wasm/package.json

    awk -v version="$VERSION" -v today="$TODAY" -v notes="$NOTES" '
        BEGIN { inserted = 0 }
        !inserted && /^## \[/ {
            print "## [" version "] — " today
            print ""
            while ((getline line < notes) > 0) print line
            print ""
            inserted = 1
        }
        { print }
        END { if (!inserted) exit 3 }
    ' CHANGELOG.md > "$TMP/CHANGELOG.md" || die "could not insert the CHANGELOG section (is there a '## [' heading?)"
    cat "$TMP/CHANGELOG.md" > CHANGELOG.md

    # Keep the release-state table in docs/RELEASING.md between its markers in
    # step with the cut. Markers are added with the strategy docs.
    if grep -q '<!-- release-state:start -->' docs/RELEASING.md; then
        awk -v v="$VERSION" -v today="$TODAY" '
            /<!-- release-state:start -->/ {
                print
                print ""
                print "Current state (" today "), read back from the registries after the release:"
                print ""
                print "| Crate | Version | Published by | Tag |"
                print "| --- | --- | --- | --- |"
                print "| `pdf2` | `" v "` | trusted publishing | `pdf2-v" v "` |"
                print "| `pdf2-render` | `" v "` | trusted publishing | `render-v" v "` |"
                print "| `pdf2-cli` | `" v "` | trusted publishing | `cli-v" v "` |"
                print "| `pdf2-wasm` | `" v "` (crate and npm) | trusted publishing | `wasm-v" v "`, `npm-v" v "` |"
                inblock = 1
                next
            }
            /<!-- release-state:end -->/ { inblock = 0; print; next }
            !inblock { print }
        ' docs/RELEASING.md > "$TMP/RELEASING.md"
        cat "$TMP/RELEASING.md" > docs/RELEASING.md
    fi

    step "recording corpus render-time history in README"
    host_name="$(uname -n 2>/dev/null || hostname 2>/dev/null || printf unknown)"
    host_os="$(uname -s 2>/dev/null || printf unknown)"
    host_arch="$(uname -m 2>/dev/null || printf unknown)"
    host_cpu="$(sysctl -n machdep.cpu.brand_string 2>/dev/null || awk -F: '/model name/ {sub(/^ +/, "", $2); print $2; exit}' /proc/cpuinfo 2>/dev/null || true)"
    default_host="$host_name $host_os/$host_arch${host_cpu:+ $host_cpu}"
    PDF2_BENCH_LABEL="$VERSION" \
        PDF2_BENCH_HOST="${PDF2_BENCH_HOST:-$default_host}" \
        PDF2_CORPUS="${PDF2_CORPUS:-corpus/tier-a}" \
        cargo run --release -q -p pdf2-bench -- \
        --render-report docs --render-readme README.md

    step "running cargo gate --full"
    cargo gate --full

    step "recording wasm render-time history in README"
    PDF2_WASM_BENCH_LABEL="$VERSION" \
        PDF2_WASM_BENCH_HOST="${PDF2_WASM_BENCH_HOST:-$default_host}" \
        node --no-warnings crates/pdf2-wasm/bench.mjs --runs 7 --report docs --readme README.md

    step "committing and opening the release PR"
    git add --all
    git commit -m "chore: prepare the $VERSION release" -m "Release window: $THEME.

Bumps [workspace.package] version, package.json and the path-dependency pins to
$VERSION, adds the CHANGELOG section, records the release state and updates the
README corpus and wasm render-time histories."
    git push --quiet -u origin "release/$VERSION"

    {
        printf 'Release window: **%s**.\n\n' "$THEME"
        printf 'Bumps `[workspace.package] version`, `package.json` and the path-dependency pins to `%s`, adds the `CHANGELOG.md` section, records the release state in `docs/RELEASING.md` and updates the README corpus and wasm render-time histories.\n\n' "$VERSION"
        printf 'Cut with `scripts/release.sh`. After merge the script tags and pushes the five artefacts in dependency order and verifies the registries.\n'
    } > "$TMP/pr.md"

    PR_URL="$(gh pr create --base main --head "release/$VERSION" \
        --title "chore: prepare the $VERSION release" --body-file "$TMP/pr.md")"
    printf '%s\n' "$PR_URL"

    step "waiting for the pull request checks"
    for _ in $(seq 1 60); do
        count="$(gh pr checks "$PR_URL" --json name --jq 'length' 2>/dev/null || echo 0)"
        [ "${count:-0}" -gt 0 ] && break
        sleep 5
    done
    gh pr checks "$PR_URL" --watch --fail-fast

    step "merging the release PR"
    git switch main
    git pull --quiet --ff-only
    gh pr merge "$PR_URL" --squash --delete-branch
    git pull --quiet --ff-only
    git fetch --quiet --prune
fi

SHA="$(git rev-parse HEAD)"
printf 'released commit: %s\n' "$SHA"

# --- wait for the merged commit's CI and deploy ----------------------------

find_run() {
    wf="$1"
    sha="$2"
    ref="$3"
    if [ "$ref" = "main" ]; then
        gh run list --workflow "$wf" --commit "$sha" --limit 20 \
            --json databaseId,headBranch,event \
            --jq "[.[] | select(.headBranch == \"$ref\")][0].databaseId // empty" 2>/dev/null || true
    else
        # A resumed tag may point at the release commit rather than at current
        # main's tip; find its run by tag name, not by the checked-out SHA.
        gh run list --workflow "$wf" --limit 50 \
            --json databaseId,headBranch,event \
            --jq "[.[] | select(.headBranch == \"$ref\")][0].databaseId // empty" 2>/dev/null || true
    fi
}

wait_for_run() {
    wf="$1"
    sha="$2"
    ref="$3"
    id=""
    for _ in $(seq 1 60); do
        id="$(find_run "$wf" "$sha" "$ref")"
        [ -n "$id" ] && break
        sleep 5
    done
    [ -n "$id" ] || die "no run of $wf appeared for $ref ($sha)"
    printf 'watching %s run %s for %s\n' "$wf" "$id" "$ref" >&2
    gh run watch "$id" --exit-status >/dev/null || die "$wf run $id for $ref failed"
}

wait_for_pages() {
    # Returns 0 when a deploy for this commit succeeds, 2 when the commit has
    # no Pages run (the demo paths did not change: a resume after a workflow
    # fix), and 1 when deploys keep failing.
    for attempt in 1 2 3; do
        id=""
        for _ in $(seq 1 6); do
            id="$(find_run pages.yml "$SHA" main)"
            [ -n "$id" ] && break
            sleep 5
        done
        [ -n "$id" ] || return 2
        printf 'watching pages.yml run %s for main\n' "$id" >&2
        if gh run watch "$id" --exit-status >/dev/null; then
            return 0
        fi
        printf 'pages.yml run %s failed; dispatching a fresh deploy (attempt %s)\n' "$id" "$attempt" >&2
        gh workflow run pages.yml --ref main >/dev/null 2>&1 || true
        sleep 5
    done
    return 1
}

step "waiting for main CI and the Pages deploy"
wait_for_run ci.yml "$SHA" main
pages_status=0
wait_for_pages || pages_status=$?
[ "$pages_status" -eq 1 ] && die "the Pages deploy failed after retries"

step "checking the deployed demo matches this release"
deployed=0
short_sha="${SHA:0:12}"
for _ in $(seq 1 60); do
    body="$(curl -fsS https://pdf2-rs.github.io/pdf2/build.json 2>/dev/null || true)"
    if [ "$pages_status" -eq 0 ]; then
        case "$body" in
            *"\"rev\":\"$short_sha\""*) deployed=1; break ;;
        esac
    else
        case "$body" in
            *"\"version\":\"$VERSION\""*) deployed=1; break ;;
        esac
    fi
    sleep 5
done
if [ "$pages_status" -eq 0 ]; then
    [ "$deployed" -eq 1 ] || die "the deployed demo build.json is not $short_sha (got: ${body:-no response})"
else
    [ "$deployed" -eq 1 ] || die "the deployed demo is not version $VERSION (got: ${body:-no response})"
fi

# --- tags and publish workflows --------------------------------------------

push_tag() {
    wf="$1"
    tag="$2"
    if git ls-remote --exit-code --tags origin "$tag" >/dev/null 2>&1; then
        printf 'tag %s already exists on origin; not moving it\n' "$tag" >&2
        id="$(find_run "$wf" "$SHA" "$tag")"
        if [ -n "$id" ]; then
            gh run watch "$id" --exit-status >/dev/null || die "$wf run $id for $tag failed"
        fi
        return 0
    fi
    if [ "$(git rev-parse HEAD)" != "$SHA" ]; then
        die "main moved while releasing (expected $SHA, at $(git rev-parse HEAD))"
    fi
    step "tagging and pushing $tag"
    git tag "$tag" "$SHA"
    git push --quiet origin "$tag"
    wait_for_run "$wf" "$SHA" "$tag"
}

step "pushing the five tags, one per push, in dependency order"
push_tag publish.yml "pdf2-v$VERSION"
push_tag publish.yml "render-v$VERSION"
push_tag publish.yml "cli-v$VERSION"
push_tag publish.yml "wasm-v$VERSION"
push_tag npm.yml "npm-v$VERSION"

# --- verify from the registries and released artefacts ---------------------

step "verifying crates.io"
for crate in pdf2 pdf2-render pdf2-cli pdf2-wasm; do
    code=""
    for _ in $(seq 1 60); do
        code="$(curl -s -o /dev/null -w '%{http_code}' -A 'pdf2-release' \
            "https://crates.io/api/v1/crates/$crate/$VERSION")"
        [ "$code" = "200" ] && break
        sleep 5
    done
    [ "$code" = "200" ] || die "crates.io does not list $crate $VERSION (HTTP $code)"
    printf 'crates.io: %s %s\n' "$crate" "$VERSION"
done

step "verifying npm"
npm_version=""
for _ in $(seq 1 60); do
    npm_version="$(npm view "pdf2-wasm@$VERSION" version 2>/dev/null || true)"
    [ "$npm_version" = "$VERSION" ] && break
    sleep 5
done
[ "$npm_version" = "$VERSION" ] || die "npm does not list pdf2-wasm $VERSION (got '${npm_version:-nothing}')"
printf 'npm: pdf2-wasm %s\n' "$VERSION"

step "verifying GitHub releases"
for tag in $TAGS; do
    found=0
    for _ in $(seq 1 30); do
        if gh release view "$tag" --json tagName >/dev/null 2>&1; then
            found=1
            break
        fi
        sleep 5
    done
    [ "$found" -eq 1 ] || die "no GitHub release for $tag"
    printf 'release: %s\n' "$tag"
done

step "verifying docs.rs"
docs=""
for _ in $(seq 1 40); do
    docs="$(curl -s -o /dev/null -w '%{http_code}' "https://docs.rs/pdf2/$VERSION/pdf2/" || true)"
    [ "$docs" = "200" ] && break
    sleep 10
done
[ "$docs" = "200" ] || die "docs.rs has not built pdf2 $VERSION pdf2 docs (HTTP ${docs:-no response})"
printf 'docs.rs: pdf2 %s\n' "$VERSION"

step "done"
printf 'released %s (theme: %s) from %s; all five artefacts verified.\n' "$VERSION" "$THEME" "$SHA"
