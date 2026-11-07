#!/bin/bash
# Negative controls for om/site/radicle.om (the Radicle RID table on /switched-off/ and the
# cuda-crack RID on /spark/). Each case puts one bad input in place of a committed file, runs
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
RIDS=data/radicle-rids.md
CRACK=data/cuda-crack-rid.txt
SPARK=public/spark/index.html
T=$(mktemp -d) || exit 2
cp "$RIDS" "$T/rids"; cp "$CRACK" "$T/crack"; cp "$SPARK" "$T/spark"
restore() { cp "$T/rids" "$RIDS"; cp "$T/crack" "$CRACK"; cp "$T/spark" "$SPARK"; }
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
M8="is not one line holding the rad:z RID of the rdallow entry named cuda-crack"
M10="still says PENDING"
M9="/spark/ source needs exactly one <!--cuda-crack-rid--> marker"

case_ "committed inputs" 0 "" "" ""
add_row "$T/v" "| aienos.com | $SITE | PRIVATE |";      case_ "PRIVATE row" 70 "$M3" "$RIDS" "$T/v"
add_row "$T/v" "| bad name! | $SITE |";                  case_ "malformed name cell" 70 "$M4" "$RIDS" "$T/v"
add_row "$T/v" "| not-listed | $SITE |";                 case_ "name not in rdallow, listed RID" 70 "$M7" "$RIDS" "$T/v"
sed "s/^| omega-mv | $MV |/| omega-mv | $WRONG |/" "$T/rids" > "$T/v"
                                                          case_ "listed name, wrong RID" 70 "$M7" "$RIDS" "$T/v"
add_row "$T/v" "$(row omega-mv)";                        case_ "duplicated row" 70 "$M11" "$RIDS" "$T/v"
echo "garbage here" > "$T/v";                             case_ "crack file garbage" 70 "$M8" "$CRACK" "$T/v"
echo "PENDING" > "$T/v";                                  case_ "crack file PENDING" 70 "$M10" "$CRACK" "$T/v"
echo "$WRONG" > "$T/v";                                   case_ "crack RID well formed, not in rdallow" 70 "$M8" "$CRACK" "$T/v"
echo "$MV" > "$T/v";                                      case_ "crack RID of another rdallow entry (omega-mv)" 70 "$M8" "$CRACK" "$T/v"
sed "s/<!--cuda-crack-rid-->//" "$T/spark" > "$T/v";      case_ "/spark/ without its marker" 70 "$M9" "$SPARK" "$T/v"

restore
if [ "$fails" = 0 ]; then echo "nc-rd: all cases PASS"; else echo "nc-rd: $fails case(s) FAIL"; exit 1; fi
