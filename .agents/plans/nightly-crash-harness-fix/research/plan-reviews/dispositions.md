# Independent plan-review dispositions

All 24 findings below were verified by reading the actual repository at `ad82117b5dc65b05cdb92ed5b392b886160f034f`, not by adopting the reviewers' claims. All source-inventory hashes matched. Before edits, the complete reviewed plan corpus reproduced SHA-256 `bc4e3b14d46d82d859bf9be9f9da8f41084ef07ef03010b0d72b40e86d63afe1` using the original sorted file/hash manifest excluding plan-reviews. Both original review files remain unchanged. Repo-relative line evidence refers to that source revision; plan section names refer to this revised plan. New symbols/tests are proposals, not implemented facts.

| Decision | Count |
|---|---:|
| Accepted | 18 |
| Partially accepted | 5 |
| Rejected | 1 |
| Deferred | 0 |
| Total | 24 |

No unresolved finding needs Matt. Product issues `snapshot-store-0vhg` and `snapshot-store-mlnm` remain out of scope. Implementation tests/timings are mandatory future gates, not claimed results of this planning fold.

## Fable F1 — Accepted — Publishable research boundary

Verification: `.agents/plans/nightly-crash-harness-fix/research/request.md:11,13` under this plan contains a private machine identifier; `.agents/plans/nightly-crash-harness-fix/research/proposal-packet.md` and later packet copies duplicate that input. The original `05-execution-handoff.md`, Definition of done, scanned only absolute paths. Reading those artifacts confirms the scanner could pass while an identifier remained. This is an artifact/privacy gap, not a product defect.

Changed: **05 / Definition of done and rollback** now gives an exact 13-file publishable plan allowlist, a failing identifier scanner covering the machine family/name patterns, explicit staged-name/manual-diff checks, and exclusion of raw reviews/prompts/packets/logs/helper. It includes source-inventory and sanitized disposition/confirmation summaries to retain executable evidence. **00 / Review coverage** and **research/verification-evidence.md** provide self-contained provenance without requiring private raw artifacts. No files are staged or committed now.

## Fable F2 — Partially accepted — Nonvacuous post-ready evidence

Verification: `crates/snapstore-crash/src/child.rs:557–577` performs successive batches and synchronous journal records, but `crates/snapstore-crash/src/harness.rs:248–250` permits just 2–249 ms between spawn/reference time and kill. Ready-after-one-ack necessarily guarantees one pre-kill ack without proving progress. The proposed aggregate >=1 post-ready ack in that random window is not safe on arbitrary slow storage; planning measurements do not establish a universal lower latency bound.

Changed: **02 / Tests and acceptance** distinguishes ten-cycle acknowledged crash/recovery from mandatory direct-child >=2-ack progress and synchronized event-order testing. It records ten delays and actual post_ready_acks, but rejects a random-window ack threshold. **00 / Outcome** and **05 / Timing** carry the same contract. This provides observable ongoing work without a new fsync performance requirement or a claim of mid-statement interruption.

## Fable F3 — Partially accepted — Warm-up timing deviation

Verification: the original **02 / Change surface** and **00 / Risks** already explicitly said warm-up removes SQLite setup/first-batch random kills; the claim that this was unflagged is overstated. The deviation from setup-only scope wording is real: `crates/snapstore-crash/src/child.rs:518–557` separates node setup from the first batch.

Changed: **02 / Change surface** labels the deliberate scope-C deviation prominently, explains the acknowledgment tradeoff and complementary finite/failpoint coverage. **research/decision.md / Independent review fold** preserves that rationale. Keep warm-up; no unresolved product choice is introduced.

## Fable F4 — Accepted — Finite readiness rule

Verification: the current child is finite at `crates/snapstore-crash/src/child.rs:557` and records only after update success at `:570–577`; no ready file exists in current code. `crates/snapstore-crash/src/harness.rs:680–698` already identifies batch journal records and batch-exp rows without Scenario. The old plan did not settle finite publication.

