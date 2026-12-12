# Focused follow-up review: remaining material findings

Three material findings remain. Each is a contract gap an executor would otherwise have to resolve by guessing. Coverage is summarized at the end.

## Finding 1: The setup-state controls depend on package 02 but are gated in package 01, and the gate filter misses them

**Evidence.**
- **01, "Oracle contract":** the complete-fixture rule applies "readiness file present once package 02 lands."
- **01, "Required tests":** this same package lists "Proposed setup-state controls: a ready-marked complete fixture missing one leaf fails …; a no-ready partial-create fixture … passes."
- **02:** this is where the readiness file is introduced. Name: `child.ready`. Publish point: after the warm-up.
- **The two controls have no names.** Package 01's gate (`cargo test -p snapstore-crash --lib sqlite_batch`) only selects them if their names happen to contain `sqlite_batch`.

So package 01 either:
- tests behavior that does not exist yet, or
- silently skips the controls that protect failpoint setup-kill legality.

The latter is exactly the regression these controls guard against: a verifier that rejects legal partial setup in failpoint cycles.

**Correction.**
- **01:** Define a `pub(crate) const READY_FILE: &str = "child.ready"` in child.rs as part of package 01. The verifier's "complete setup" predicate is "`scratch/READY_FILE` exists". Nothing in 01 creates the file except the test fixture.
- Name the two tests:
  - `sqlite_batch_ready_fixture_missing_leaf_is_detected`, which requires a specific diagnostic prefix such as `SQLite fixture incomplete`, so it cannot pass through the cohort/atomicity paths.
  - `sqlite_batch_unready_partial_setup_passes`.
- Keep both in 01's gate.
- **02:** State that the child writes exactly `READY_FILE`. Add an assertion in `sqlite_batch_continuous_child_progresses` that this path exists before the kill.
- **00 acceptance A:** Mention both controls.

## Finding 2: The first-lifecycle-error abort test cannot be built under the stated constraints

**Evidence.**
- **02, readiness unit tests:** "first continuous-SQLite lifecycle error aborts the run after one attempted cycle and one bounded wait (use an injected short timeout)".
- **02 also forbids** "a process-global executable override or … a public child-path field solely for tests".
- **The production path hard-codes both values.** `run_cycles` uses `current_exe()` and a 30-second bound.
- **In `--lib` unit tests, `current_exe()` is the libtest binary.** The baseline probe already showed it exits 101 with `Unrecognized option: 'dir'`.
- **`wait_for_ready`'s injected deadline/handle only covers the single wait.** It does not cover the `run_cycles` loop, where the abort decision lives.

As written, the abort test has two options, both bad:
- It accidentally passes through the libtest-binary early exit, which proves nothing about timeout abort.
- It cannot be written at all.

The DONE/exit contract for an aborted run is also unspecified.

**Correction.**
- **02, "Parent lifecycle":** Factor the cycle loop into a private `fn run_cycles_with(opts: &RunOptions, launcher: &ChildLauncher) -> Summary`.
  - `ChildLauncher { program: PathBuf, ready_timeout: Duration }` is private.
  - Public `run_cycles` passes `current_exe()` and 30 s.
  - Unit tests pass a temporary shell script, such as one that sleeps without creating the ready file, plus a ~200 ms timeout.
- Specify the abort outcome: `total_cycles == 1`, `invariant_failures == 1` (counted with the `child lifecycle:` prefix), no further spawns, and the child reaped.
- Assert that only one spawn happened, for example with a script that appends to a counter file.
- Name the test `readiness_lifecycle_error_aborts_continuous_run` so the `readiness` gate filter selects it.
- **00 C and 05 done:** State that an aborted run exits nonzero through the existing `failed > 0` path. Matrix passes are not run after a continuous-SQLite abort.

## Finding 3: The isolated GC control must not route through the reader-spawning tape path, and its one-test check is not enforced

