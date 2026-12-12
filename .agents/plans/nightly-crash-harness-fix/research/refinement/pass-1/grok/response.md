The selected architecture holds. It meets A–D without a product-path change. Three plan gaps will make a literal implementation either fail its own acceptance tests or prove a weaker oracle than the one the plan names.

## Requirement map

| Requirement | Plan location | Observable acceptance |
|---|---|---|
| A. Timestamp-scoped batch oracle, empty group allowed, torn batch rejected, root-membership decision, red-then-green no-crash proof | `01-batch-oracle.md`; red-run order in `05` | On ad82117 plus only `harness::tests::sqlite_batch_no_crash_repro`, `--lib` fails with `256/257 nodes updated`. After the fix, the same test passes: seed 77777, 3 `batch_update` lines, 257 rows, root 0 `attrs=None` and `visit_count=0`, leaves 1–256 uniform. Marker corruption, 128-leaf membership, and unjournaled nonuniform leaves fail inside `recover_and_verify` with a batch diagnostic. `sqlite_batch_superseded_ack_passes` and the ops=0 fixture pass. |
| B. Scenario name on invariant, matrix, and full-stack repros, plus a unit test | `03-reproduction-commands.md` | One formatter serves all three `eprintln` sites. Tests cover `default`, `sqlite-batch`, and `full-stack`, master seed, `--cycles k+1` / `--matrix-passes p+1`, ops, and an already-armed failpoint. A prefix test reaches the same derived cycle seed and the same `cycle_seed ^ 0xdeadbeef` delay in `2..250`. Emitted argv parses with the existing CLI. |
| C. Ready signal, bounded wait, seeded delay, scenario policy, CI cost, kill after ≥1 ack | `02-child-lifecycle.md` timing table; cost in `05` | SQLite with no failpoint: continuous child, `child.ready` after checked setup and one flushed warm-up, then the existing delay. Default, every explicit failpoint/matrix cycle, and full-stack keep today’s timers. `sqlite_batch_10_cycles` on `CARGO_BIN_EXE_snapstore-crash` reports `sqlite_ready_cycles=10` and `sqlite_killed_after_ack=10` with SIGKILL status. Delay unit test is stable across polling. Ten SQLite cycles stay in the 12–20s band; 25-cycle smoke stays near the measured 6.2s; nightly keeps 200 / 1000 / 750 and the 120-minute budget. |
| D. Deterministic R2 via GcHooks, both asserts kept, cheap negative proof | `04-deterministic-gc-retry.md`; workflow commands in `05` | `r2_retry_path_exercised` and the `cases >= 1000` branch keep `GC_READ_RETRIES > 0` and the current messages, and require a local byte-matched stale probe. `deep_r2_coverage_is_deterministic` covers that helper without 1000 tapes. `gc_r2_retry` shows disabled delta 0 and probes 0, then enabled probes >0 and delta >0. `negative_proof_unlink_before_repoint` stays. Five fresh enabled processes pass. |
| Test-only; no product behavior change; `0vhg` / `mlnm` untouched | `00`, `04` | Release builds have no new method. The only new product symbol is `#[cfg(any(test, feature = "gc-test-hooks"))]` and calls existing `read_sealed_with_retry`. Feature-off `cargo build --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` pass. |
| Gates, external target, control-plane pin `ca9ee9048d7fca8eec5fe512011b011128e2b0c3` | `05` | fmt, both clippy lines, workspace test, failpoints test, `GC_PROP_CASES=500` and `64`, smoke, 10-cycle SQLite, `gc_r2_retry`, sabotage test. `CARGO_TARGET_DIR` outside the repo. |
| Beans, clean-room, commit identity, rollback | `00`, `05` | No `bn` mutations. No home paths or hostnames in committed files. Commits use `git -c user.name=... -c user.email=...` only. Rollback is revert; no migration. |
| Test-first red evidence | `01`, `05` | Transcript of the `256/257` failure is recorded before the workload or oracle edit. The green tree is what gets committed. |

Root exclusion is the right cohort decision: today’s `.take(256)` updates root plus leaves 1–255, so an all-rows marker ratio stays 256/257 after a correct commit. The batch is leaves 1–256; root 0 stays the unchanged control. Ready-after-one-journaled-batch is the right strengthening of the ready-file example: the 2ms floor can no longer fire before the first durable ack, and the open loop is what makes “≥1 ack” deterministic on a fast host.

## Findings

### 1. Blocking — journal visibility under SIGKILL is unspecified

