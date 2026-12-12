The central idea is to make crash coverage explicit: verify each batch against its journaled timestamp and intended members, start SQLite crash timing only after useful setup, and force the GC retry path through a controlled stale location.

This is an independent proposal based solely on the supplied packet. No tools, skills, panel calls, file creation, implementation, or verification were performed. The opening instruction prohibits those actions, so the requested workflow cannot be reported as completed.

1. Establish the implementation contract

The proposed plan location is `.agents/plans/nightly-crash-harness-fix/`. A later authorized session should write:

- `00-overview.md`: scope, acceptance criteria, application context and status.
- `01-crash-oracle.md`: batch verification and regression tests.
- `02-crash-lifecycle.md`: readiness, process ownership, executable selection and reproduction.
- `03-deterministic-r2.md`: feature-gated retry probe and GC tests.
- `04-verification-handoff.md`: commands, evidence, risks and rollback.
- `research/brief.md`, `research/decision.md` and panel/refinement artifacts.

These are proposed files, not existing artifacts.

Preserve the supplied application context: `has_active_users=false`, `backward_compatibility_required=false`, feature flags not applicable. Change harnesses and tests only, except for the narrowly justified `gc-test-hooks` helper below. Do not fix metadata COMMIT acknowledgments or sidecar ordering. Do not mutate beans, change Git configuration, introduce private machine details, or publish anything.

The packet supports the two principal harness defects directly: the workload updates 256 of 257 experiment rows, while the verifier compares against all rows; and the kill clock starts before expensive setup. It also shows that GC’s normal `AfterUnlink` callback occurs after repointing, so an ordinary fresh read there cannot reliably exercise stale-location recovery.

2. Define batch ownership and the oracle

In `crates/snapstore-crash/src/child.rs`, introduce proposed private constants for the SQLite experiment, 256 batch members and readiness filename. Create root node 0 and leaves 1–256 with checked results. Any setup failure must terminate the child with an identifiable error.

Exclude the root from updates. Build every update from the complete leaf vector, without `.take(256)`. This gives the workload a clear cohort of 256 mutable leaves while the root anchors their structure. Root exclusion alone does not repair the oracle; timestamp scoping remains essential.

In `harness.rs`, introduce proposed private types:

```rust
struct BatchAck {
    marker: u64,
    updated_at: u64,
}
```

Parse both fields of `marker@updated_at`. Read the experiment rows once, retaining the existing query bound only with an explicit assertion that this dedicated fixture contains exactly the expected 257 nodes.

For each acknowledgment:

- Select rows whose `updated_at` equals the acknowledgment’s timestamp.
- Accept an empty selection: a later complete batch may have superseded it.
- For a nonempty selection, require exactly the 256 expected leaf IDs.
- Require every selected row’s attributes to equal the acknowledgment’s marker.

The membership check is necessary. Checking only “every timestamp-matching row has the marker” would accept a torn write that changed both fields on only a subset of rows.

This oracle remains deliberately limited to the supplied workload: each batch updates the same cohort, and no other workload operation independently changes those leaves. It is not a general metadata transaction verifier.

Journal acknowledgments must stop ignoring write errors. A failed oracle-journal write should terminate the workload and make the cycle fail explicitly. Retain the existing durable journal mechanism; do not alter metadata transaction code.

The packet omits `parse_journal` details. Before changing parsing, establish its incomplete-final-record handling. Reject malformed complete batch records while preserving legitimate crash-truncated tails.

3. Prove the oracle before repairing the workload

Add unit tests inside `harness.rs`, where they can call private `recover_and_verify`. Do not export `verify_scratch_for_test`.

The first implementation unit adds `sqlite_batch_no_crash_repro` alone:

- Create a temporary scratch directory.
- Run `child::run_child` with SQLite scenario, a fixed seed and one operation.
- Let it finish normally and release its stores.
- Invoke the existing recovery and invariant path.
- Assert success.

On unmodified `ad82117`, this test must fail with the reported `256/257` invariant violation. Preserve the command, revision and output before applying either oracle or workload fixes. This is the mandatory red baseline.

Then implement the oracle and cohort changes. Add private-verifier tests for:

- One complete acknowledged batch.
- Multiple complete batches, including an empty selection for a superseded acknowledgment.
- A nonempty proper subset retaining an acknowledged timestamp.
- Correct timestamp but one incorrect marker.
- Unchanged root and exact leaf membership.

For the negative controls, finish and close a real workload, then corrupt the SQLite fixture using a test connection before recovery. One corruption changes a leaf’s marker while retaining its timestamp; another restores a subset to an earlier timestamp. Both must fail through the same recovery/verifier path.

The available test SQL dependency and schema column encoding are evidence gaps. Resolve them before writing fixture SQL; add only a crash-crate dev dependency if necessary.

4. Give the parent ownership of child lifetime

Replace PID-only ownership in `harness.rs` with a proposed private `ChildProcessGuard` holding `std::process::Child`. Its responsibilities are spawn, status polling, termination and reaping on every return path. Preserve the existing supported-platform kill behavior after inspecting the omitted platform code.

For randomized SQLite cycles only, use this protocol:

1. Create the store, anchor and all nodes.
2. Complete and journal one warm-up batch.
3. Create `sqlite-batch.ready`.
4. Continue issuing batches until the parent kills the process.
5. Parent observes readiness, then sleeps for the seeded random delay and sends SIGKILL.
6. Parent reaps the child before recovery.

The warm-up is part of readiness. It ensures every timed cycle has an acknowledged batch to verify, including hosts where one batch takes longer than the minimum delay. Subsequent batches provide the crash window.

Add a proposed child-only `--until-killed` flag, defaulting to false. The ordinary finite child invocation remains available for the no-crash regression. Randomized SQLite cycles pass the flag and require a positive operation count. The implementation should define `ops` as the repeating workload chunk size in this mode and document that meaning.

Use a monotonic readiness deadline of 30 seconds, polling at approximately 5 ms. Check child exit before accepting readiness. Report scenario, cycle seed, elapsed wait and exit status on failure. Child stderr should be captured in a scratch log and included, bounded, in errors.

The readiness file is a live-process handshake, not a durability oracle; it does not need an extra fsync. Unique temporary directories prevent stale readiness.

Keep delay generation unchanged:

```rust
StdRng::seed_from_u64(cycle_seed ^ 0xdeadbeef)
    .gen_range(2u64..250)
```

Readiness polling must consume no RNG values. The seed reproduces the delay, not an exact operating-system interleaving.

Apply readiness as follows:

| Execution | Timing policy |
|---|---|
| Randomized SQLite, no failpoint | Readiness after setup and warm-up |
| Default randomized workload | Existing spawn-relative timing |
| Any explicitly injected failpoint, including matrix cycles | Existing spawn-relative timing |
| Full-stack | Existing dedicated lifecycle |

Failpoint cases bypass readiness because an intended panic may occur during setup. An early exit is acceptable only under the explicit failpoint policy, followed by recovery and verification; randomized SQLite early exit is an error.

5. Repair executable selection and reproduction together

The packet identifies a separate coverage defect: integration tests calling `run_cycles` spawn their own test executable through `current_exe()`.

Keep the public production entry point resolving the current crash binary, but change integration tests to invoke `env!("CARGO_BIN_EXE_snapstore-crash")` as a process. Assert exit status and structured summary fields. This exercises the real CLI without adding a public test override or process-global executable environment variable.

Add proposed private `CycleEvidence` returned by the cycle runner:

```rust
struct CycleEvidence {
    leaked_pages: u64,
    acknowledged_batches: u64,
    killed_after_ready: bool,
}
```

Aggregate SQLite coverage into `Summary` and the CLI’s existing summary output. Tests must require ten readiness-confirmed SIGKILLs and at least one acknowledgment per cycle. Count acknowledgments after reaping, when the journal is stable.

Add a focused process test that waits for at least two batch acknowledgments before killing the continuous workload, then runs recovery verification. This proves progress beyond warm-up. It demonstrates kills during an active batch workload; it does not prove the instruction-level location of SIGKILL inside a transaction.

Centralize every printed failure command in proposed private `repro_command`.

There is another reproducibility issue visible in the packet: printing a cycle seed as `run --seed` causes `run_cycles` to derive another seed. Avoid calling that an exact replay. Add a harness-only `replay` subcommand accepting:

```text
replay --scenario <name> --cycle-seed <seed>
       --ops-per-cycle <count> [--failpoint <name>]
```

