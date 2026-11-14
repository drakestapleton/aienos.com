#!/bin/bash
# Negative controls for om/site/repos.om (the public repository table behind /switched-off/,
# which shows names only). Each case puts one bad input in place of a committed file, runs
# the generator, expects rc 70 with the named message, and restores the file.
#
# Run from the repository root after the build has made build/site:
#   om/site/omc < om/site/build.om > build/build-tool && chmod +x build/build-tool
#   build/build-tool om/site/modules.txt build/site
#   tests/nc-rd.sh                 # RUN="taskset -c 2 nice -n 10" tests/nc-rd.sh to pin a core
# Exit status 0 only when every case gives the expected result.
set -u
cd "$(git rev-parse --show-toplevel)" || exit 2
[ -x build/site ] || { echo "nc-rd: build/site is missing; build it first" >&2; exit 2; }
RUN=${RUN:-}
RIDS=data/public-repos.md
OFF=public/switched-off/index.html
T=$(mktemp -d) || exit 2
cp "$RIDS" "$T/rids"; cp "$OFF" "$T/off"
restore() { cp "$T/rids" "$RIDS"; cp "$T/off" "$OFF"; }
trap 'restore; rm -rf "$T"' EXIT
STAMP=$(git log -1 --format=%cI)

# Values taken from the committed table, so the cases follow it.
row() { grep -m1 "^| $1 | " "$T/rids"; }
rid() { row "$1" | awk -F' [|] ' '{print $2}'; }
MV=$(rid omega-mv)
SITE=$(rid aienos.com)
[ -n "$MV" ] && [ -n "$SITE" ] && [ -n "$(rid cuda-crack)" ] || { echo "nc-rd: committed table lacks omega-mv, aienos.com or cuda-crack" >&2; exit 2; }
WRONG=${MV%?}$([ "${MV: -1}" = X ] && echo Y || echo X)

# add_row <file> <line>: the committed table with one row added after its last row.
add_row() { awk -v r="$2" '{ if (in_t && $0 !~ /^\|/) { print r; in_t = 0; done = 1 } print; if ($0 ~ /^\|---/ && !done) in_t = 1 } END { if (in_t && !done) print r }' "$T/rids" > "$1"; }

fails=0
# case <label> <expected rc> <expected message substring or empty> <target file> <variant file or empty>
case_() {
  restore
  [ -n "$5" ] && cp "$5" "$4"
  rm -rf "$T/dist"
  $RUN build/site "$PWD" "$T/dist" "$STAMP" > "$T/out" 2>&1
  rc=$?
  msg=$(grep -a "site runtime" "$T/out" | tail -1)
  if [ "$rc" = "$2" ] && { [ -z "$3" ] || [[ "$msg" == *"$3"* ]]; }; then r=PASS; else r=FAIL; fails=$((fails + 1)); fi
  echo "$r $1: rc=$rc ${msg:-}"
}

M3="lists a PRIVATE or WITHDRAWN row"
M4="has a malformed repo or RID cell"
M7="not in the rdallow public list"
M11="lists a repository name or RID more than once"
M6="/switched-off/ source needs exactly one <!--public-repos--> marker"

case_ "committed inputs" 0 "" "" ""
add_row "$T/v" "| aienos.com | $SITE | PRIVATE |";      case_ "PRIVATE row" 70 "$M3" "$RIDS" "$T/v"
add_row "$T/v" "| bad name! | $SITE |";                  case_ "malformed name cell" 70 "$M4" "$RIDS" "$T/v"
add_row "$T/v" "| not-listed | $SITE |";                 case_ "name not in rdallow, listed RID" 70 "$M7" "$RIDS" "$T/v"
sed "s/^| omega-mv | $MV |/| omega-mv | $WRONG |/" "$T/rids" > "$T/v"
                                                          case_ "listed name, wrong RID" 70 "$M7" "$RIDS" "$T/v"
add_row "$T/v" "$(row omega-mv)";                        case_ "duplicated row" 70 "$M11" "$RIDS" "$T/v"
sed "s/<!--public-repos-->//" "$T/off" > "$T/v";         case_ "/switched-off/ without its marker" 70 "$M6" "$OFF" "$T/v"
case_ "committed inputs, again" 0 "" "" ""
if grep -qE 'rad:z|rad clone' "$T/dist/switched-off/index.html"; then echo "FAIL /switched-off/ shows a Radicle ID or clone command"; fails=$((fails + 1)); else echo "PASS /switched-off/ shows names only"; fi

restore
if [ "$fails" = 0 ]; then echo "nc-rd: all cases PASS"; else echo "nc-rd: $fails case(s) FAIL"; exit 1; fi
