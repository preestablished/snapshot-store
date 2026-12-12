The nightly failures are false atomicity reports plus a kill clock that starts before the batch exists. Fix both in the harness, and force the GC retry path through the real `NotFound` arm with a feature-gated stale read.

## Central idea

Keep product `MetaDb::update_nodes` and pack GC as they are. Make the sqlite-batch checker judge only the rows whose `updated_at` equals a journaled batch stamp, start the seeded kill delay only after that scenario signals setup-complete, and enter `read_sealed_with_retry` on purpose after a normal repoint-then-unlink.

The untouched root stays in the table. It is how the old checker still fails `256/257` on an unmodified tree, and how the new checker shows it is no longer counting every row in `batch-exp`.

## Ownership and state

- **Child process** owns setup, the ready file, and the batch loop. It already journals only after `update_nodes` returns `Ok`.
- **Parent (`run_one_cycle`)** owns the kill clock, reaping, and `recover_and_verify`. The delay draw stays `StdRng::seed_from_u64(cycle_seed ^ 0xdeadbeef)` then `gen_range(2..250)`. For `SqliteBatch` only, that draw happens after ready, not after `spawn`.
- **Journal** remains the oracle. New keys are `marker@updated_at@count`. The parser and the writer change together. A two-field key would make `splitn(2, '@')` swallow `@count` and skip the check.
- **`GC_READ_RETRIES`** stays a process-wide atomic bumped only inside the existing `NotFound` arm. Tests treat a byte-matched stale read as the proof. A raw `delta == 0` assert in the parallel `gc_properties` process is not the proof.

`Scenario::Default` and the failpoint matrix keep today’s spawn-relative 2..250 ms clock. `FullStack` never uses `spawn_child`. Applying the ready wait to the 1000-cycle default loop would move crashes out of setup and add a wait the nightly budget does not need.

## Batch checker

Extract the loop at `harness.rs` ~672–720 into `check_sqlite_batch_atomicity`.

For each `batch_update` key:

1. Parse `marker`, `updated_at`, and `count`. Malformed keys are skipped, as today.
2. Load `batch-exp` rows. If `QueryFilter::limit` is `None` and the query builder treats that as unlimited, use `None`. If a limit is required, use 1024 and **fail closed** when `rows.len()` equals the limit.
3. `touched` = rows with `updated_at ==` the journaled counter.
4. Empty `touched` is success: a later batch of the same nodes replaced the stamp, or the acknowledged write rolled back. This deliberately does not detect the out-of-scope actor bug that can ack `Ok` when `COMMIT` fails.
5. Non-empty `touched` must all have `attrs == marker.to_le_bytes()`, and `touched.len() == count`.

`update_nodes_impl` stamps one logical counter on every row of one command, then the actor increments. Surviving stamps are either absent or complete. A later full batch clears the previous stamp. A partial stamp (some of those rows still on an older counter) fails the count. A mixed marker on one stamp fails the attrs check. That is the tear the old `with_marker > 0 && with_marker < total` check was trying to catch, without counting the root or the never-updated leaf.

## Workload

In `run_sqlite_batch`, keep creating root `NodeId(0)` and leaves `1..=256`. Build the batch from the leaves that `create_node` accepted. Do not use `node_ids.iter().take(256)`, which pulls in the root and drops leaf 256. Journal `updates.len()`, not a hard-coded 256. Skip the update when there are no leaves. Ignore a root create failure, matching today.

Exclude the root because the `take(256)` set is an off-by-one, not a policy that root attrs belong in the atomic batch. The root remains the row outside the stamp. The complete-run test asserts all three: `recover_and_verify` is `Ok`, the experiment has 257 rows, and root `attrs` is `None`. A bogus fix that batches every row, or that deletes the extra row so the old denominator becomes 256/256, fails that assertion.

## No-crash repro and negative controls

These are `#[cfg(test)]` tests in `harness.rs`. They call public `child::run_child` and private `recover_and_verify`. No new library export. `verify_scratch_for_test` is not added.

`sqlite_batch_complete_run_is_atomic`: temp scratch, `Scenario::SqliteBatch`, `ops = 1`, no kill, then `recover_and_verify`. On current `origin/main` this fails with `256/257` and `not all-or-nothing`. Implementation runs that test once **before** editing the checker or the workload, and pastes that failure into the commit message. The committed tree is green. A red commit is not left on the branch.