- **Plan location:** `02-child-lifecycle.md`, readiness publication; ack counting after `Child::wait`.
- **Evidence or gap:** SIGKILL does not run `Drop`. `sqlite_killed_after_ack` counts complete `batch_update` lines after the process is dead. The plan says “journal flush” before `child.ready` and also says no fsync.
- **Implementer failure mode:** `Journal::record` returns while the line sits in a `BufWriter`. Ready is published, the parent waits and kills, the userspace buffer dies with the child, and the counter stays 0. The 10/10 test never passes, or the ack requirement gets weakened to make it pass.
- **Correction:** After the warm-up `record` returns Ok, flush that writer to the OS (`Write::flush`) and require the `Result` before `File::create` of `child.ready`. Do not rely on `Drop` or on `sync_all`. Flush each later record the same way if post-kill ack counts include them. `File` write_all with no userspace buffer already qualifies; a buffered writer qualifies only after `flush`.

### 2. Blocking — parent ops flag is named, ungrounded, and forbidden to add

- **Plan location:** `02` CLI invocation (“existing ops value”); `03` formatter (`--ops-per-cycle`) and “no new CLI / public options field”.
- **Evidence or gap:** Existing printed repros use `--cycles`, `--seed`, `--matrix-passes`, `--scenario`, and `--failpoint` only. Child spawn uses `--ops`. No excerpt shows the parent clap name. Continuous SQLite ignores the finite budget, so package 02 does not need an ops flag for its 10-cycle proof.
- **Implementer failure mode:** The formatter emits `--ops-per-cycle`, clap rejects it, and B’s “runnable command” fails. Or a parent flag is added, which `03` forbids.
- **Correction:** Read the existing `run` parser and paste its real ops flag into both packages. If the parent CLI has no ops override, omit ops from the SQLite CLI test and from repros; nightly already uses the default. Do not add a parent flag. The repro unit test must parse argv with that parser (a tiny `cargo run ... -- --help` / a one-cycle run whose non-zero status is an invariant result, not a usage error).

### 3. Blocking — server tests have no confirmed `&PageStore` path

- **Plan location:** `04` change list (pagestore method + `gc_model` caller). `pack_entries`, `invalidate_pack_handle`, and `read_record` are public on `PageStore`. The exerciser is an external `snapstore-server` integration test. `pages()` is only shown inside the store crate.
- **Implementer failure mode:** The seam compiles in pagestore and the server test cannot call it. The session either stops or adds an unplanned store wrapper outside the allowed files.
- **Correction:** Confirm `ex.store.pages()` type-checks from `crates/snapstore-server/tests`. If it does, write that call path into `04`. If it does not, add one feature-gated forwarder on `SnapshotStore` to the allowed file list. The forwarder only calls `read_sealed_with_retry`. No `get_batch` edit.

### 4. Improvement — exact-set can be deleted and every named A test still passes

- **Plan location:** `01` oracle steps 1–4 and the three negative tests.
- **Evidence or gap:** A 128-leaf later update makes leaf `visit_count` / `updated_at` disagree, so the uniformity rule alone rejects it. Marker corruption makes `attrs` disagree, so uniformity alone rejects that too. The unacked case has no journal line, so only uniformity sees it. None of the listed fixtures fail when the timestamp group is marker-consistent and the leaf cohort is uniform while an extra id (root 0) shares that stamp.
- **Implementer failure mode:** Ship “markers match inside the timestamp group, plus uniformity” and drop the exact id set. `01`’s tests stay green. The hole the plan calls out — a smaller marker-consistent group — is caught only by uniformity, and the root-included group is caught by nothing.
- **Correction:** Add one fixture whose only journaled group contains root 0 plus a fully uniform leaf cohort 1–256, all with that marker. Recovery must fail, and the diagnostic must show selected count 257 (or “id 0 is in the group”). For the 128-leaf case, delete prior `batch_update` lines so the only ack is the synthetic partial group; assert selected 128, marker-matching 128, and a cohort-membership failure. Assert the marker-corruption diagnostic is selected 256 and marker-matching 255. Assert the unacked case has zero `batch_update` lines and a uniformity error.

### 5. Improvement — capture point is not tied to a fire site