It invokes one cycle directly; full-stack dispatches directly to its dedicated runner. Commands include the failpoints feature where required.

Unit-test ordinary, matrix and full-stack formatting, including scenario, exact cycle seed, operation count and failpoint. CLI tests must verify replay passes the supplied cycle seed directly.

6. Force the real GC retry path deterministically

Add one proposed helper to `PageStore` in `crates/snapstore-pagestore/src/ingest.rs`, compiled only under `gc-test-hooks`:

```rust
pub fn read_sealed_at_for_gc_test(
    &self,
    hash: &PageHash,
    stale_loc: PageLoc,
) -> Result<Option<bytes::Bytes>, StoreError>
```

Its body delegates directly to existing private `read_sealed_with_retry`. It must not synthesize retry success, increment counters itself, or implement a parallel read algorithm.

This limited feature-gated API is justified because server integration tests cannot access the private retry routine, and an ordinary post-unlink lookup already sees the replacement location. Feature-off builds gain no method or behavior change.

Replace the racing reader and 3000-cycle loop in `gc_model::exercise_r2_retry`:

- Build a small rooted fixture with a sealed pack containing known live pages.
- At `BeforePackSweep(pack)`, capture a live hash and its old `PageLoc` using `pack_entries`, intersected with the fixture’s expected content.
- At normal `AfterUnlink(pack)`, take the matching captured probe out of callback state.
- Invalidate the old pack’s cached handle.
- Confirm `read_record(old_pack, old_offset, hash)` returns `NotFound`.
- Call the new helper with the stale location.
- Require returned bytes to match the fixture’s expected page exactly.
- Record a locally completed probe.

Do not hold the callback-state mutex across reads. The real retry routine re-resolves the index after the old location fails, so the successful byte comparison demonstrates the intended recovery.

Return proposed `R2ExerciseEvidence` containing the local verified-probe count and global retry-counter delta. Require local probes greater than zero as well as the existing counter assertions. Other tests incrementing the process-wide counter cannot substitute for local evidence.

Run the deterministic exerciser unconditionally in the deep coverage branch rather than only when a global delta happens to be zero. Keep both requested `GC_READ_RETRIES > 0` assertions.

Keep `negative_proof_unlink_before_repoint` unchanged and passing. Its ordinary read must still detect the sabotaged ordering.

Add a cheap disabled-probe control using the same fixture and callback bookkeeping. For an exact zero-counter assertion, run that test alone in a fresh test process; `--test-threads=1` alone does not exclude unrelated earlier activity.

Fixture sweep eligibility and expected-content helper signatures are omitted from the packet. Validate those details before implementation; do not assume a callback fired merely because GC returned success.

7. Execute dependency-ordered units and gates

No commits are authorized now. For the later implementation session, use these coherent commit boundaries:

1. **Crash oracle:** demonstrate the red no-crash test, then fix membership/timestamp verification, checked setup, journal failures and negative controls.
2. **Crash lifecycle:** process guard, readiness, continuous workload, real-binary integration tests, replay and coverage evidence.
3. **GC coverage:** feature-gated helper, deterministic exerciser, retained assertions and negative proofs.

Each unit must pass its targeted tests and relevant Clippy gate before committing. Use the supplied author command when commits become authorized; never push during planning.

All commands below are proposed, not executed. Configure an external target directory:

```sh
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
export CARGO_TARGET_DIR="$(mktemp -d /tmp/nightly-crash-target.XXXXXX)"
```

The absent sibling dependency currently blocks builds. Before testing, require a sibling `control-plane` checkout at the exact CI pin:

```sh
test "$(git -C ../control-plane rev-parse HEAD)" = \
  ca9ee9048d7fca8eec5fe512011b011128e2b0c3
```

If unavailable, provision an isolated external workspace with sibling checkouts at the supplied revisions. Do not rewrite the repository dependency or substitute an unverified checkout.

Mandatory red command before fixes:

```sh
cargo test -p snapstore-crash --lib \
  harness::tests::sqlite_batch_no_crash_repro -- --exact --nocapture
```

Proposed targeted gates:

```sh
cargo test -p snapstore-crash --lib
cargo test -p snapstore-crash --test harness
cargo test -p snapstore-crash --features failpoints

GC_PROP_CASES=50 GC_PROP_SEED=77777 \
cargo test -p snapstore-server --test gc_properties \
  --features snapstore-server/gc-test-hooks -- --nocapture

cargo test -p snapstore-server --test gc_properties \
  --features snapstore-server/gc-test-hooks \
  r2_retry_path_exercised -- --exact --nocapture

cargo test -p snapstore-server --test gc_properties \
  --features snapstore-server/gc-test-hooks \
  r2_retry_hook_disabled_has_zero_retries -- --exact --nocapture

cargo test -p snapstore-server --test gc_properties \
  --features snapstore-server/gc-test-hooks \
  negative_proof_unlink_before_repoint -- --exact --nocapture
```

The disabled-control name is proposed. Use the existing deep property test with 1000 cases once to exercise its deep assertion branch:

```sh
GC_PROP_CASES=1000 GC_PROP_SEED=77777 \
cargo test -p snapstore-server --test gc_properties \
  --features snapstore-server/gc-test-hooks \
  prop_gc_safety_r1_completeness_and_read_r2 -- --exact --nocapture
```

Run the complete supplied CI gates:

```sh
python3 scripts/m8_joint_fork_integrity_evidence_test.py
python3 scripts/m8_joint_fork_integrity_fake_harness_test.py
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace
cargo test --workspace
cargo clippy -p snapstore-crash -p snapstore-store \
  -p snapstore-pagestore -p snapstore-meta \
  --all-targets --features failpoints -- -D warnings
cargo test -p snapstore-store -p snapstore-crash \
  -p snapstore-meta --features failpoints
cargo clippy -p snapstore-server --tests \
  --features snapstore-server/gc-test-hooks -- -D warnings
GC_PROP_CASES=500 cargo test -p snapstore-server \
  --test gc_properties --features snapstore-server/gc-test-hooks
cargo run -p snapstore-crash --features failpoints -- \
  run --cycles 25 --seed 42 --matrix-passes 1
git diff --check
```

Small nightly-equivalent checks:

```sh
cargo run -p snapstore-crash --features failpoints -- \
  run --cycles 10 --seed 77777 --matrix-passes 1
cargo run -p snapstore-crash --features failpoints -- \
  run --scenario sqlite-batch --cycles 10 \
  --seed 77777 --matrix-passes 0
```

8. Accept only measured, meaningful coverage

The supplied 1.6-second debug setup estimate implies approximately 16 seconds for ten SQLite setups and 320 seconds for 200. Mean random delay adds roughly 1.26 and 25.1 seconds respectively; warm-up, recovery and spawning add unmeasured cost. These are estimates.

Record warm-build timings and acknowledgment counts. Proposed acceptance budgets are under 60 seconds for ten SQLite cycles on the reference environment and under 15 minutes for the 200-cycle SQLite run. Keep default timing unchanged and verify crash-smoke has no material regression. Compilation is measured separately.

The decisive uncertain fact is post-setup batch latency and GC fixture eligibility. If either defeats these budgets or prevents a verified probe, stop and revise that unit with evidence. Do not shorten readiness waits, remove assertions or reduce nightly counts to obtain green results.

The main tradeoff is extra SQLite warm-up and handshake cost in exchange for guaranteed nonvacuous coverage. A credible rejected alternative is adding a pagestore lookup/open barrier and coordinating reader and GC threads. That would exercise the ordinary lookup path more directly, but requires broader synchronization instrumentation and introduces deadlock risks. The narrow stale-location helper exercises the existing retry implementation with fewer moving parts.

Rollback is to revert these harness/test commits together, including the feature-gated helper. No production data migration or feature rollout is required.

Plan status: **Blocked** — proposal only; artifacts, panel and execution evidence are absent.

Plan path: `.agents/plans/nightly-crash-harness-fix/` — proposed, not created.

Chosen design: timestamp-and-membership batch checks, readiness after a verified warm-up, owned child processes, exact scenario-aware replay, and a deterministic stale-location GC read.

Seat statuses: Opus, Sol and Grok proposals/refinements **not run**; no retries or packet splits performed. Claude Fable and ChatGPT Astra reviews remain future work.

Open questions requiring Matt: **None.** Remaining gaps require source inspection, dependency provisioning, panel execution and measurements.