Changed: **02 / Change surface** specifies BOTH finite ops>0 and continuous SQLite publish once after setup plus the first valid flushed ack; ops=0 never publishes. **01 / Existing evidence, Oracle contract, red proof** keeps the recovery signature unchanged, uses ready/rows/acks, requires valid acks for manually ready fixtures, and extends the finite no-crash test to assert readiness in package 02.

## Fable F5 — Partially accepted — Default exit policy

Verification: `crates/snapstore-crash/src/harness.rs:310–315` discards kill/wait status, then `:254–255` always recovers. A fatal nonzero-default rule would add a new failure class to an existing green schedule; an uninstrumented baseline cannot measure it.

Changed: **02 / Finite exit contract and default baseline** keeps unexpected finite default/no-explicit-failpoint exits report-only (`default_unexpected_exits`) unless recovery fails, and requires recovery after every reaped finite outcome. **05 / Timing** specifies disposable reaper-only status instrumentation plus exact 1000-cycle/seed42/matrix0 before/after samples. Reject promotion to fatal based only on a successful sample: the existing policy is retained for this scoped fix. Explicit failpoint invocation errors and continuous SQLite lifecycle errors remain failures.

## Fable F6 — Accepted — Fake launcher and reap evidence

Verification: `crates/snapstore-crash/src/lib.rs:9–13` and `crates/snapstore-crash/src/main.rs:11–15` compile the same modules into separate lib/bin test executables. No fake launcher exists yet; ETXTBSY is a plausible fork/open-write descriptor hazard of the proposed executable-file test, not a reproduced current-repo failure. Current `crates/snapstore-crash/src/harness.rs:305–306,310–315` has only PID ownership.

Changed: **02 / Parent lifecycle, Tests** defines private prefix_args and `/bin/sh -c` inline scripts, finite `exec sleep 30`, cfg(unix), immediate guards, recorded $$ and ESRCH checks for direct fake children. It specifies separate termination evidence for orphaned writers (which the test cannot reap). No temporary executable file or orphan sleep descendant.

## Fable F7 — Accepted — Early feature-off lint gates

Verification: `crates/snapstore-crash/src/harness.rs:189–213` compiles matrix work only with failpoints; `:25` already allows dead_code on the matrix-only constant. `.github/workflows/ci.yaml:42` denies warnings feature-off and `:50` repeats with failpoints.

Changed: **02 / Gates** and **03 / Unit tests and acceptance** run feature-off clippy immediately as well as feature-on. **03 / Selected contract** cfg-gates MatrixPrefix and its arm, rather than waiting for the final workspace gate to reveal dead code.

## Fable F8 — Accepted — Fixture construction and cost

Verification: `crates/snapstore-crash/src/child.rs:518–553` creates 257 nodes one by one; `:557` cannot stop setup early for a partial fixture. `crates/snapstore-crash/src/child.rs:104` holds FailScenario for the whole call; the pinned fail 0.5.1 implementation holds its global SCENARIO mutex at setup. `crates/snapstore-crash/src/lib.rs:9–13`, `crates/snapstore-crash/src/main.rs:11–15`, and `.github/workflows/ci.yaml:46,52` confirm duplicate targets/configurations. Exact added cost remains unmeasured.

Changed: **01 / Required tests** defines checked setup helper with leaf_count, closed OnceLock pristine fixture per process, independent recursive copies (no hardlinks/live WAL), explicit partial construction, and real-workload exceptions for red/crash tests. **01 / Gates** and **05 / Timing** measure lib/bin tests in both features and comparable complete CI commands before/after.

## Fable F9 — Accepted — Child self-termination

Verification: `crates/snapstore-crash/src/child.rs:101–127,557–579` currently has finite lifetime and no parent-liveness facility. Replacing ops with an endless batch loop creates an orphan risk if the parent dies; the reaper at `crates/snapstore-crash/src/harness.rs:310–315` cannot run after parent SIGKILL. `crates/snapstore-crash/Cargo.toml:44` already enables nix signal/process; the pinned nix 0.29 API supplies safe set_pdeathsig.

Changed: **02 / Child lifetime** specifies Linux parent-death SIGKILL, explicit expected-parent PID with post-arming getppid recheck, pre-setup enforcement, and independent 120-second watchdog exit. **02 / Tests and gates** requires supervisor-death and startup-mismatch controls with immediate cleanup guards. **00 / Risks** reflects parent disappearance. No dependency/product change.