- **Plan location:** `04` steps 2–3 (`BeforeFinalize` → `AfterUnlink`).
- **Evidence or gap:** The packet shows `AfterRepoint` then invalidate, delete, `AfterUnlink` (`gc.rs` around 396–401). It does not show `hooks.fire(GcPoint::BeforeFinalize(...))`. At normal `AfterUnlink` the index already has the new loc, so the saved loc has to come from before repoint. The plan fails closed if capture is empty; it does not say which earlier point to use.
- **Implementer failure mode:** The hook sees a new loc or an empty `pack_entries`, the fixture error fires, and the assert is relaxed or a synthetic `PageLoc` is built so the test goes green.
- **Correction:** Cite the `BeforeFinalize` fire and require `captured.pack == victim` while `pack_entries(victim)` still contains that hash. If that fire is after repoint, capture at `AfterCopy` for the same victim pack. Keep the `read_record` → `NotFound` precondition and the byte compare. Do not invent a location.

### 6. Improvement — repro proof can drift from the three call sites

- **Plan location:** `03` formatter and `repro_prefix_preserves_failing_cycle_seed`.
- **Evidence or gap:** Ordinary and matrix hints omit `--scenario` (`harness.rs` 176–183 and 202–206). Full-stack already names the scenario and prints the derived cycle seed (141–145). The matrix loop draws once per `FAILPOINTS` entry after the random prefix; `FAILPOINTS.len()` is 15, so fifty passes are 750. `--failpoint` on the random loop does not, in the excerpt, replace that list.
- **Implementer failure mode:** The unit test calls the formatter directly while one `eprintln` keeps a handwritten command. A duplicated `StdRng` schedule misses an extra master draw. A matrix repro that also passes `--failpoint` skips the matrix if `main.rs` treats that flag as exclusive.
- **Correction:** All three sites print only `repro_command(...)`. Gate with `rg "repro: cargo run" crates/snapstore-crash/src/harness.rs` limited to the formatter. Drive the prefix test through the same `cycle_seed` and `kill_delay_ms` functions the loop uses. Confirm in `main.rs` that an explicit failpoint still runs the `FAILPOINTS` matrix; if it does not, the matrix repro omits `--failpoint`.

### 7. Improvement — lifecycle and CLI conversion gaps

- **Plan location:** `02` parent lifecycle and the `tests/harness.rs` conversion; `05` nightly comment.
- **Evidence or gap:** Integration tests today call `run_cycles` in-process. `current_exe` inside `cargo test` is the test binary (`Unrecognized option: 'dir'`). DONE is described as cycles, invariant, fsck, matrix, and elapsed. Leak totals are not in that list. The workflow comment still says 9 failpoint boundaries.
- **Implementer failure mode:** CLI tests re-check only the fields DONE already prints, and leak assertions disappear. A missing ready file is counted like an invariant failure and the suite spends 200 × 30s inside the 120-minute job. The pid-only `kill_child` path stays and double-waits an already reaped `Child`.
- **Correction:** Inventory every `run_cycles` assertion; any summary field those tests read (including leaked pages) is a DONE field the CLI helper checks. On continuous SQLite, the first readiness timeout or post-ready spontaneous exit aborts the run after one bounded wait. Delete the pid-only kill path. Update the nightly comment to 15 failpoints and 750 matrix cases. Add a library case for “ready file present, one leaf missing → batch failure” and “no ready file, partial creates, no `batch_update` → success” so failpoint setup kills stay legal.

### 8. Improvement — isolated counter process can be poisoned

- **Plan location:** `04` `gc_r2_retry` target; `05` `--test-threads=1` line.
- **Evidence or gap:** `GC_READ_RETRIES` is process-wide. Disabled mode is deterministic only when nothing else in that process calls `read_sealed_with_retry`. `#[path]` inclusion of `gc_model` will also compile any `#[test]` in that module. `read_record` does not bump the counter; `get_batch` after a normal repoint uses the new loc, so a single-threaded disabled fixture should stay at delta 0.
- **Implementer failure mode:** A second test in the same binary increments the counter and the disabled half fails, or the race thread remains as a fallback.
- **Correction:** `cargo test -p snapstore-server --test gc_r2_retry --features snapstore-server/gc-test-hooks -- --list` shows exactly one test. The helper contains no `thread::spawn` and no 3000-cycle loop. Keep the zero-delta assert in that binary only.

### 9. Improvement — red proof needs a durable sink

- **Plan location:** `01` red command; `05` “evidence, not a committed failing checkpoint”.
- **Correction:** Save revision, test-only diff, the exact `--lib` command, exit status, and the `256/257` output for the PR body. Do not commit a red tree or a fixture that embeds a home path.

No architecture change. Parent-owned continuous SQLite children, the fixed 256-leaf oracle, master-seed prefix repros, and a feature-gated stale `read_sealed_with_retry` wrapper are enough to make the nightly suite green and meaningful. Pin the flush, the existing CLI flags, the `&PageStore` path, and the exact-set fixture before implementation.
