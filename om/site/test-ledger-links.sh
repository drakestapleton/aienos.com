#!/bin/sh
# ORACLE: checks what the Omega ledger linker (om/site/ledger.om lk_tresolve) wrote into a built dist.
# Ledger L402 names `.github profile/cudaplusplus@ef6abb8; drakestapleton.com ... works/cudaplusplus@62a663d`.
# A repository named in one clause must not carry past `;`: the second commit belongs to
# drakestapleton.com (not on the forge) and stays plain text, while the first stays linked under .github.
# Usage: sh om/site/test-ledger-links.sh [DIST]   (exit 0 pass, 1 fail)
dist=${1:-dist}
page=$dist/now/index.html
[ -s "$page" ] || { echo "test-ledger-links: FAIL no $page"; exit 1; }
fail=0
grep -qF 'works/cudaplusplus@62a663d' "$page" || { echo 'test-ledger-links: FAIL L402 token absent'; fail=1; }
if grep -qF '>works/cudaplusplus@62a663d</a>' "$page"; then
  echo 'test-ledger-links: FAIL works/cudaplusplus@62a663d is linked (repository carried past ";")'; fail=1
fi
grep -qF 'href="https://interplane.io/drakestapleton/.github/commit/ef6abb8"' "$page" \
  || { echo 'test-ledger-links: FAIL profile/cudaplusplus@ef6abb8 lost its .github link'; fail=1; }
[ $fail = 0 ] && echo 'test-ledger-links: PASS'
exit $fail
