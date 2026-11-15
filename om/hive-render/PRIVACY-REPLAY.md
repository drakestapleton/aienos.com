# Hive privacy replay

Host-only verification. The collector is run only with newly created empty source
directories. No live transcripts, service configuration or publication endpoint
are used. Existing Python oracles remain unchanged; this replay exercises their
renderer and receiver cases without invoking Python, and adds collector startup
configuration controls. Node is a verification tool, not a serving dependency.

## Run

Use Linux AArch64 and the committed compiler whose SHA-256 is
`734f0a39319fbfa930bcc62cb30dbf06d47d78e126372b74f5baf478e6126b61`.
From the repository root:

```sh
cargo test --workspace
cargo clippy -p hive-feed --all-targets -- -D warnings
cargo build -p hive-feed --bins
scratch=$(mktemp -d)
om/hive-page/omc < om/hive-render/render.om > "$scratch/render"
chmod +x "$scratch/render"
cmp "$scratch/render" om/hive-render/hive-render
cd om/hive-render
node test-replay.mjs "$scratch/render" ../hive-page/omc "$scratch/replay" ../../target/debug/hive-receive ../../target/debug/hive-feed
```

Check the compiler digest before execution, and stop if compilation or any check
fails. The `native-privacy` CI job performs that digest check and runs the replay
on an isolated AArch64 host. Its trigger includes collector and renderer changes.

## Exercised evidence

Local execution used Node v24.21.0 and the exact compiler above. It passed:

- Native renderer regeneration equals the committed executable.
- Deterministic output, every byte through the production escaper, Unicode, XSS
  payloads, malformed input, schema and field limits, hierarchy, dates, deep
  trees and both output pools.
- Every tested human interaction role refuses with no partial renderer output;
  an assistant reply remains accepted.
- Actual receiver publication, failed-render retention, malformed and human-role
  snapshot refusal, and overlapping-stream ordering.
- Actual collector startup with isolated empty source directories: missing list
  and invalid alias refuse before output; explicit empty and valid lists work.
- Rust unit controls first failed against the draft for a missing private list
  and an arbitrary public alias. They pass with the corrections. The full
  workspace suite and strict hive-feed clippy check also pass.

The original main renderer accepted the canonical synthetic `drake`-role
snapshot with exit 0. The corrected renderer refused that same snapshot with
exit 108 and no output. An earlier noncanonical fixture was rejected by both
and is not counted as the negative control.

The date oracle was obtained from WolframLanguageEvaluator:
`Table[{y,DateDifference[{y,2,28},{y,3,1},"Second"]},{y,{1900,2000,2024,2026}}]`
returned 86400, 172800, 172800 and 86400 seconds respectively. These are the
expected values used by the replay, not timings measured from the program.

## Limits

This checks source and isolated host behavior. It does not activate the live
collector, remove previously published material, or promise perfect
secret detection. Since 2026-11-14 (Drake: "everything I am doing is public")
the collector has one filter. The sentence at the top of
`crates/hive-feed/src/privacy.rs` is: After NFKC, folding every non-ASCII
character that is not a decimal digit through the Unicode confusables table,
stripping zero-width characters before and after that fold, stripping
nonspacing marks after the fold, and setting aside a trailing run of dots, a
token (a run of letters of any script, Unicode decimal digits, and `_` `-` `@`
`.` `+`) is withheld when it is an email address (a local part, `@`, and a
dotted domain whose labels are letters, decimal digits, or hyphens and whose
last label is at least two letters) and that address is not on the operator
allowlist, or six or more decimal digits with optional hyphens and an optional
leading `+`, or a hyphen-segment that mixes an ASCII letter with a decimal
digit or holds six or more decimal digits unless the whole token is ASCII
letters with at most one hyphen and exactly one trailing decimal digit, or a
word of twelve or more characters with an internal capital; a token that
contains `@` but is not an email is kept, including a density suffix of
decimal digits, `x`, a dot and letters such as `image@2x.png` and
`jane@2x.com`, and every other token is kept, with a set-aside dot run written
back after a withheld token. Written limits of that shape:
letter-only passwords stay (`letmein`); letters plus one trailing digit stay
(`hunter2`, `OAuth2`); a short digit run stays (`94043`); a 64-hex private key
and a sha256 or git sha are the same shape, so the digest is withheld; a
base64 spelling of an ordinary word, a `user:pass@` host, a percent-encoded
address and a secret split by spaces stay when no one piece has that shape;
`2024-11-15`, `x86_64`, `v1.2.3` and a phone or ZIP+4 are withheld. There is no
quote matching and no private repository list. The operator's own addresses
come from `--own-emails`; a missing list is accepted (every address is then
withheld) and an unreadable one refuses before publication.
