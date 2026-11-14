#!/bin/sh
# test-quickstart.sh: run /quickstart/ exactly as published, as a new user on fresh machines.
#
#   sh scripts/test-quickstart.sh [PAGE]
#
# Every command, expected line and symptom is read from the page itself (pre.qs-cmd data-step,
# pre.qs-out data-expect, pre.qs-fix data-fix, code data-symptom), so the page and this test cannot
# drift. Each scenario starts from a fresh machine:
#   QS_RUNNER=docker (default)  a new container from the image the page's own container fix names
#                               (docker run -it --rm IMAGE), or QS_IMAGE; the host's architecture
#   QS_RUNNER=vm                a new x86-64 virtual machine under qemu-system-x86_64: a copy-on-write
#                               overlay of QS_VM_IMAGE (an Ubuntu cloud image, for example
#                               noble-server-cloudimg-amd64.img checked against its SHA256SUMS), booted
#                               straight into the same build's QS_VM_KERNEL and QS_VM_INITRD (unpacked/
#                               ...-vmlinuz-generic and ...-initrd-generic) with a 20 minute device wait,
#                               because software emulation is too slow for systemd's 90 second default;
#                               set up by cloud-init, results read back over a second serial port
# Scenarios:
#   main           a new account with sudo runs steps 1 to 6 in one login shell; each step must
#                  exit 0 and print its expected line
#   no-sudo        as root without sudo: step 1 shows the symptom; the fix; step 1 passes
#   no-qemu        x86-64 only: step 1 without qemu, step 2, step 3 shows the symptom; fix; step 3
#   no-folder      step 1, then step 3 without step 2 shows the symptom; the fix; step 3
#   already-there  steps 1, 2, step 2 again shows the symptom; fix; step 3
#   server-down    www.aienos.com unreachable: step 2 shows the symptom; fix; step 3
#   as-root        the Mac or Windows container path: root, no-sudo fix, steps 1 to 5, step 6
#                  shows the symptom; the account fix runs step 6 in the new account, which passes
#   missing        step 1, then step 6 while git cannot reach www.aienos.com/rad (a url.insteadOf to a
#                  closed port) or rosa.radicle.network (hosts entry): every project shows the
#                  symptom; the fix (step 6 with another backup server) must still end with step 6's line
# Then two negative controls: a mutated expected line and a mutated symptom must each be refused.
#
# Environment: QS_RUNNER, QS_IMAGE, QS_VM_IMAGE, QS_VM_KERNEL, QS_VM_INITRD, QS_VM_TIMEOUT (seconds
# per machine, default 7200),
# QS_CPUSET (cores for the container or the virtual machine; the machine gets that many CPUs),
# QS_OUT (work directory, default a new mktemp -d), QS_ONLY (space-separated scenario names).
# Needs awk, sed, grep, and docker, or qemu-system-x86_64, qemu-img and xorriso. Exit 0 when all passed.
set -eu
R=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
PAGE=${1:-$R/public/quickstart/index.html}
[ -f "$PAGE" ] || { echo "FAIL no page $PAGE"; exit 1; }
# 2026-11-14: Radicle was removed and the step 2 download is not open yet (it moves to Interplane),
# so the published page has no download command and the scenarios below cannot run. Refuse to
# report PASS until the page carries a step 2 command again.
grep -q 'data-step="2"' "$PAGE" || { echo "NOT_RUN quickstart: the page has no step 2 download (not open yet)"; exit 2; }
RUNNER=${QS_RUNNER:-docker}
case $RUNNER in
  docker) ;;
  vm) for f in "${QS_VM_IMAGE:-}" "${QS_VM_KERNEL:-}" "${QS_VM_INITRD:-}"; do
        [ -f "$f" ] || { echo "FAIL QS_RUNNER=vm needs QS_VM_IMAGE, QS_VM_KERNEL and QS_VM_INITRD"; exit 1; }
      done ;;
  *) echo "FAIL QS_RUNNER must be docker or vm"; exit 1 ;;