## Fable F10 — Partially accepted — Local counter attribution

Verification: `crates/snapstore-pagestore/src/ingest.rs:609–616` increments before checking whether the index is still stale, so unrelated sabotage/organic reads can bump the counter. Existing bare assertions are `crates/snapstore-server/tests/gc_properties.rs:149,166`. `crates/snapstore-server/tests/gc_model/mod.rs:592,1279` gives approximate 16-record packing, not an exact three-pack contract (headers/cap/fencing affect packing).

Changed: **04 / Coverage asserts** strengthens BOTH call sites to helper_delta>=local_probes>=1 and preserves their positive messages. The isolated target requires enabled delta==local_probes and disabled delta=0. **04 / Deterministic exerciser** derives/records the actual nonempty live old-pack set and proves one probe per selected pack. Reject a guessed fixed count of three; record the observed count instead.

## Fable F11 — Partially accepted — ENOENT precondition and cache ownership

Verification: `crates/snapstore-pagestore/src/ingest.rs:824–830` reads via the cached handle; `crates/snapstore-pagestore/src/read_cache.rs:113–124` returns a cached open file even after unlink. `crates/snapstore-pagestore/src/ingest.rs:603–604` matches both StoreError::Io and StoreError::Pack(PackError::Io), with ErrorKind::NotFound; no standalone NotFound variant. But normal GC already invalidates at `crates/snapstore-store/src/gc.rs:399` before unlink/hook `:400–401`, after copy warmed it at `:297`.

Changed: **04 / Deterministic exerciser** matches both error shapes and requires the stale direct read BEFORE the retry seam, relying on GC's own invalidation. Reject extra server callback invalidation because it masks a GC regression (Astra F7). **04 / Tests** explicitly permits invalidation in isolated pagestore setups only, with delete_pack and remove_if_in_pack (`crates/snapstore-pagestore/src/ingest.rs:705–706`), where no GC cycle supplies eviction.

## Fable F12 — Accepted — Prefix replay cost and lifecycle hints

Verification: `crates/snapstore-crash/src/harness.rs:163,191–196` consumes random cycles before matrix passes; FAILPOINTS contains 15 entries (`:26–43`). Nightly runs 1000 before 50 passes (`.github/workflows/nightly.yaml:32`). Existing hints at `crates/snapstore-crash/src/harness.rs:142–145,177–180,203–206` need centralization.

Changed: **03 / Selected contract** reports prefix case cost, keeps exact master-seed replay, and adds finite workload-only fresh-tempdir hints explicitly labeled no-kill/no-recovery, preserving effective failpoint/force-gc/build settings. Full-stack has no child mode and prints only its prefix/derived seed. Lifecycle errors use the same formatter; **02 / Reporting** requires it.

## Fable F13 — Accepted — Baseline delay vectors

Verification: `crates/snapstore-crash/src/harness.rs:248–249` is exactly StdRng(cycle_seed XOR 0xdeadbeef), range 2..250. Testing two new calls against each other could bless a changed formula.

Changed: **01 / Write the red test first** requires three literal pre-change master/index/derived-seed/delay vectors, and **02 / Timing, Tests** extracts the private helper used at the real call site and pins those literals. **03 / Tests** reuses the literal schedule evidence, keeping full-stack's different formula separate. These values must be captured in implementation before refactoring; none are fabricated as planning measurements.

## Fable F14 — Rejected — Optional acknowledgment durability floor

Verification: `crates/snapstore-crash/src/harness.rs:674–717` currently checks marker partial presence, not durable presence of every newest ack. The operator's scope-A rule explicitly permits empty timestamp selections as superseded or rolled back (`.agents/plans/nightly-crash-harness-fix/research/request.md`, Scope A). The planned empty-set rule can therefore accept a wholly absent acked batch; that limitation is real and intentional.

Changed: no oracle expansion. **01 / Oracle contract**, **00 / Risks**, and **research/decision.md / Independent review fold** explicitly retain the limitation and out-of-scope 0vhg boundary. Requiring updated_at>=max ack would change the chosen scope and could turn this into the deferred COMMIT-ack repair. No operator decision is needed to preserve the existing explicit non-goal.

