#!/usr/bin/env bash
# aienos-progress-watch: refresh the /progress/ dataset when a public project repository changes
# in the local Radicle storage. On change only, never on a timer:
#   1. block in inotifywait on the refs of the public-table repositories (the canonical and
#      delegate default-branch refs, the patch COB refs, and new namespaces);
#   2. wait until the storage has been quiet for QUIET seconds (bursts fold into one run);
#   3. if the default branches or patches really changed (a fingerprint of those refs), run
#      `site-builder progress` at nice 19 under one plain blocking flock on a CPU pool lock,
#      into a staging file, and append one log line (asof, repos, loc, commits, prs, rc).
# It never writes into a release, never deploys and never commits: the dataset reaches the site
# only in a reviewed release head (AGENTS.md). A failed run leaves the last good staging file.
#
# Overrides (environment): AIENOS_PROGRESS_STORAGE (the storage to watch; the collector itself
# reads $RAD_HOME/storage), AIENOS_PROGRESS_STATE, AIENOS_PROGRESS_LIB, AIENOS_PROGRESS_POOL,
# AIENOS_PROGRESS_CORES, AIENOS_PROGRESS_QUIET.
set -u
LIB=${AIENOS_PROGRESS_LIB:-$HOME/.local/lib/aienos-progress}
STATE=${AIENOS_PROGRESS_STATE:-$HOME/.local/state/aienos-progress}
STORAGE=${AIENOS_PROGRESS_STORAGE:-${RAD_HOME:-$HOME/.radicle}/storage}
POOL=${AIENOS_PROGRESS_POOL:-$HOME/handoffs/hive/queen/pool-10-11.lock}
CORES=${AIENOS_PROGRESS_CORES:-10,11}
QUIET=${AIENOS_PROGRESS_QUIET:-60}
BIN=$LIB/site-builder
TABLE=$LIB/radicle-rids.md
SEED=$LIB/project-progress.json
OUT=$STATE/project-progress.json
LOG=$STATE/progress.log
EVENTS=moved_to,create,delete,close_write
PATCHES=refs/cobs/xyz.radicle.patch

for f in "$BIN" "$TABLE" "$SEED" "$POOL"; do
  [ -e "$f" ] || { echo "aienos-progress-watch: missing $f" >&2; exit 2; }
done
mkdir -p "$STATE"

# "rid branch" for every public-table row, as the collector reads the same table.
rows() { sed -n 's/^| [^|]* | rad:\(z[1-9A-HJ-NP-Za-km-z]*\) | \([A-Za-z0-9._/-]*\) |$/\1 \2/p' "$TABLE"; }

# The nearest existing directory at or above $1 (a missing patch directory is watched from its
# parent, so its creation is seen).
nearest() { local d=$1; while [ ! -d "$d" ] && [ "$d" != "$STORAGE" ]; do d=${d%/*}; done; [ -d "$d" ] && echo "$d"; }

watch_dirs() {
  local rid branch s ns
  rows | while read -r rid branch; do
    s=$STORAGE/$rid
    [ -d "$s/refs" ] || continue
    nearest "$s/refs/heads/$(dirname "$branch")"
    echo "$s/refs/namespaces"
    for ns in "$s"/refs/namespaces/*/; do
      ns=${ns%/}
      [ -d "$ns" ] || continue
      nearest "$ns/refs/heads/$(dirname "$branch")"
      nearest "$ns/$PATCHES"
    done
  done | sed 's#/\.$##' | sort -u
}

# Default-branch heads and patch COB heads of every watched repository.
fingerprint() {
  local rid branch
  rows | while read -r rid branch; do
    [ -d "$STORAGE/$rid" ] || continue
    echo "$rid"
    git --git-dir="$STORAGE/$rid" for-each-ref --format='%(refname) %(objectname)' \
      "refs/heads/$branch" "refs/namespaces/*/refs/heads/$branch" "refs/namespaces/*/$PATCHES/"
  done | sha256sum | cut -c1-16
}

last_fp=
run() {
  local trigger=$1 ino waiters rc line
  last_fp=$(fingerprint)
  [ -s "$OUT" ] || cp "$SEED" "$OUT"   # the curated events carry over from the reviewed dataset
  ino=$(stat -c %i "$POOL")
  waiters=$(grep -c -- "-> .*:$ino " /proc/locks)   # blocked waiters are the "->" lines
  flock "$POOL" nice -n 19 taskset -c "$CORES" "$BIN" progress "$OUT"
  rc=$?
  if [ "$rc" -eq 0 ]; then
    line=$(jq -r '"asof=\(.asof) repos=\(.summary.repos) loc=\(.summary.loc) commits=\(.summary.commits) prs=\(.summary.prs)"' "$OUT")
  else
    line="asof=- refused or failed; the last good file stays"
  fi
  line="$(date -u +%FT%TZ) $line rc=$rc trigger=$trigger refs=$last_fp pool_waiters=$waiters"
  echo "$line" >> "$LOG"
  echo "$line"
}

run start
while :; do
  if [ "$(fingerprint)" = "$last_fp" ]; then
    mapfile -t dirs < <(watch_dirs)
    if [ ${#dirs[@]} -eq 0 ]; then echo "aienos-progress-watch: nothing to watch under $STORAGE" >&2; exit 2; fi
    inotifywait -qq -e "$EVENTS" "${dirs[@]}"
    if [ $? -ne 0 ]; then echo "aienos-progress-watch: inotifywait failed" >&2; exit 1; fi
  fi
  # Quiet period: every further change restarts it.
  while mapfile -t dirs < <(watch_dirs); inotifywait -qq -t "$QUIET" -e "$EVENTS" "${dirs[@]}"; do :; done
  [ "$(fingerprint)" = "$last_fp" ] && continue   # other refs (work branches, locks) only
  run change
done
