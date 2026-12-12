# Verification evidence and limits

Actual planning checks: clean branch/index/worktree at ad82117; local origin/main matches; instruction/feature/call-path reads; source inventory hashes; successful panel doctor after documented Grok CLI adaptation; pristine external build with the exact CI dependency pin; finite child SQL row-count/timing probes; baseline integration test timing. See [experiments](experiments.md) and adjacent result artifacts.

No new tests or product changes were written during planning. The mandatory red no-crash test against the actual private recovery verifier remains an implementation gate, not a claimed planning test result. Full CI, modified readiness timing, deterministic retry tests and hosted results remain proposed verification.

The absent sibling dependency in the requested checkout does not require Matt: provision the existing control-plane repository at CI's exact pin beside this checkout (or execute all work in an isolated sibling layout). Do not change Cargo.toml to point to a private checkout. An external pristine workspace with that pin built successfully during planning.

The review-gauntlet skill supplied by the operator is part of the later implementation session. Running it now would violate the explicit planning-only scope and its own requirement for a substantive branch diff. Fable/Astra read-only reviews and their fold are now completed separately; see plan-reviews/dispositions.md. Focused confirmation of the revised design is recorded in plan-reviews/confirmation.md. Neither is a substitute for implemented-code review.


Independent-review fold verification: the original full corpus hash is bc4e3b14d46d82d859bf9be9f9da8f41084ef07ef03010b0d72b40e86d63afe1, reproduced with the original sorted sha256sum manifest excluding plan-reviews. All source-inventory entries match current ad82117. Original fable.md/astra.md digests are retained in local verification.json; neither file was edited. Code reads verified all 24 findings. Package gates, literal RNG vectors, comparable CI timings, new process controls and the 1000-case property run remain future implementation gates, not experiments performed in this fold. No source, Git index/ref, hub or remote mutation is authorized in this session.

Final fold checks: all 24 original findings dispositioned (18 accepted, 5 partially accepted, 1 rejected, 0 deferred). All six confirmation responses read end to end and checked against source; no tools were used by the seats. Raw Grok Blocked verdicts remain recorded with resolved local corrections rather than rewritten as provider approval. Both packet hashes and local changes are in the publishable confirmation summary. Final source inventory has 27 unchanged inputs. The 13-file publication allowlist passes identifier/whitespace/link checks; proposed shell and embedded Python snippets parse without executing implementation gates. Application-context digest remains valid. No source/index/ref/hub/remote edit, commit, push or PR occurred.

## Implementation baseline (2026-12-12)

Source inventory verified at ad82117. A detached scratch worktree, with the unchanged baseline lockfile and CI-pinned sibling dependency, ran the new private no-crash test alone. It executed exactly one test, completed three journaled batches, and failed with exit 101: `SQLite batch atomicity violated ... 256/257 nodes updated (not all-or-nothing)`. The test-only diff and complete command/output are retained outside the repository.

The disposable baseline rand-0.8 probe captured these literal vectors before workload, oracle or delay refactoring. Each row is master seed, zero-based draw, child seed, library delay (ms), full-stack delay (ms).

```text
42 0 9713269763989775522 211 327
42 1 10011513049433592189 96 257
42 2 11740708795755607249 99 350
42 3 7487565853151867058 75 181
42 4 633513173585076202 127 124
42 5 7654602743214997928 140 323
42 6 13603079691933612283 136 101
42 7 15665927001465599799 34 490
42 8 2421668070752551774 208 94
42 9 59990589126097438 32 417
42 10 17195042692806716983 8 88
42 11 9336807752121363465 13 312
42 12 7206207196509697618 13 287
42 13 2598777197943013338 155 286
42 14 9648369018563374588 177 71
42 15 4034406043281793424 8 343
42 16 232299854469476298 110 497
42 17 9578448464351515635 103 148
42 18 927385807442564836 83 324
42 19 11924907057293251871 132 405
42 20 15602080788219557311 247 14
42 21 9181438499313657906 243 412
42 22 9333639979149709251 116 109
42 23 1079037894117179173 143 223
42 24 6475006809388010320 238 479
77777 0 15268172766211174335 83 472
77777 1 15529742790764224782 86 217
77777 2 9337540581964477867 169 365
77777 3 2180189333631591698 197 285
77777 4 15270066464505141604 55 479
77777 5 12163091339592202399 32 472
77777 6 1927994800145299247 63 488
77777 7 10160670957791169720 122 60
77777 8 6476703910957698255 150 261
77777 9 3714607147287303656 117 345
77777 10 6455590692423728178 66 98
77777 11 16659973217853077649 102 313
77777 12 37098128179332706 3 232
77777 13 10348858470326937018 79 86
77777 14 18283136531985615129 74 215
77777 15 1148487231905088927 132 413
77777 16 1763609628152270019 219 15
77777 17 8776415451867717860 6 221
77777 18 11862373555888637430 22 434
77777 19 16746281000117884965 53 373
77777 20 337046782987311242 169 339
77777 21 13598594666791784724 162 266
77777 22 17965396863642204114 58 457
77777 23 8234604581923625857 34 210
77777 24 2152468080613178033 15 389
```

Initial Rust 1.99 clippy exposed pre-existing `double_must_use` diagnostics in the server async-trait expansion. No production change was made; verification uses installed Rust 1.98.1, consistent with the latest baseline lint-fix commit. Build outputs and test artifacts remain external. Comparable baseline and final warm timings are recorded after that toolchain selection.