## Fable F15 — Accepted — Future publication boundary

Verification: `CLAUDE.md:26–51` and `AGENTS.md` contain commit/push completion boilerplate, while original **05 / Work order** deferred publication policy. The current user instruction explicitly forbids commits/push/PR and overrides that boilerplate; a plan cannot grant present execution authority.

Changed: **05 / Opening, Work order** states that a LATER explicitly authorized implementation session commits and pushes its feature branch after gates, does not open a PR, and Matt opens the PR. **00 / Non-goals** keeps planning-only/no-bn/no-publication authority explicit. No publication occurred in this fold.

## Astra F1 — Accepted — Timestamp-only tear

Verification: `crates/snapstore-meta/src/actor.rs:491–495` creates each node with equal created_at/updated_at. Batch writes updated_at first (`:574–578`), separately from attrs (`:594–598`) and visit_count (`:601–605`). Therefore None/0 alone is not a pristine-state test and can hide a timestamp-only partial mutation with zero acks.

Changed: **01 / Oracle contract** requires per-row updated_at==created_at as part of pristine leaves/root, preserves legal distinct creation timestamps, and treats any timestamp mutation as visible batch state. **01 / Required tests** adds zero-ack one-leaf timestamp-only and immutable-root controls through recover_and_verify with specific diagnostics; **00 / Acceptance** includes them.

## Astra F2 — Accepted — Valid journal evidence is mandatory

Verification: `crates/snapstore-crash/src/harness.rs:391–396` treats all open failures as empty, stops at read errors and uses lines() (which yields final unterminated data); `:397–403` accepts any three fields. `crates/snapstore-crash/src/main.rs:179–181` exits only on the failure sum, and `.github/workflows/nightly.yaml:34` relies on exit status. A ready/empty or parseable-tail-only journal could otherwise be green.

Changed: **01 / Oracle contract** defines one newline-framed fallible strict batch reader/shared valid BatchAck parser (marker, timestamp, step), while retaining the legacy reader for non-batch replay; final fragment is ignored, I/O errors preserved, no-ready missing-journal setup allowed. Ready fixtures require >=1 valid ack. **02 / Parent lifecycle, Tests** counts a ready zero/missing/unreadable-ack journal as typed lifecycle failure before recovery/success counters, aborting continuous runs. Positive torn-tail and negative ready-zero-ack controls cover the rule.

## Astra F3 — Accepted — Parent death and panic-safe tests

Verification: finite loop `crates/snapstore-crash/src/child.rs:557` currently self-terminates; the proposed continuous writer has no natural exit. Parent cleanup at `crates/snapstore-crash/src/harness.rs:310–315` cannot survive parent SIGKILL, and synchronous records (`crates/snapstore-crash/src/child.rs:71–74`) would continue indefinitely without a child-side bound.

Changed: **02 / Child lifetime, Tests** implements the expected-parent prctl/recheck protocol, watchdog, immediate direct-child guard, and bounded supervisor-death/mismatch controls. This folds the compatible parts of Fable F9 without introducing a pipe/platform framework or new product code.

## Astra F4 — Accepted — Observable readiness/exit ordering

Verification: `crates/snapstore-crash/src/harness.rs:245–250` currently sleeps immediately after spawn; moving the same RNG call does not alone prove the timer's reference point. `:310–315` records no status, and any previously SIGKILLed child can have the intended signal status.

Changed: **02 / Parent lifecycle, Tests** records real transition events through a private test sink, uses synchronized fake ready/exit gates, asserts ReadyObserved→DelayStarted→KillRequested→Waited(SIGKILL), checks try_wait before ready acceptance and immediately before kill, and covers early/pre-kill exits including prior SIGKILL. Direct >=2-ack progress plus ten-cycle recovery remain separate mandatory evidence. The tiny external-signal causation race is acknowledged, not claimed solved by wait status.

## Astra F5 — Accepted — Finite failpoint exits and nonvacuous abort gate

