# Plan review: `nightly-crash-harness-fix`

Read-only review of `00`–`05` plus `research/` against `ad82117`. I ran no builds or tests; every claim below was checked by reading source.

## Cited code that checks out

| Plan claim | Result |
|---|---|
| Batch takes root + leaves 1–255; verifier counts all 257 | Correct: `child.rs:534-568`, `harness.rs:680-717` (512-row limit at `:695`) |
| `updated_at` is one logical value per batch | Correct, and stronger: the counter advances per command and is never reused in-process, even on rollback (`actor.rs:311-313`, `:574-578`), so timestamp groups cannot collide |
| Kill delay is `StdRng(cycle_seed ^ 0xdeadbeef).gen_range(2..250)` from spawn | Correct: `harness.rs:245-250` |
| Integration tests spawn the test executable as the "child" | Correct statically: `harness.rs:260-262`, `:271`; the tests call library `run_cycles` |
| Printed `--seed {cycle_seed}` does not replay the cycle | Correct: `run_cycles` re-derives via `rng.gen()` (`harness.rs:107`, `:136`, `:163`, `:193`). Full-stack names its scenario (`:144`); ordinary and matrix hints do not (`:179-180`, `:204-206`) |
| `FAILPOINTS` has 15 entries; nightly comment says 9 | Correct: `harness.rs:26-43`, `nightly.yaml:16-17` |
| `MetaDbInner::drop` sends Shutdown and joins; `Journal::record` flushes an O_SYNC writer | Correct: `snapstore-meta/src/lib.rs:107-121`, `child.rs:58-74` |
| `BeforeFinalize` fires before the gate; normal `AfterUnlink` fires after gate drop, invalidate and delete | Correct: `gc.rs:334`, `:341`, `:396-401` |
| A stale `PageLoc` after unlink must take the retry arm | Correct: `read_sealed_with_retry` bumps the counter, invalidates, re-probes the index, reads the new location (`ingest.rs:586-631`) |
| `pages()`, `pack_entries`, `invalidate_pack_handle`, `read_record` are public and ungated; feature chain server → store → pagestore exists | Correct: `snapstore-store/src/lib.rs:387`, `ingest.rs:679/686/824`, the three `Cargo.toml` files |
| `do_gc` spawns a racing reader | Correct: `gc_model/mod.rs:986-995` |
| `../control-plane` is absent | Correct; the provisioning steps in `05` are needed |

No cited symbol or line reference was wrong. The findings are gaps, weak criteria and design risks.

## Findings

### F1 — high — Research artifacts would breach the clean-room rule if committed
- **Where:** `05` "Definition of done"; `research/`.
- **Evidence:** `research/request.md:11,13` names the slow-fsync machine, and the same text is embedded in `proposal-packet.md`, `refinement-packet.md`, `refinement-followup-packet.md` and four `prompt.md` copies. The DoD scan (`rg '/h[o]me/|/U[s]ers/|fi[l]e://'`) only looks for home paths and returns nothing, so it passes while the machine name remains. The directory is about 15k lines of raw panel logs; the six existing plans under `.agents/plans/` commit 4–14 files each.
- **Fix:** State the exact commit set: `00`–`05` plus `research/{decision,requirements,experiments,verification-evidence}.md`, with raw packets, prompts, `stdout.jsonl`, metadata and `panel.py` left uncommitted. Add a machine-name pattern to the scan and make a non-empty result a failed gate. Scrub the machine reference from anything kept.

### F2 — high — The "killed after ack" acceptance is true by construction
- **Where:** `02` "Tests and acceptance" (`sqlite_batch_10_cycles`, `sqlite_killed_after_ack=10`).
- **Evidence:** Ready is published only after the warm-up batch is journaled, so every ready cycle has at least one ack before the timer starts. The counter would still read 10/10 if the child parked after ready. The field that measures batch-phase progress, `sqlite_post_ready_acks`, is "reported without a threshold". Scope C asks for evidence the kill can land mid-batch.
- **Fix:** In the 10-cycle test also assert the aggregate `sqlite_post_ready_acks >= 1`. Ten delays from 2–249 ms against the plan's measured 15–30 ms per batch (`research/experiments.md`) make this safe. Record the ten derived delays in the evidence. Keep the SIGKILL-status assertion, and say explicitly that it plus post-ready acks is the mid-batch evidence.

