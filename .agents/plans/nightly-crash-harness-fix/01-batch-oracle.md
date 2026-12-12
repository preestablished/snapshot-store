# 01 — Batch oracle and deterministic red proof

Goal: remove the false 256/257 failure while preserving an oracle that rejects real partial writes. Prerequisite: pinned baseline and build environment in [05](05-execution-handoff.md). This package changes only the crash tool and its tests.

## Existing evidence and change surface

`child.rs:run_sqlite_batch` creates root 0 plus leaves 1–256, then takes the first 256 IDs including root. `harness.rs:recover_and_verify` compares markers against all 257 experiment rows and ignores the timestamp in `batch_update` journal keys. `MetaDb::update_nodes` returns the same logical `updated_at` stamped on every target. The fixture has no legitimate independent leaf updates or GC deletions.

Change `crates/snapstore-crash/src/child.rs` and `crates/snapstore-crash/src/harness.rs`. Add tests in a proposed private `harness::tests` module in the existing harness.rs file. Do not export the private verifier or add a test-only library entry point. Both lib.rs and main.rs compile these source modules; use `--lib` to isolate the first red proof.

Proposed shared `pub(crate)` constants in child.rs identify `batch-exp`, root 0 and the 256-leaf cohort. Define `pub(crate) const READY_FILE: &str = "child.ready"` in this package too. Only package-01 fixtures create it now; package 02 later teaches the real child to publish it. Keep these constants inside the crash tool. Proposed private `BatchAck { marker: u64, updated_at: u64, step: u64 }` represents a parsed journal acknowledgment. A proposed private `verify_sqlite_batch` helper owns this scenario's fixture and batch checks; `recover_and_verify` calls it so unit tests and actual crashes use the identical recovery path. Keep `recover_and_verify(scratch, cycle_seed)` unchanged: the ready file and presence of `batch-exp` rows/valid batch records identify fixture state; no Scenario parameter is needed.

## Write the red test first

Add only proposed `harness::tests::sqlite_batch_no_crash_repro`. With fixed seed 77777 and three operations, run the existing finite `child::run_child` in-process to completion in a TempDir. Assert there are exactly three complete `batch_update` journal lines. Call the existing private `recover_and_verify` and require success. Do not change the workload, invariant, root membership, verifier visibility or signature before recording the red run.

```sh
run_exact cargo test -p snapstore-crash --lib harness::tests::sqlite_batch_no_crash_repro -- --exact --nocapture
```

Required pre-fix result on ad82117 plus this test only: test failure containing `256/257 nodes updated (not all-or-nothing)`. Save revision, test-only diff, command, exit code and output. A build failure, no matching test or zero acknowledgments is not the required red proof. The planning SQL probe does not satisfy this gate. Then implement the fix and rerun the same test green. In package 02 extend this test to require READY_FILE for its finite three-batch run. Before any baseline workload/delay change, also capture literal `(master_seed, cycle_index, cycle_seed, delay_ms)` vectors for all ten cycles at master seed 77777 plus at least one at master seed 42 from the unmodified rand 0.8 schedule (master seeds 42 and 77777) in `research/verification-evidence.md`; use a disposable Rust probe linked to the baseline lockfile. Do not generate expected values from the new helper under test.

## Workload membership

Exclude the root from batches. Root 0 anchors the tree; leaves 1–256 form the exact 256-row mutation cohort, and the root becomes a useful unchanged control. Build the vector from those leaves, remove `.take(256)`, and check every root/leaf create result. A setup error must terminate the child with context rather than silently shrinking the cohort. In the batch scenario, check `update_nodes` and journal-record errors too; an unsuccessful operation must not silently create a meaningless success run.

Keep marker RNG generation and journal format `batch_update\t<marker>@<updated_at>\t<step>` unchanged. No stored schema, product transaction or logical-counter change is needed. This package does not add metadata durability/rollback tests or alter COMMIT failure semantics.

## Oracle contract

Verified lifetime precheck: child::run_child returns normally after the finite scenario, and MetaDbInner::drop sends Shutdown then joins the actor (crates/snapstore-meta/src/lib.rs:107–121). No private returning wrapper is needed. Journal::record already writes then flushes its O_SYNC BufWriter (child.rs:58–74); preserve this and add proposed private `child::tests::journal_record_visible_before_drop` proving a recorded line is readable from a second handle before dropping the writer.

Query `batch-exp` once (existing 512-row bound is sufficient for exactly 257 fixed fixture rows). Add one private strict `read_batch_acks` reader/parser shared by the batch oracle and coverage counters. Leave existing `parse_journal` unchanged for non-batch recovery (including its open-error/valid-prefix tolerance and parseable final non-batch fragment); the new batch oracle MUST NOT use legacy batch_update entries as acks. This intentionally keeps two small operation-specific readers, not two definitions of valid batch acknowledgments. Existing JournalModel/gc_done consumers continue receiving the original non-batch entries. Call the strict reader for a batch fixture identified by ready, batch-exp rows, or legacy batch_update presence; a default fixture with none of these retains its old replay/error behavior.