Verification: `crates/snapstore-crash/src/harness.rs:189–196` omits matrix code without the feature, and `:296–297` sets requested-name=panic. The fail 0.5.1 runtime's exact panic text is `failpoint <name> panic`; wrong arguments on the current test executable are independently recorded in local baseline-test-executable.json and follow from `crates/snapstore-crash/src/harness.rs:260–271`. Recovery alone cannot authenticate a valid child invocation.

Changed: **02 / Finite exit contract** permits success, observed harness kill, or exit101 plus exact requested panic text; unrelated errors fail with stderr and still recover. Matrix-hit coverage is not redesigned. **02 / Gates** runs readiness tests with failpoints and demands one spawn/failure and zero matrix attempts in that build, as well as feature-off tests.

## Astra F6 — Accepted — Replay effective build/failpoint and full-stack delay

Verification: `crates/snapstore-crash/src/main.rs:77–80` accepts --failpoint independent of compile feature, while `crates/snapstore-crash/src/child.rs:102–104` arms only with failpoints enabled. Adding --features on replay can change behavior. Full-stack seeds directly from cycle_seed (`crates/snapstore-crash/src/fullstack.rs:280`) and draws 10..500 (`:45–46,305–307`), unlike harness XOR/2..250 (`crates/snapstore-crash/src/harness.rs:248–249`). Arbitrary failpoint strings are clap Strings, requiring shell quoting.

Changed: **03 / Selected contract, Tests** preserves original feature configuration (including explicit failpoint in feature-off), captures inherited FAILPOINTS, cfg-gates matrix-only items, separates argument vectors from POSIX-safe rendering, tests string quoting and actual Cli parsing in both builds, pins literal baseline vectors and keeps full-stack's own formula. Lifecycle and workload-only hints share the formatter.

## Astra F7 — Accepted — Observe GC-owned invalidation

Verification: compaction uses cached read_record at `crates/snapstore-store/src/gc.rs:297`; normal finalize invalidates and deletes at `:399–401`, and `crates/snapstore-pagestore/src/read_cache.rs:113–124` would otherwise retain the unlinked inode. Extra callback eviction would hide the regression. Saved PageLoc reaches real ENOENT retry at `crates/snapstore-pagestore/src/ingest.rs:603–629`; the proposed seam remains sufficient.

Changed: **04 / Deterministic exerciser** removes callback invalidation, checks both NotFound shapes before the seam and byte-compares replacement results. **04 / Coverage, isolated control** uses enabled delta==verified probes in the isolated process, disabled zero, and >= in parallel tests. No store forwarder or production read-body edit.

## Astra F8 — Accepted — Comparable CI cost baseline

Verification: `crates/snapstore-crash/src/main.rs:11–15` duplicates module tests, `crates/snapstore-crash/src/child.rs:104` holds the fail scenario guard, and `.github/workflows/ci.yaml:46,52` runs both configurations. Existing `research/experiments.md` has individual/smoke timings but no complete comparable before CI-test samples; the 1.52-second integration result used the wrong child.

Changed: **05 / Timing** gives exact warm before/after CI and lib/bin commands, separate --no-run build measurements, same-filesystem/toolchain requirements and a 20-cycle ready/killed/post-ready/elapsed sample. **01 / Required tests** prescribes fully closed cached pristine fixtures and independent copies while preserving the real red/crash workloads. >60-second added warm cost remains an investigation gate, not a reason to reduce counts.

## Astra F9 — Accepted — Actual deep branch and evidence consumer

Verification: `crates/snapstore-server/tests/gc_properties.rs:143–151` only enters the retained assertion at cases>=1000; 64/500-case suites cannot prove that call site invokes the helper. It currently logs a pre-exercise GC_READ_RETRIES line at `:136`, while `scripts/m7-evidence.sh:64` selects the first matching line.

Changed: **04 / Coverage** always exercises the actual deep branch, strengthens its local attribution and emits only completed-exercise lines with the consumer token. **05 / Small nightly gates** requires one seeded exact 1000-case property invocation per final implementation and a local-probe/positive-delta log; 64-case iteration and hosted four×2500 counts remain. No evidence-script/product change is necessary.