`sqlite_batch_torn_marker_is_rejected`: same complete run, drop `MetaDb`, open `meta/tree.db` with a **dev-dependency** `rusqlite` whose version and features match `snapstore-meta`, set `attrs` to eight zero bytes on one row whose `updated_at` is the journaled stamp, drop the connection, then `recover_and_verify` must `Err`. That is the hand-torn batch: same stamp, subset carrying the marker.

`sqlite_batch_partial_stamp_is_rejected`: set one of those rows’ `updated_at` to 0 and expect the count error.

`sqlite_batch_unknown_updated_at_is_absent_not_torn`: append one journal record whose `updated_at` matches nothing and whose count is 256. `recover_and_verify` stays `Ok`.

`Journal` stays crate-private. If harness tests cannot see it, a `pub(crate)` append on the existing journal type is enough. That is not a public API.

## Ready signal and kill

`signal_ready` writes `scratch/child-ready` after leaf creation and before the batch loop, only in `run_sqlite_batch`. `File::create` plus a write is enough for another process to observe it. Style matches the child: `.expect("child: signal ready")`.

`spawn_child` returns `std::process::Child`. `wait_for_ready` polls every 20 ms up to `SQLITE_BATCH_READY_TIMEOUT` (15 s):

- file exists → `Ok`
- `try_wait` is `Some` → `Err` with the exit status (`exited before ready`)
- deadline → `Err` (`did not signal ready within 15s`)

On that error the parent SIGKILLs and reaps, then still runs `recover_and_verify`, and returns `Err` either way. A missing ready file is a harness failure, not a quiet pass. Fifteen seconds is about 9× the 1.6 s debug setup figure. Worst case if every one of 200 cycles hit the cap is about 50 minutes inside the 120-minute job; a working child returns in well under a second on hosted runners (the 30% reach rate inside a 2..250 ms spawn-relative window implies setup often finishes under ~200 ms there).

Then the parent draws the existing 2..250 ms delay and sleeps. Same range, same seed mix, new epoch. Default cycles do not look for the file.

`crash_binary()`:

1. `current_exe()` when its file name is `snapstore-crash` (or `.exe`). This is the `cargo run` re-exec path nightly already uses.
2. Else `CARGO_BIN_EXE_snapstore-crash` if that path exists.
3. Else walk at most three parents of `current_exe` for that file name (`target/debug/deps/<test>` → `target/debug/snapstore-crash`).

If none exist, `spawn_child` returns a clear error. `cargo test` today re-execs the test runner, so `sqlite_batch_10_cycles` and `randomized_kill_cycles_5` can pass without a store. After this change a wrong binary fails closed: no ready file, or a kill-after-ack test with an empty journal.

## Post-ack evidence

`sqlite_batch_kill_after_first_acked_batch` in `harness.rs` tests: spawn the real binary, `ops = 10_000`, wait for ready, poll `oracle.journal` until a `batch_update` line appears or 30 s elapses, SIGKILL, `recover_and_verify` is `Ok`, parsed batch records are `>= 1` and `< ops`. The large op count keeps the child inside the loop. This is the mid-batch proof. It does not depend on 250 ms being longer than one 256-row `synchronous=FULL` commit.

Confirm `Journal::record` is durable before it returns (the investigation describes `O_SYNC`). If the write is only buffered, sync in that writer before relying on the poll. That writer is harness code.

## Repro lines

One `repro_command(scenario, seed, ops, failpoint: Option<&str>)` used by the invariant `eprintln` and the matrix `eprintln`. One `fullstack_repro_command(seed)` used by the full-stack `eprintln`.

- Invariant and matrix: `cargo run -p snapstore-crash --features failpoints -- run --scenario <name> --cycles 1 --seed <seed> --ops-per-cycle <ops> --matrix-passes 0` plus `--failpoint <name>` when present.
- Names are the existing `FromStr` strings: `default`, `sqlite-batch`, `full-stack`.
- Full-stack already passes `--scenario full-stack` and must keep omitting `--features failpoints` and `--ops-per-cycle`. The helper is what stops a later edit from dropping the scenario flag.

`repro_command_includes_scenario_ops_and_failpoint` asserts those three strings, including `--scenario sqlite-batch` and a matrix line that contains both `--scenario default` and `--failpoint`.

## GC R2

`get_batch` resolves `PageLoc` before open. At normal `AfterUnlink` the index already has the new loc, so a fresh read never enters `read_sealed_with_retry`. `read_record` does not either. Calling the real retry with a captured **old** loc, after the old pack file is gone and the index points elsewhere, is the deterministic path: first open is `NotFound`, the counter increments, `index.get` returns a different loc, the second read returns the bytes.