**Evidence.**
- **gc_model/mod.rs:980–1008** spawns a byte-verifying reader thread whenever `entries` is non-empty. Lines 1040–1045 then run `run_gc_cycle` and join it.
- **04 step 6 says only** "Run one aggressive GC cycle".
- **04 says elsewhere** "Do not leave a thread::spawn … in the deterministic exerciser".

If the implementer drives the GC through the existing `TapeExec` GC-op method, the disabled run in `gc_r2_retry` has a racing reader. That reader can organically bump `GC_READ_RETRIES`, which makes `r2_retry_hook_disabled_has_zero_retries` flaky. This is the exact nondeterminism D is meant to remove.

Separately, the 04/05 gate `cargo test … --test gc_r2_retry … -- --list` only prints the test list. Nothing fails if a second test, for example one added to `gc_model`, lands in the target and breaks counter attribution.

**Correction.**
- **04 step 6:** "Call `run_gc_cycle(&ex.store, &ex.meta, &aggressive_opts(), &hooks)` directly on the calling thread. Do not use the TapeExec GC-op/interleaving path at mod.rs:980–1052, which spawns a concurrent reader."
- **04 isolation paragraph:** Add a checked assertion that the target contains exactly one test:
  ```sh
  test "$(cargo test -p snapstore-server --test gc_r2_retry --features snapstore-server/gc-test-hooks -- --list --format terse 2>/dev/null | grep -c ': test$')" = 1
  ```
  Replace the bare `--list` line in 04's gate list with this. Add the same check to 05's small nightly-equivalent gates.
- **04 disabled-mode requirements:** Add "no thread spawned by the exerciser". Implement this by construction: the exerciser holds no `JoinHandle`, and the shape is reviewed in the diff.

## Coverage and why nothing else is flagged

- **(1) Timestamp oracle.** The per-ack selection covers all batch-exp rows, including root. The exact-set {1..256} check and marker check run before uniformity, with distinct prefixes. The negative controls are each forced onto the intended diagnostic:
  - marker corruption: 256 selected / 255 matching;
  - uniform wrong marker: only the per-ack check can reject it;
  - root in the timestamp group: selected = 257, before the root-unchanged check;
  - 128-row partial with the earlier acks removed;
  - zero-ack 128-row tear: uniformity check only.

  `update_nodes` returning a single stamp, and the no-crash red proof on `--lib`, are coherent with the cited sources.
- **(2) Lifecycle.**
  - Journal flush-before-ready is settled by child.rs:71–74.
  - The real binary via `CARGO_BIN_EXE` is sound. The child is spawned with `--until-killed` and checked for ≥2 acks plus SIGKILL status.
  - Single `Child` ownership is sound: std caches the reaped status, so there is no PID reuse.
  - The ten-of-ten killed-after-ack result is guaranteed by the warm-up.
  - The only gap is the injection seam in Finding 2.
- **(3) Repro.**
  - Master-seed prefix replay with the `RandomPrefix`/`MatrixPrefix` extents matches the draw order at harness.rs:162–196.
  - The `--ops-per-cycle` and non-exclusive `--failpoint` handling match main.rs:61–156 and the pristine help output.
  - The `pub(crate)` formatter is reachable from main.rs tests because main.rs compiles the modules.
  - `Cli::try_parse_from` exercises the real parser.
- **(4) GC.**
  - `pages()` is public (store/lib.rs:387).
  - BeforeFinalize fires before the gate (gc.rs:334/341). At that point the index still points into the old pack, because repointing happens later in `finalize_and_unlink`.
  - `pack_entries`' shard guards are call-local (index.rs:98–109).
  - AfterUnlink fires after invalidate/delete (gc.rs:396–401).
  - A stale `PageLoc` with `NotFound` deterministically enters the counter/re-probe branch (ingest.rs:603–631).
  - The feature-gated seam is a pure delegation.
  - The only gap is the isolation detail in Finding 3.

Cross-document traces are consistent apart from the 00/05 edits noted in the corrections above.
