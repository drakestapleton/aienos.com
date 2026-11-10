#!/usr/bin/env bash
# Install or update the aienos-progress user service from this checkout (on the Spark):
# build the collector at nice 19 under a pool lock, copy it with the public table, the dataset
# (seed for the curated events) and the watcher to ~/.local/lib/aienos-progress, install the
# unit, then enable and (re)start it. Every replaced file is kept as <file>.bak-<UTC>.
# Undo: systemctl --user disable --now aienos-progress.service, then restore or remove
# ~/.config/systemd/user/aienos-progress.service and ~/.local/lib/aienos-progress, then
# systemctl --user daemon-reload.
set -eu
here=$(cd "$(dirname "$0")/../.." && pwd)
POOL=${AIENOS_PROGRESS_POOL:-$HOME/handoffs/hive/queen/pool-10-11.lock}
CORES=${AIENOS_PROGRESS_CORES:-10,11}
LIB=$HOME/.local/lib/aienos-progress
UNIT=$HOME/.config/systemd/user/aienos-progress.service
stamp=$(date -u +%Y%m%dT%H%M%SZ)

ino=$(stat -c %i "$POOL")
echo "pool $POOL: $(grep -c -- "-> .*:$ino " /proc/locks) waiting"
flock "$POOL" nice -n 19 taskset -c "$CORES" cargo build --release --manifest-path "$here/crates/site-builder/Cargo.toml" -j 2

put() {  # put SRC DEST MODE
  if [ -e "$2" ] && ! cmp -s "$1" "$2"; then cp -p "$2" "$2.bak-$stamp"; echo "kept $2.bak-$stamp"; fi
  install -D -m "$3" "$1" "$2"
}
put "$here/target/release/site-builder" "$LIB/site-builder" 755
put "$here/data/radicle-rids.md" "$LIB/radicle-rids.md" 644
put "$here/public/data/project-progress.json" "$LIB/project-progress.json" 644
put "$here/scripts/progress/aienos-progress-watch.sh" "$LIB/aienos-progress-watch.sh" 755
put "$here/scripts/progress/aienos-progress.service" "$UNIT" 644
echo "installed from $(git -C "$here" rev-parse HEAD)" > "$LIB/SOURCE"
systemctl --user daemon-reload
systemctl --user enable aienos-progress.service
systemctl --user restart aienos-progress.service
systemctl --user is-active aienos-progress.service