Add on `PageStore`, next to `read_record`:

```rust
#[cfg(any(test, feature = "gc-test-hooks"))]
pub fn read_sealed_stale_loc(
    &self,
    hash: &PageHash,
    loc: PageLoc,
) -> Result<Option<bytes::Bytes>, StoreError> {
    self.read_sealed_with_retry(0, hash, loc)
}
```

`cfg(test)` alone is invisible to `snapstore-server`. The existing `gc-test-hooks` feature already gates the counter and is forwarded store → pagestore. Feature-off builds do not compile this method and do not change `get_batch`. If `SnapshotStore::pages()` is not visible to the server tests, add a feature-gated forwarder on the store. Confirm that visibility in source before adding it. `read_sealed_with_retry` itself stays unchanged.

Rewrite `exercise_r2_retry` (same signature; callers still pass `3000`). Ignore the race thread. Loop at most 32 aggressive GC cycles on the existing 48-page `CommitFull` fixture, and stop at the first verified stale read:

- On `BeforePackSweep(pack)` and again on `AfterCopy(pack)`, if `pack_entries` still shows this pack, record `(hash, old_loc, bytes)` from `read_record` while `index.get(hash) == old_loc`. Keep the latest such snapshot per pack. **Assumption:** at least one of those points still has old index entries. The fire sites are not in the packet; confirm and capture at the latest point where that equality holds.
- On `AfterUnlink(pack)`, under the normal path (no `Sabotage::UnlinkBeforeRepoint`): the pack file is absent, `index.get(hash) != old_loc`, `verify_ref` on the normal path still succeeds, then `read_sealed_stale_loc(old_loc)` returns those same bytes and `GC_READ_RETRIES` increased. Count that success.

`UnlinkBeforeRepoint` must keep failing `verify_ref` inside its existing `AfterUnlink` callback. This exerciser does not use that sabotage. A stale read in that window would see `new_loc == loc` and return `Err` after incrementing; do not treat that as success.

Both current asserts stay: `r2_retry_path_exercised`, and the `cases >= 1000` fallback inside `prop_gc_safety_r1_completeness_and_read_r2`. They become “the hook read matched bytes and the real counter moved,” not “a reader thread won a race.” If 32 cycles never unlink a captured pack, fail with that setup fact. That is a fixture bug, not a cue to put the race back.

**Negative proof,** in `snapstore-pagestore` under `cfg(test)`, where the server suite is a different process: a present pack’s normal `get_batch` leaves `GC_READ_RETRIES` unchanged across that call; a deleted pack whose index loc was **not** repointed goes through the `NotFound` arm, increments, and returns the existing same-loc `Err`. The success-path negative (normal read after a true repoint does not retry) sits in the server callback as `verify_ref` succeeding while the old file is already gone, immediately before the stale call. Do not add a parallel-suite `delta == 0` test. The sabotage test and the property run share this atomic; a zero window raced against them will flake. Local gate for the pagestore test is `--test-threads=1 --exact`.

## Files and commit boundaries

No `nightly.yaml` / `ci.yaml` edits. Same commands, non-vacuous behavior. No `lib.rs` exports. No `Summary` field.

**Commit 1 — `snapstore-crash` only.** `child.rs`, `harness.rs`, `tests` inside `harness.rs`, `Cargo.toml` dev-dep. Message body contains the pre-fix `256/257` output.

**Commit 2 — GC hook.** `crates/snapstore-pagestore/src/ingest.rs` and `crates/snapstore-server/tests/gc_model/mod.rs` (asserts in `gc_properties.rs` only if a call site must change). Land together so nightly does not keep the racy exerciser between commits.

Author commits as `git -c user.name="Matt Spurlin" -c user.email=mattsp1290@gmail.com`. Do not change git config. Do not push.

## Timing (estimates from the packet, not new measurements)

Hosted runners already reach the batch inside a 2..250 ms spawn-relative delay about 30% of the time, so setup there is often under ~200 ms. The 1.6 s figure is debug time-to-first-ack on a slow fsync host and includes setup.

- `sqlite_batch_10_cycles` on ubuntu: on the order of 10 × (setup + mean ~126 ms delay + recover), roughly several seconds to ~15 s, run twice in CI (workspace tests and `--features failpoints`). It is slower than the vacuous test and still small next to crash-smoke.
- Nightly sqlite-batch, 200 cycles, delay still 2..250 after ready: on the order of a few minutes on ubuntu, far under the 120-minute job. Default 1000 + 450 matrix stays on the documented ~6 minute path because it does not wait for ready.
- Local debug, 200 cycles at ~1.6 s setup: ~5+ minutes. Local verification uses 5 cycles, not 200.
- GC exerciser: a handful of aggressive cycles instead of 3000 racy ones.