The strict batch reader uses `read_until(b'\n')`, returns open/read errors as a Result, and considers only newline-terminated UTF-8 records. Ignore a final fragment even if every field parses. A valid batch record has exactly three tab-separated fields, op=batch_update, exactly one marker@timestamp pair of u64 values and a u64 step. Ignore malformed complete batch records as unacknowledged. Preserve gc_done's arbitrary third field through the UNCHANGED legacy path. Missing journal is allowed for no-ready interrupted setup; other strict-reader I/O errors fail in batch context. Ready requires a readable journal with >=1 valid batch ack. Package 01 manually ready fixtures must supply that ack; zero-batch fixtures stay unready. Package 02 enforces the same strict reader's result as a typed lifecycle failure before recovery for a ready continuous cycle. No public parser/verifier export.

For each acknowledged `(marker, timestamp)`:

1. Select **all batch-exp rows** whose `updated_at == timestamp`, including root if it was incorrectly stamped.
2. Accept an empty selection as superseded or rolled back, as required by scope A.
3. For a nonempty selection, require the exact leaf-ID set 1–256 and the batch marker on every selected row. Merely requiring matching attributes within a smaller timestamp group is insufficient.
4. Include the marker, timestamp, selected count and marker-matching count in an atomicity diagnostic.

Run the per-ack checks **before** cohort uniformity. Give them the diagnostic prefix `SQLite batch atomicity violated for marker … at updated_at …`; give the fallback the distinct prefix `SQLite batch cohort non-uniform`. Tests must assert which check rejected the fixture.

Also check uniformity of the recovered fixed cohort once any batch mutation is visible: all 256 leaves must share `(updated_at, attrs, visit_count)`. A pristine leaf requires `attrs=None`, `visit_count=0`, AND its own `updated_at == created_at`. Only when every leaf is pristine are differing create timestamps legal. Any changed timestamp (including with zero acks) counts as a visible mutation and requires the complete uniform cohort. A later committed but unjournaled batch is legal when the cohort is uniform. This small workload-specific check catches a tear in the first unacknowledged batch, where no `batch_update` line exists to iterate. It adds no general metadata validator or durability floor.

The validation order is exact: (1) if ready, require row IDs exactly `{0} ∪ {1..=256}` with diagnostic `SQLite fixture incomplete`, then require a readable >=1-valid-ack journal; (2) run per-ack checks; (3) whenever root exists, require attrs=None, visit_count=0 and updated_at==created_at, with `SQLite root mutated`; (4) run cohort completeness/uniformity when batch mutation is visible. The initial ready membership check does NOT inspect immutable-root fields. This keeps root-in-timestamp-group failure in the per-ack check. Before readiness, partial pristine setup with no batch is legal; no Scenario parameter is required. Keep default recovery semantics intact.

## Required tests and observations

All negative controls must fail through the same `recover_and_verify` path with the intended batch error, rather than an unrelated fsck failure. Drop fixture DB handles before recovery. Extract proposed `pub(crate) setup_sqlite_batch_fixture(store, meta, leaf_count) -> Vec<NodeId>` in child.rs from the checked anchor/root/leaf setup, with leaf_count <= 256. Production passes 256; partial-setup tests pass 128. Return ONLY leaf IDs 1..=leaf_count, never root 0, so callers cannot accidentally batch the root. It performs no batches, publishes no ready file, and does not acquire FailScenario. Keep Journal private. In each lib/bin test process, use `OnceLock<TempDir>` to retain one closed pristine 256-leaf fixture; create it with the setup helper, close all MetaDb/Store handles (including WAL actors), then explicitly checkpoint the closed source DB through a temporary rusqlite connection with `PRAGMA wal_checkpoint(TRUNCATE)`, require busy=0 and close that connection. Copy store files and only meta/tree.db (exclude -wal/-shm) into a separate TempDir per corruption test using std::fs (no hardlinks, no shared open handles). Explicit checkpointing is a reproducibility precaution; closed-WAL copies are not claimed inherently corrupt. Never modify the cached source after initialization; each copy is opened normally by MetaDb/raw SQL before mutation. Mutate copies only. Batched controls open a copy and apply real MetaDb::update_nodes; synthetic acks are explicit fixture data. The red test and real CLI crash/progress tests must run the full real workload; fixture reuse never replaces them. The partial fixture uses the same setup helper directly with 128 leaves. This avoids nine repeated 257-fsync setups and the failpoints global mutex. Existing rusqlite is a normal crash-crate dependency; no new dependency is required.