esac
T=${QS_OUT:-$(mktemp -d)}
mkdir -p "$T/qs"
fails=0
pass() { printf 'PASS %s\n' "$*"; }
bad() { printf 'FAIL %s\n' "$*"; fails=$((fails + 1)); }

# 1. Extract. Entities are undone in the order that cannot double-decode (&amp; last).
awk -v d="$T/qs" '
function flush() { if (f != "") { close(f); f = "" } }
{
  line = $0
  if (f == "" && match(line, /<pre class="qs-(cmd|out|fix)" data-(step|expect|fix)="[a-z0-9-]+"><(code|samp)>/)) {
    head = substr(line, RSTART, RLENGTH)
    kind = head; sub(/^<pre class="qs-/, "", kind); sub(/".*/, "", kind)
    name = head; sub(/^.*data-[a-z]+="/, "", name); sub(/".*/, "", name)
    f = d "/" kind "-" name
    if (seen[f]++) { print "duplicate " f > "/dev/stderr"; exit 3 }
    line = substr(line, RSTART + RLENGTH)
  }
  if (f != "") {
    if (match(line, /<\/(code|samp)><\/pre>/)) { print substr(line, 1, RSTART - 1) > f; flush(); next }
    print line > f
  }
  while (match(line, /<code data-symptom="[a-z0-9-]+">[^<]*<\/code>/)) {
    s = substr(line, RSTART, RLENGTH); line = substr(line, RSTART + RLENGTH)
    n = s; sub(/^<code data-symptom="/, "", n); sub(/".*/, "", n)
    t = s; sub(/^[^>]*>/, "", t); sub(/<\/code>$/, "", t)
    print t > (d "/symptom-" n); close(d "/symptom-" n)
  }
}' "$PAGE"
for f in "$T"/qs/*; do
  sed -e 's/&lt;/</g' -e 's/&gt;/>/g' -e 's/&quot;/"/g' -e "s/&#39;/'/g" -e 's/&amp;/\&/g' "$f" > "$f.tmp"
  mv "$f.tmp" "$f"
done
for n in 1 2 3 4 5 6; do
  [ -s "$T/qs/cmd-$n" ] && [ -s "$T/qs/out-$n" ] || { echo "FAIL page lacks step $n or its expected line"; exit 1; }
done
for n in no-sudo no-qemu no-folder already-there server-down as-root missing; do
  [ -s "$T/qs/fix-$n" ] && [ -s "$T/qs/symptom-$n" ] || { echo "FAIL page lacks fix or symptom $n"; exit 1; }
done
[ -s "$T/qs/fix-container" ] || { echo "FAIL page lacks the container fix"; exit 1; }
case $(cat "$T/qs/fix-container") in
  "docker run -it --rm "*) IMAGE=${QS_IMAGE:-$(sed 's/.* //' "$T/qs/fix-container")} ;;
  *) echo "FAIL container fix is not a docker run line"; exit 1 ;;
esac
[ "$RUNNER" = vm ] && IMAGE=$QS_VM_IMAGE
sed 's/ qemu-user-static//' "$T/qs/cmd-1" > "$T/qs/cmd-1-noqemu"
cmp -s "$T/qs/cmd-1" "$T/qs/cmd-1-noqemu" && { echo "FAIL step 1 does not install qemu-user-static"; exit 1; }
pass "extracted $(ls "$T/qs" | wc -l | tr -d ' ') blocks from $PAGE; $RUNNER $IMAGE"

# 2. In-machine helpers. Steps are sourced so that a cd carries over, as in one terminal.
cat > "$T/qs/lib.sh" <<'EOF'
step() { # step NAME FILE: run FILE in this shell, output to /out/NAME.log, status to /out/NAME.rc
  { . "$2"; } > "/out/$1.log" 2>&1 </dev/null
  echo $? > "/out/$1.rc"
}
EOF

# run SCENARIO ROOTSCRIPT: ROOTSCRIPT runs as root on a fresh machine; /qs holds the extracted
# blocks, /out comes back as $T/out-SCENARIO.
run() {
  sc=$1; o=$T/out-$1
  rm -rf "$o"; mkdir -p "$o"; chmod 777 "$o"
  printf '%s\n' "$2" > "$T/qs/root-$sc.sh"
  chmod -R a+rX "$T/qs"
  if [ "$RUNNER" = docker ]; then
    docker run --rm ${QS_CPUSET:+--cpuset-cpus "$QS_CPUSET"} -v "$T/qs:/qs:ro" -v "$o:/out" \
      "$IMAGE" bash "/qs/root-$sc.sh" > "$o/machine.log" 2>&1 || true
    return 0
  fi
  v=$T/vm-$sc; rm -rf "$v"; mkdir -p "$v"
  tar -C "$T" -czf "$v/qs.tgz" qs
  cat > "$v/qsrun.sh" <<EOF
mkdir -p /out && chmod 777 /out && tar -C / -xzf /root/qs.tgz
bash /qs/root-$sc.sh > /out/machine.log 2>&1
cd /out && for f in *; do printf '===QSFILE %s\n' "\$f"; base64 -w0 "\$f"; printf '\n'; done > /dev/ttyS1
printf '===QSDONE\n' > /dev/ttyS1
poweroff
EOF
  {
    printf '#cloud-config\nwrite_files:\n'
    for f in qs.tgz qsrun.sh; do
      printf '  - path: /root/%s\n    encoding: b64\n    content: %s\n' "$f" "$(base64 -w0 "$v/$f")"
    done
    printf 'runcmd:\n  - [bash, /root/qsrun.sh]\n'
  } > "$v/user-data"
  printf 'instance-id: qs-%s\nlocal-hostname: qs\n' "$sc" > "$v/meta-data"
  xorriso -as mkisofs -quiet -o "$v/seed.iso" -V cidata -J -r "$v/user-data" "$v/meta-data" 2>/dev/null
  qemu-img create -q -f qcow2 -F qcow2 -b "$QS_VM_IMAGE" "$v/disk.qcow2" 20G
  ncpu=$(printf '%s\n' "${QS_CPUSET:-0}" | awk -F, '{ n = 0; for (i = 1; i <= NF; i++) { split($i, a, "-"); n += (a[2] == "" ? 1 : a[2] - a[1] + 1) } print n }')
  ${QS_CPUSET:+taskset -c "$QS_CPUSET"} timeout "${QS_VM_TIMEOUT:-7200}" qemu-system-x86_64 \
    -accel tcg,thread=multi -cpu max -smp "$ncpu" -m 4096 -display none -no-reboot \
    -kernel "$QS_VM_KERNEL" -initrd "$QS_VM_INITRD" \
    -append "root=LABEL=cloudimg-rootfs ro console=ttyS0 systemd.default_device_timeout_sec=1200" \
    -serial "file:$v/console.log" -serial "file:$v/data.log" -drive "file=$v/disk.qcow2,if=virtio" \
    -drive "file=$v/seed.iso,if=virtio,format=raw,readonly=on" -nic user,model=virtio-net-pci \
    > "$v/qemu.log" 2>&1 || true
  tr -d '\r' < "$v/data.log" | awk -v d="$o" '
    /^===QSFILE / { name = substr($0, 11); getline; print > (d "/" name ".b64"); close(d "/" name ".b64") }'
  for f in "$o"/*.b64; do [ -f "$f" ] && base64 -d "$f" > "${f%.b64}" && rm -f "$f"; done
  grep -q '^===QSDONE' "$v/data.log" || printf 'NOTE %s: the machine did not finish (console %s)\n' "$sc" "$v/console.log"
  rm -f "$v/disk.qcow2"
}
NEWUSER='apt-get update -qq >/dev/null 2>&1 && apt-get install -y -qq sudo >/dev/null 2>&1
useradd -m -s /bin/bash newcomer && echo "newcomer ALL=(ALL) NOPASSWD:ALL" > /etc/sudoers.d/newcomer
uname -m > /out/arch'
asuser() { # asuser SCENARIO BODY: write BODY as the new account's script, print the line that runs it
  printf '. /qs/lib.sh\n%s\n' "$2" > "$T/qs/user-$1.sh"
  printf 'su - newcomer -c "bash /qs/user-%s.sh"' "$1"
}

has() { [ -f "$1" ] && { [ ! -s "$2" ] || grep -F -q -- "$(cat "$2")" "$1"; }; }
ok() { # ok SCENARIO NAME EXPECTFILE: NAME exited 0 and printed the expected line
  o=$T/out-$1
  if [ "$(cat "$o/$2.rc" 2>/dev/null)" = 0 ] && has "$o/$2.log" "$3"; then pass "$1 $2: \"$(cat "$3")\""
  else bad "$1 $2: rc $(cat "$o/$2.rc" 2>/dev/null || echo none), expected \"$(cat "$3")\" (log $o/$2.log)"; fi
}
sym() { # sym SCENARIO NAME SYMPTOM: NAME failed and printed the symptom
  o=$T/out-$1
  if [ "$(cat "$o/$2.rc" 2>/dev/null || echo 0)" != 0 ] && has "$o/$2.log" "$T/qs/symptom-$3"; then
    pass "$1 $2 shows the symptom \"$(cat "$T/qs/symptom-$3")\""
  else bad "$1 $2: rc $(cat "$o/$2.rc" 2>/dev/null || echo none), symptom \"$(cat "$T/qs/symptom-$3")\" not seen (log $o/$2.log)"; fi
}
want() { [ -z "${QS_ONLY:-}" ] || case " $QS_ONLY " in *" $1 "*) ;; *) return 1 ;; esac; }

if want main; then
  run main "$NEWUSER
$(asuser main 'cd ~; for n in 1 2 3 4 5 6; do step s$n /qs/cmd-$n; done; du -sk ~/si > /out/du-si; du -sk ~/sovereign-intelligence > /out/du-projects')"
  for n in 1 2 3 4 5 6; do ok main "s$n" "$T/qs/out-$n"; done
  printf 'NOTE main ran on %s; si folder %s KiB, projects %s KiB\n' "$(cat "$T/out-main/arch" 2>/dev/null)" \
    "$(cut -f1 "$T/out-main/du-si" 2>/dev/null)" "$(cut -f1 "$T/out-main/du-projects" 2>/dev/null)"
fi
if want no-sudo; then
  run no-sudo '. /qs/lib.sh; cd ~; command -v sudo > /out/has-sudo; step s1 /qs/cmd-1; step fix /qs/fix-no-sudo; step s1again /qs/cmd-1'
  if [ -s "$T/out-no-sudo/has-sudo" ]; then
    printf 'NOTE no-sudo not applicable: this machine comes with sudo (%s)\n' "$(cat "$T/out-no-sudo/has-sudo")"
  else
    sym no-sudo s1 no-sudo; ok no-sudo fix /dev/null; ok no-sudo s1again "$T/qs/out-1"
  fi
fi
if want no-qemu; then
  run no-qemu "$NEWUSER
$(asuser no-qemu 'cd ~; step s1 /qs/cmd-1-noqemu; step s2 /qs/cmd-2; step s3 /qs/cmd-3; step fix /qs/fix-no-qemu; step s3again /qs/cmd-3')"
  if [ "$(cat "$T/out-no-qemu/arch" 2>/dev/null)" = x86_64 ]; then
    sym no-qemu s3 no-qemu; ok no-qemu fix /dev/null; ok no-qemu s3again "$T/qs/out-3"
  else
    printf 'NOTE no-qemu not applicable on %s (qemu is only needed on x86-64)\n' "$(cat "$T/out-no-qemu/arch" 2>/dev/null)"
  fi
fi
if want no-folder; then
  run no-folder "$NEWUSER
$(asuser no-folder 'cd ~; step s1 /qs/cmd-1; step s3 /qs/cmd-3; step fix /qs/fix-no-folder; step s3again /qs/cmd-3')"
  sym no-folder s3 no-folder; ok no-folder fix /dev/null; ok no-folder s3again "$T/qs/out-3"
fi
if want already-there; then
  run already-there "$NEWUSER
$(asuser already-there 'cd ~; step s1 /qs/cmd-1; step s2 /qs/cmd-2; step s2again /qs/cmd-2; step fix /qs/fix-already-there; step s3 /qs/cmd-3')"
  sym already-there s2again already-there; ok already-there fix /dev/null; ok already-there s3 "$T/qs/out-3"
fi
if want server-down; then
  run server-down "$NEWUSER
echo '127.0.0.1 www.aienos.com' >> /etc/hosts
$(asuser server-down 'cd ~; step s1 /qs/cmd-1; step s2 /qs/cmd-2; step fix /qs/fix-server-down; step s3 /qs/cmd-3')"
  sym server-down s2 server-down; ok server-down fix /dev/null; ok server-down s3 "$T/qs/out-3"
fi
if want as-root; then
  run as-root '. /qs/lib.sh; cd ~; step nosudo /qs/fix-no-sudo; for n in 1 2 3 4 5 6; do step s$n /qs/cmd-$n; done
{ bash /qs/fix-as-root < /qs/cmd-6; } > /out/fix.log 2>&1; echo $? > /out/fix.rc'
  ok as-root nosudo /dev/null
  for n in 1 2 3 4 5; do ok as-root "s$n" "$T/qs/out-$n"; done
  sym as-root s6 as-root; ok as-root fix "$T/qs/out-6"
fi
if want missing; then
  run missing "$NEWUSER
echo '127.0.0.1 rosa.radicle.network' >> /etc/hosts
$(asuser missing 'cd ~; step s1 /qs/cmd-1; git config --global url.https://127.0.0.1:9/.insteadOf https://www.aienos.com/rad/; step s6 /qs/cmd-6; step fix /qs/fix-missing')"
  ok missing s1 "$T/qs/out-1"; sym missing s6 missing; ok missing fix "$T/qs/out-6"
fi

# 3. Negative controls: the checker must refuse a wrong expected line and a wrong symptom. A full run
# (no QS_ONLY) fails if neither main nor as-root left a log to run them on.
controls=0
for sc in main as-root; do
  [ -f "$T/out-$sc/s4.log" ] || continue
  sed 's/42/43/' "$T/qs/out-4" > "$T/neg-out-4"
  if has "$T/out-$sc/s4.log" "$T/neg-out-4"; then bad "negative control: mutated expected line \"$(cat "$T/neg-out-4")\" accepted"
  else pass "negative control: mutated expected line \"$(cat "$T/neg-out-4")\" refused ($sc s4)"; fi
  printf 'sudo: command was found\n' > "$T/neg-sym"
  if has "$T/out-$sc/s1.log" "$T/neg-sym"; then bad "negative control: mutated symptom accepted"
  else pass "negative control: mutated symptom refused ($sc s1)"; fi
  controls=1
  break
done
[ -n "${QS_ONLY:-}" ] || [ "$controls" = 1 ] || bad "negative controls did not run: no s4 log from main or as-root"
printf 'NOTE logs in %s\n' "$T"
if [ "$fails" -gt 0 ]; then printf 'RESULT FAIL %s\n' "$fails"; exit 1; fi
printf 'RESULT PASS\n'