## Failure and compatibility

Ready timeout and early exit count as invariant failures and still attempt recovery. Kill after a fully finished child remains a valid consistent store; the post-ack test uses a huge op count so it is not that case. Seed reproducibility is the delay integer, not the wall-clock position inside a batch. Host speed still moves where 2..250 ms lands; the journal-poll test is what proves a post-ack kill.

No on-disk migration. Release binaries do not enable `gc-test-hooks` or `failpoints`. Rollback is reverting these two commits. Nightly returns to the current red sqlite-batch and flaky R2 asserts. Production meta, store, and pagestore paths stay byte-for-byte aside from the feature-gated method, which is absent when the feature is off.

`../control-plane` at `ca9ee9048d7fca8eec5fe512011b011128e2b0c3` must sit beside the repo before any `cargo` command. It is not in this workspace. `CARGO_TARGET_DIR` stays outside the repo. `PATH` includes `~/.cargo/bin`.

## Gates

Pre-fix, test only, expect failure containing `256/257`:

```text
cargo test -p snapstore-crash --lib sqlite_batch_complete_run_is_atomic -- --nocapture
```

Then the fix, then:

```text
cargo fmt --all -- --check
cargo clippy -p snapstore-crash -p snapstore-store -p snapstore-pagestore -p snapstore-meta --all-targets --features failpoints -- -D warnings
cargo clippy -p snapstore-server --tests --features snapstore-server/gc-test-hooks -- -D warnings
cargo test -p snapstore-crash --lib sqlite_batch_ -- --test-threads=1
cargo test -p snapstore-crash --features failpoints --test harness
cargo test -p snapstore-pagestore --features gc-test-hooks --lib stale_loc -- --test-threads=1 --exact
cargo test -p snapstore-server --test gc_properties --features snapstore-server/gc-test-hooks -- --test-threads=1 r2_retry
GC_PROP_CASES=20 cargo test -p snapstore-server --test gc_properties --features snapstore-server/gc-test-hooks -- --test-threads=1 prop_gc_safety_r1
cargo run -p snapstore-crash --features failpoints -- run --cycles 5 --seed 1 --matrix-passes 1
cargo run -p snapstore-crash --features failpoints -- run --scenario sqlite-batch --cycles 5 --seed 1 --matrix-passes 0
```

`GC_PROP_CASES=2500` stays the nightly shard, not the local gate. Acceptance: complete-run passes and still sees 257 rows with root `attrs == None`; torn-marker and partial-stamp tests fail the checker; unknown `updated_at` passes; kill-after-ack sees at least one journaled batch and a clean recover; every non-fullstack repro contains `--scenario`; full-stack repro still contains `--scenario full-stack`; `r2_retry_path_exercised` passes because a stale read matched bytes; plain `get_batch` on a live pack does not bump the counter in the pagestore test; `negative_proof_unlink_before_repoint` still detects the torn window.

## Tradeoff, rejected alternative, uncertainty

**Tradeoff.** `updated_at` plus journaled count is stricter than “drop the root from the denominator,” and it needs the journal format and the parser to ship together. In exchange the untouched root can stay, superseded and rolled-back batches stay legal, and both tear shapes fail.

**Rejected.** Exclude the root from the batch and compare the marker count to 256, leaving the checker as it is (`det/crash-batch-fix` style). That removes today’s false `256/257`, and it still needs a membership list the checker must not get wrong. It does not treat “same stamp, mixed attrs” as the tear, and a fix that simply updates all 257 rows would silence the old checker. The 257-row and root-`attrs` assertions exist so that shortcut cannot pass.

Also rejected: widening the race loop or tuning sleeps. `AfterUnlink` plus a normal `get` does not enter the retry arm once the index has been repointed.

**Uncertainty that changes the recommendation.** Duration of one 256-row `update_nodes` on ubuntu-latest after ready is not in the packet. If it is far above 250 ms, seeded nightly kills still almost never see an acked batch (empty journal, checker trivially idle) even though the journal-poll test is green. Then raise only the sqlite-batch range (for example `2..2000`), leave the default range alone, and re-estimate 200 cycles. If `BeforePackSweep` / `AfterCopy` no longer have `pack_entries` for the doomed pack, or one aggressive cycle never unlinks live relocated pages, the hook capture point or the 48-page fixture has to change before any race is reintroduced.