- `sqlite_batch_no_crash_repro`: red before fix, green after; three acknowledgments, 257 rows, root unchanged, exactly 256 leaves at the final marker/stamp/visit count.
- `sqlite_batch_superseded_ack_passes`: multiple complete batches leave older timestamp selections empty and pass. Include a uniform later unjournaled batch and an initial no-batch fixture; both are legal.
- `sqlite_batch_marker_corruption_is_detected`: complete a real batch, then raw-SQL change one leaf's attrs while retaining the journaled timestamp. Recovery must reject through the per-ack diagnostic with selected=256 and matching=255, before uniformity.
- `sqlite_batch_uniform_wrong_marker_is_detected`: rewrite all 256 leaves to the same wrong marker, preserving the journaled timestamp and visit_count. The cohort remains uniform; only the per-ack marker check can reject it. Require that diagnostic.
- `sqlite_batch_root_in_timestamp_group_is_detected`: stamp root plus all 256 leaves uniformly with one marker/timestamp and journal only that synthetic ack. The per-ack exact-set check must reject selected=257 (or explicit id 0), before the unchanged-root check. This proves the timestamp group includes every row, rather than pre-filtering away the root.
- `sqlite_batch_partial_rows_are_detected`: produce a later marker/stamp on only 128 of the 256 leaves, using MetaDb::update_nodes on that subset and a synthetic corresponding batch journal line. Remove earlier batch ack lines so this is the only batch ack; require selected=128 and matching=128. Recovery must reject through the per-ack partial-membership diagnostic even though all newly stamped rows carry the marker.
- `sqlite_batch_ready_fixture_missing_leaf_is_detected`: start with one complete uniform batch AND its valid synthetic ack, mark the fixture with READY_FILE, remove one leaf, then require the distinct `SQLite fixture incomplete` diagnostic before batch/cohort checks.
- `sqlite_batch_unready_partial_setup_passes`: create only part of the setup, leave READY_FILE absent, assert zero batch journal lines, then require successful recovery. Both controls run in this package through the sqlite_batch gate; they do not depend on package 02 publishing the signal.
- `sqlite_batch_timestamp_only_tear_is_detected`: copy the unready pristine fixture, assert zero batch acks, and change just one leaf updated_at via raw SQL, leaving attrs=None and visit_count=0. Recovery must reject with the non-uniform-cohort diagnostic. Also corrupt only root updated_at and require the immutable-root diagnostic. The distinct-create-timestamps pristine control must still pass.
- `sqlite_batch_journal_records_are_complete`: valid ack plus parseable unterminated tail yields exactly one ack; malformed marker/timestamp/step and extra fields never count. Ready + readable zero-valid-ack journal, missing journal, and deterministic read/open-error injection must fail; unready no-journal partial setup remains legal. Add a legacy replay control containing a complete gc_done with its nonnumeric rest plus a parseable unterminated non-batch tail; assert parse_journal still returns both exactly as the baseline parser does, while a parseable unterminated batch_update never enters BatchAck. Use a directory in place of a journal or an injected failing BufRead rather than Unix permissions that root can bypass.
- `sqlite_batch_unacked_partial_rows_are_detected`: start with a complete zero-batch fixture (`ops=0`), assert zero batch journal records, mutate only 128 leaves and append no batch acknowledgment. Recovery must reject specifically through the non-uniform-cohort diagnostic. No earlier ack may remain to mask a missing fallback. This models the first crash before any acknowledgment reaches the journal.

The synthetic journal line is fixture data, written directly by the private test; do not expose the child Journal type for it. Do not assert that empty timestamp groups alone prove durability. The out-of-scope metadata COMMIT acknowledgment bug remains untouched.

## Gates and commit

```sh
cargo test -p snapstore-crash --lib sqlite_batch -- --nocapture
run_exact cargo test -p snapstore-crash --lib child::tests::journal_record_visible_before_drop -- --exact --nocapture
cargo test -p snapstore-crash --lib --features failpoints sqlite_batch -- --nocapture
cargo test -p snapstore-crash --lib --bins
cargo test -p snapstore-crash --lib --bins --features failpoints
cargo clippy -p snapstore-crash --all-targets -- -D warnings
cargo clippy -p snapstore-crash -p snapstore-store -p snapstore-pagestore -p snapstore-meta --all-targets --features failpoints -- -D warnings
cargo fmt --all -- --check
```

Retain the red evidence, finish all positive/negative controls green, then commit this package in the later authorized implementation session. Do not use the old spawn-relative CLI's green result as batch-coverage evidence. Rollback is the package revert; it restores the false positive, so report the loss of meaningful coverage.
