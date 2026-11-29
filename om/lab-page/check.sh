#!/bin/sh
# Host orchestration only. lab.om emits the /lab/ HTML, client.om emits lab.js and the run worker.
# Every captured byte (sources, compiler output, terminal transcripts) is escaped by Omega's emit.
set -eu
cd "$(dirname "$0")"
omc=${OMEGA_OMC:-../hive-page/omc}
pin=$(tr -d ' \n' < ../hive-page/omc.sha256)
[ "$(sha256sum "$omc" | cut -d' ' -f1)" = "$pin" ] || { echo 'Compiler pin mismatch' >&2; exit 3; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT HUP INT TERM
"$omc" < lab.om > "$work/page"
"$omc" < client.om > "$work/client"
chmod +x "$work/page" "$work/client"
# The take-home capture (captures/home.txt, fd 9) is no longer shown: its clone address closed with
# Radicle's removal on 2026-11-14. The file stays as the record of that run.
page() {
    "$work/page" 3< axpy.om 6< captures/aarch64.txt 7< "$1" 8< "$2" > "$3"
}
page captures/spirv.txt captures/sm121.txt "$work/first.html"
page captures/spirv.txt captures/sm121.txt "$work/second.html"
"$work/client" > "$work/first.js" 3> "$work/first-worker.js"
"$work/client" > "$work/second.js" 3> "$work/second-worker.js"
cmp "$work/first.html" "$work/second.html"
cmp "$work/first.js" "$work/second.js"
cmp "$work/first-worker.js" "$work/second-worker.js"
[ -s "$work/first.html" ] && [ -s "$work/first.js" ] && [ -s "$work/first-worker.js" ]
# Negative controls: an empty capture on fd 7 or fd 8 must refuse, never publish a blank panel.
if page /dev/null captures/sm121.txt "$work/refused7.html"; then
    echo 'Empty spirv capture wrongly accepted' >&2; exit 5
fi
if page captures/spirv.txt /dev/null "$work/refused8.html"; then
    echo 'Empty sm121 capture wrongly accepted' >&2; exit 5
fi
stale=0
publish() {
    if [ ! -f "$2" ] || ! cmp -s "$1" "$2"; then stale=1; fi
    cp "$1" "$2"
    sha256sum "$2" > "$3"
}
publish "$work/first.html" main.html main.html.sha256
publish "$work/first.js" ../../public/js/lab.js lab.js.sha256
publish "$work/first-worker.js" ../../public/js/lab-worker.js lab-worker.js.sha256
sha256sum ../../public/lab/axpy.wasm ../../public/lab/record.tsv > published.sha256
if [ "$stale" = 1 ] && [ "${OMEGA_ACCEPT_CHANGE:-0}" != 1 ]; then
    echo 'Artifacts changed; commit the generated files with their Omega sources' >&2; exit 4
fi
printf 'LAB-GENERATED PASS compiler=%s\n' "$pin"