### F3 — medium — Ready-after-warm-up departs from the scope wording without being flagged
- **Where:** `02` "Change surface" paragraphs 2–3; `00` risks.
- **Evidence:** Scope C says ready comes "after the anchor snapshot and node creation". The plan adds an acked batch first and so drops all random kills during the first batch, when the WAL is cold.
- **Fix:** Call this out as a deviation for the operator in `00`. Alternatively signal after setup and rely on the F2 aggregate assertion.

### F4 — medium — Whether finite-mode children write `child.ready` is undefined
- **Where:** `01` "Oracle contract" last paragraph; `02` "Change surface"; timing table.
- **Evidence:** `02` says to create it "only after … the first successful batch journal flush" and that `ops=0` "need not publish". It never says whether finite `ops>0` runs publish (the no-crash test and SQLite failpoint cycles). `01` says "Thread `Scenario` into the private verifier if needed". The fixture-complete check therefore applies to an unspecified set of real runs.
- **Fix:** Pick one rule. I recommend that every `SqliteBatch` child, finite or continuous, publishes after setup plus the first acked batch. Also state that the verifier keys on the ready file and `batch-exp` rows, not on `Scenario`, so `recover_and_verify(scratch, cycle_seed)` keeps its signature. Add a line to `sqlite_batch_no_crash_repro` asserting the file exists after the fix.

### F5 — medium — New "nonzero default exit is a failure" rule is unmeasured on a green loop
- **Where:** `02` "Parent lifecycle" last paragraph; "Reporting".
- **Evidence:** Exit status is discarded today (`harness.rs:310-316`). The plan makes an unexpected nonzero exit count toward `invariant_failures` on the 1000-cycle default loop, which currently passes. It does not say whether recovery still runs for that cycle.
- **Fix:** Before making it fatal, require a local 1000-cycle default run showing zero such exits. Otherwise ship it as a report-only counter. Either way, state that recovery and verification still run.

### F6 — medium — Script-based fake launcher can flake with ETXTBSY; reap proof unspecified
- **Where:** `02` `readiness_*` tests and `readiness_lifecycle_error_aborts_continuous_run`.
- **Evidence:** The tests write a temporary executable script and exec it while sibling test threads are forking. A fork that inherits the still-open write descriptor makes the exec fail with "Text file busy". These unit tests run in both the lib and bin test binaries (`lib.rs:9-13` and `main.rs:11-15` each declare the modules). "Tracked process reaped" has no stated mechanism, and `exec sleep` has no duration.
- **Fix:** Give the private `ChildLauncher` a `prefix_args` field and launch `/bin/sh -c '<inline script>' sh …`, so no executable file is written. Have the script record `$$`, then assert `kill(pid, 0)` returns `ESRCH` after return. Use a finite `sleep 30`. Mark the tests `#[cfg(unix)]`.

### F7 — medium — Per-package gates miss the feature-off clippy that CI runs
- **Where:** `02` and `03` "Gates"; `03` `ReplayExtent::MatrixPrefix`.
- **Evidence:** The matrix loop is `#[cfg(feature = "failpoints")]` (`harness.rs:189`), so a variant built only there is dead code in the default build. CI runs `cargo clippy --workspace --all-targets -- -D warnings` (`ci.yaml:42`). The existing `#[allow(dead_code)]` on `FAILPOINTS` (`harness.rs:25`) exists for this reason. Gates in `02` and `03` run clippy only with `--features failpoints`; the failure surfaces in `05` after three commits.
- **Fix:** Add `cargo clippy -p snapstore-crash --all-targets -- -D warnings` to the gates in `02` and `03`. Prescribe `#[cfg(feature = "failpoints")]` or a scoped allow for matrix-only items.

### F8 — medium — Oracle fixture cost and construction are unspecified
- **Where:** `01` "Required tests"; `05` "Timing and evidence".
- **Evidence:** Nine fixture tests each need 257 fsync'd creates, about 1.0–1.6 s by the plan's own numbers. They compile into four test binaries: lib and bin, each under `cargo test --workspace` and `--features failpoints` (`ci.yaml:46`, `:52`). Under `failpoints`, in-process `run_child` holds `FailScenario`'s global mutex (`child.rs:104`; fail 0.5.1 `lib.rs:559`), so those tests serialize. `sqlite_batch_unready_partial_setup_passes` needs a partial setup that `run_child` cannot produce.
- **Fix:** Extract a `pub(crate)` setup helper in `child.rs` that takes a leaf count, used by `run_sqlite_batch` and the tests. Build one complete fixture per process in a `OnceLock<TempDir>` and copy it per test. Add a measured line for `cargo test -p snapstore-crash --lib --bins` in both feature configurations.

### F9 — medium — Continuous child has no self-termination
- **Where:** `02` "Change surface"; `00` risks ("must be killed/reaped on every path").
- **Evidence:** The parent's guard cannot run if the parent is SIGKILLed or the job is cancelled. `--until-killed` then fsync-loops until the runner dies, or indefinitely on a developer machine.
- **Fix:** In continuous mode call `nix::sys::prctl::set_pdeathsig(SIGKILL)` at start. It exists in nix 0.29 under the `process` feature, which is already enabled, and needs no unsafe code. Add a hard wall-clock cap that exits nonzero (for example 120 s). Add one assertion for the cap or the death signal.

### F10 — medium — Retained counter asserts can pass on another test's bump
- **Where:** `04` "Coverage asserts and counter attribution".
- **Evidence:** `GC_READ_RETRIES` increments before the index re-check (`ingest.rs:608-609`). The in-window read in `negative_proof_unlink_before_repoint` therefore bumps it in the same `gc_properties` process, as do organic races. The plan adds local probe evidence but leaves both asserts as bare `> 0`.
- **Fix:** Keep both assert messages but assert `helper_delta >= local_probes && local_probes >= 1`. State the expected probe count for the fixture: 48 pages at about 16 per pack gives 3 old packs, one probe each.

### F11 — low — "NotFound" precondition shape and ordering are loose
- **Where:** `04` "Deterministic exerciser" step 3; pagestore seam tests.
- **Evidence:** `read_record` goes through the handle cache (`ingest.rs:824-831`). A cached handle reads the unlinked inode successfully, so the precondition only holds after invalidation. ENOENT arrives as `StoreError::Io` or `StoreError::Pack(PackError::Io)` (`ingest.rs:597-606`); there is no `NotFound` variant.
- **Fix:** Fix the order as invalidate, then `read_record`, then the seam. Match both error shapes with `kind() == NotFound`. Specify the unit tests' setup using `delete_pack` and `remove_if_in_pack`.

### F12 — low — Prefix-replay repro cost is not surfaced
- **Where:** `03` "Selected contract".
- **Evidence:** A matrix failure in pass *p* reruns all original random cycles plus (*p*+1)×15 cases. For nightly that is 1000 cycles to reach one failpoint case. Which hint a lifecycle failure prints is also unspecified.
- **Fix:** Keep prefix replay as the exact command. Also print a workload-only line (`snapstore-crash child --dir <tmp> --seed <cycle_seed> --ops N --scenario S`, with `FAILPOINTS=` where relevant), labelled as not performing kill and recovery. Lifecycle errors should use the same formatter.

### F13 — low — Delay-reproducibility test is vague
- **Where:** `02` "Tests" ("checks the same delay value before/after polling").
- **Fix:** Extract `fn kill_delay_ms(cycle_seed: u64) -> u64` and use it at the one call site. Pin two or three values captured from unmodified `ad82117` in the same red-proof step as package `01`.

### F14 — low — A lost acked batch still passes (optional)
- **Where:** `01` "Oracle contract" step 2; `00` risks.
- **Evidence:** An empty timestamp group is accepted for the newest ack too, so a wholly lost acked batch passes. This matches the scope wording and the plan disclaims it.
- **Fix (optional, operator call):** When any ack exists, require the uniform cohort `updated_at` to be at least the largest acked timestamp. If it could trip the out-of-scope COMMIT-ack bug, leave it out and say why.

### F15 — low — Push and commit authority for the implementer is ambiguous
- **Where:** `00` non-goals; `05` first paragraph and "Work order".
- **Evidence:** `CLAUDE.md` says work is not complete until `git push` succeeds. The plan says "the operator opens the PR" and that the later session "follows its own authorized publication workflow".
- **Fix:** One explicit sentence: either the implementation session commits and pushes the feature branch without opening a PR, or it commits locally only.

## Verdict

**Executable after a fold; no blockers.** The design is sound and its code claims are accurate. The stale-location seam does force the real retry arm, the timestamp-plus-cohort oracle does catch torn batches (acked, unacked and marker-only), and the product-code change is limited to one `cfg`-gated pagestore method.

Fix before implementation:
- **F1** — research artifacts would breach clean-room and the DoD scan misses it.
- **F2/F3** — the mid-batch evidence is tautological as written, and the warm-up deviation should be flagged.
- **F4** — an implementer has to guess the finite-mode ready-file rule.
- **F5** — a new failure class on a loop that passes today.
- **F6–F9** — flake, lint, cost and orphan risks that would otherwise surface late.

F10–F15 are tightening.
