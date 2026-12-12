# 05 — Execution handoff and integration gates

This is a future execution contract. No implementation, commit, push or PR is authorized by the planning session. The independent plan reviews have been folded in [dispositions](research/plan-reviews/dispositions.md); focused panel confirmation is recorded in [confirmation](research/plan-reviews/confirmation.md). A later explicitly authorized implementation session follows this plan, then runs `$review-gauntlet`. That implementation session commits and pushes the feature branch after its required gates; it does not open a PR. Matt opens the PR. This states the future execution policy and grants no present Git/publication authority.

## Prepare the environment

Use Linux for real SIGKILL evidence. Start on the requested non-default branch, verify the base is ad82117b5dc65b05cdb92ed5b392b886160f034f, and preserve these uncommitted planning artifacts. Revalidate source hashes in `research/source-inventory.json`; stop on a material source change and refresh the plan. Read AGENTS.md, CLAUDE.md and `bn prime`. The operator's no-bn-mutations/no-hub-touch restriction persists through implementation and the later gauntlet unless the operator explicitly supersedes it. Use read-only bn only; generic issue-close/hub-sync instructions do not authorize a mutation here.

```sh
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
export CARGO_TARGET_DIR="${TMPDIR:-/tmp}/snapshot-store-nightly-crash-target"
mkdir -p "$CARGO_TARGET_DIR"
```

The workspace depends on `../control-plane/crates/determinism-proto`. This sibling is absent at planning start. If absent, prepare it with read-only network access before any Cargo gate:

```sh
git clone --no-checkout https://github.com/preestablished/control-plane.git ../control-plane
git -C ../control-plane fetch origin ca9ee9048d7fca8eec5fe512011b011128e2b0c3
git -C ../control-plane checkout --detach ca9ee9048d7fca8eec5fe512011b011128e2b0c3
```

If it already exists, inspect its status and revision first; do not switch an unrelated dirty checkout. Use an isolated sibling layout if necessary. Require:

```sh
test "$(git -C ../control-plane rev-parse HEAD)" = ca9ee9048d7fca8eec5fe512011b011128e2b0c3
```

Do not alter Cargo.toml or commit a machine-specific dependency path. Planning successfully built an unmodified disposable archive with this exact sibling pin and an external target directory.

## Exact-test gate wrapper

Initialize this function in every shell used for the package gates below. Every cargo test command with --exact is prefixed with run_exact in this plan. It preserves output/status, rejects zero-test or ignored-only success, and validates the evidence consumer's first matching line in the mandatory exact 1000-case property run. It is an inline execution helper, not another production or published plan file.

```sh
run_exact() {
  python3 - "$@" <<'PY_EXACT'
import os, re, subprocess, sys
r=subprocess.run(sys.argv[1:], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
print(r.stdout, end='')
if r.returncode:
    print(f'exact gate subprocess status: {r.returncode}')
    raise SystemExit(r.returncode if r.returncode > 0 else 128 - r.returncode)
assert re.search(r'^running 1 test$', r.stdout, re.M), 'exact gate did not run one test'
assert re.search(r'^test result: ok\. 1 passed; 0 failed;', r.stdout, re.M), 'exact gate did not pass one test'
if os.environ.get('GC_PROP_CASES') == '1000' and 'prop_gc_safety_r1_completeness_and_read_r2' in sys.argv:
    line=next((s for s in r.stdout.splitlines() if 'GC_READ_RETRIES' in s), '')
    m=re.search(r'GC_READ_RETRIES delta (\d+) local_probes=(\d+)', line)
    assert m and int(m[1]) >= int(m[2]) >= 1, line
    print('evidence consumer selected completed exercise:', line)
PY_EXACT
}
```

## Work order and commit boundaries

1. Capture the comparable pristine timings, default-exit observation sample and literal seed/delay vectors below BEFORE changing workload or oracle. Execute [01 — batch oracle](01-batch-oracle.md). Add the private no-crash test alone and save the expected red 256/257 output before changing either the workload or invariant. Finish the oracle, workload membership and negative controls; targeted gates must pass before the first implementation commit.
2. Execute [02 — child lifecycle](02-child-lifecycle.md). Make real-binary integration execution and bounded readiness work together; verify actual SIGKILL and acknowledged work. Commit after its targeted gates.
3. Execute [03 — reproduction commands](03-reproduction-commands.md). Centralize scenario-aware hints and prove their argument contracts. Commit after targeted gates.
4. Execute [04 — deterministic GC retry](04-deterministic-gc-retry.md). Introduce only the necessary feature-gated seam, then the exerciser and controls. Own the two workflow GC target edits and stale nightly 15/750 failpoint comment in this same package; stage .github/workflows/ci.yaml and nightly.yaml explicitly. Commit after feature-on and feature-off gates.
5. Run all integration gates below and record timings, seeds, outputs, commit IDs and diff scope. Do not declare green on a skipped/filtered-out target or missing binary.

Packages 01–03 share crash-harness files and run serially. Package 04 is conceptually independent but must integrate with the complete feature matrix. Do not start a new review panel during implementation except the separately authorized gauntlet. No cross-repository product change is required; control-plane is a pinned build dependency only.

When commits are authorized in the implementation session, use:

```sh
git -c user.name="Matt Spurlin" -c user.email=mattsp1290@gmail.com commit -m '<package-specific message>'
```

Use explicit staged paths and inspect the staged diff; do not change Git configuration. Keep the red experiment as evidence, not a committed failing checkpoint. No commits or pushes occur during planning. The later authorized implementation/gauntlet session commits and pushes the feature branch, preserving the explicit no-PR/Matt-opens-PR boundary. Do not run bn mutations or hub sync under the generic completion boilerplate.

## Full CI-equivalent gates

Run from the repository root with the environment above. Preserve actual exit status; do not pipe away failures. Match `.github/workflows/ci.yaml`:

```sh
DD_TRACE_ENABLED=false DD_CIVISIBILITY_ENABLED=false python3 scripts/phase5_readiness_evidence_test.py
DD_TRACE_ENABLED=false DD_CIVISIBILITY_ENABLED=false python3 scripts/m8_joint_fork_integrity_evidence_test.py
DD_TRACE_ENABLED=false DD_CIVISIBILITY_ENABLED=false python3 scripts/m8_joint_fork_integrity_fake_harness_test.py
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace
cargo test --workspace
cargo clippy -p snapstore-crash -p snapstore-store -p snapstore-pagestore -p snapstore-meta --all-targets --features failpoints -- -D warnings
cargo test -p snapstore-store -p snapstore-crash -p snapstore-meta --features failpoints
cargo clippy -p snapstore-server --tests --features snapstore-server/gc-test-hooks -- -D warnings
GC_PROP_CASES=500 GC_PROP_SEED=77777 cargo test -p snapstore-server --test gc_properties --test gc_r2_retry --features snapstore-server/gc-test-hooks -- --nocapture
cargo run -p snapstore-crash --features failpoints -- run --cycles 25 --seed 42 --matrix-passes 1
git diff --check
```

The separate M8 KVM cross-repository hosted job is not locally reproducible without its external runner and sibling repositories. No M8 surface changes are planned. Record that environmental limit; it does not waive the runnable Rust and Python gates above or authorize expanding this PR.

## Small nightly-equivalent gates

First enforce the isolated-target test count (a build failure or extra test is a failed gate):

```sh
python3 - <<'PY_GATE'
import subprocess
result = subprocess.run([
    "cargo", "test", "-p", "snapstore-server", "--test", "gc_r2_retry",
    "--features", "snapstore-server/gc-test-hooks", "--", "--list", "--format", "terse"
], stdout=subprocess.PIPE, text=True, check=True)
names = [line for line in result.stdout.splitlines() if line.endswith(": test")]
assert names == ["r2_retry_hook_disabled_has_zero_retries: test"], result.stdout
print("gc_r2_retry contains exactly the one expected test")
PY_GATE
```

Then run the smoke commands:

```sh
cargo run -p snapstore-crash --features failpoints -- run --cycles 10 --seed 77777 --matrix-passes 1
cargo run -p snapstore-crash --features failpoints -- run --scenario sqlite-batch --cycles 10 --seed 77777 --matrix-passes 0
GC_PROP_CASES=64 GC_PROP_SEED=77777 cargo test -p snapstore-server --test gc_properties --test gc_r2_retry --features snapstore-server/gc-test-hooks -- --nocapture
run_exact cargo test -p snapstore-server --test gc_properties --features snapstore-server/gc-test-hooks r2_retry_path_exercised -- --exact --nocapture
run_exact cargo test -p snapstore-server --test gc_r2_retry --features snapstore-server/gc-test-hooks r2_retry_hook_disabled_has_zero_retries -- --exact --nocapture --test-threads=1
run_exact cargo test -p snapstore-server --test gc_properties --features snapstore-server/gc-test-hooks negative_proof_unlink_before_repoint -- --exact --nocapture
```

`r2_retry_hook_disabled_has_zero_retries` is a proposed test. Its target contains one test and intentionally runs in a fresh process without other test bodies. Run the positive exact test repeatedly (five fresh invocations) and with ordinary parallel libtest scheduling as part of the 64/500-case suites. A smaller property profile does not enter the existing `cases >= 1000` branch; package 04 must expose that branch's deterministic coverage operation to a focused unit test, without changing the threshold or reducing deep coverage. Run the following mandatory exact 1000-case property pass once per completed implementation (after final integration), with no filtering to only the helper. A failure is an integration blocker. Record its duration and the completed-exercise line containing local_probes>=1 and helper_delta>=local_probes; scripts/m7-evidence.sh must collect a completed-exercise positive line. This retains 64 cases for iteration and all four hosted 2500-case shards.

```sh
GC_PROP_CASES=1000 GC_PROP_SEED=77777 run_exact cargo test -p snapstore-server --test gc_properties --features snapstore-server/gc-test-hooks prop_gc_safety_r1_completeness_and_read_r2 -- --exact --nocapture
```

Update the stale nightly failpoint-count comments to 15 entries / 750 matrix cases. Hosted acceptance retains the existing nightly cycle-count commands (1000 default cycles + 50 matrix passes; 200 SQLite cycles; four GC shards at 2500 cases with their explicit seeds). No reduction in counts, assertion removal or budget expansion is an acceptable fix. The full hosted schedules provide final environment evidence after the operator publishes; local plan readiness does not claim those future results.

## Timing and evidence

Before package 01, create a pristine baseline archive in an isolated sibling layout at ad82117 with control-plane at the existing CI pin. Use the same filesystem, toolchain and external CARGO_TARGET_DIR for before/after; never time an instrumented tree as the pristine test baseline. Run each --no-run command first and record its build duration, then use /usr/bin/time (write logs under local research evidence) for the matching warm command. Record revision, rustc -Vv, filesystem, feature configuration, exit code and elapsed time. Baseline 1.52-second integration timing used the wrong executable and is not the comparable CI-test cost baseline.

```sh
cargo test --workspace --no-run
/usr/bin/time -p cargo test --workspace
cargo test -p snapstore-store -p snapstore-crash -p snapstore-meta --features failpoints --no-run
/usr/bin/time -p cargo test -p snapstore-store -p snapstore-crash -p snapstore-meta --features failpoints
cargo test -p snapstore-crash --lib --bins --no-run
/usr/bin/time -p cargo test -p snapstore-crash --lib --bins
cargo test -p snapstore-crash --lib --bins --features failpoints --no-run
/usr/bin/time -p cargo test -p snapstore-crash --lib --bins --features failpoints
```

Run the identical commands after implementation. The first two pairs define comparable CI warm cost; lib/bin pairs expose duplicate oracle fixture cost and failpoint serialization. Compare elapsed deltas, not estimated setup alone. OnceLock copies must be independently mutable and the source fixture fully closed; never copy a live SQLite WAL. Failed/skipped tests are not a valid green baseline: preserve their results and investigate separately.

After collecting the pristine warm timing baseline (so a probe does not change those test counts), use a separate disposable archive for literal vectors. Append this test ONLY to that archive's existing crates/snapstore-crash/src/harness.rs, whose imports already include the baseline rand types. This is not a requested-checkout edit and is never committed:

```rust
#[cfg(test)]
#[test]
fn baseline_seed_delay_vectors() {
    for master in [42u64, 77777u64] {
        let mut rng = StdRng::seed_from_u64(master);
        // 10 random cycles plus one complete matrix pass; also covers 3+15 replay tests.
        for draw in 0..(10 + FAILPOINTS.len()) {
            let cycle_seed = rng.gen::<u64>();
            let library_ms = StdRng::seed_from_u64(cycle_seed ^ 0xdeadbeef)
                .gen_range(2u64..250);
            let fullstack_ms = StdRng::seed_from_u64(cycle_seed).gen_range(10u64..500);
            eprintln!("VECTOR master={master} draw={draw} seed={cycle_seed} library_ms={library_ms} fullstack_ms={fullstack_ms}");
        }
    }
}
```

Run in the archive with its baseline lockfile:

```sh
run_exact cargo test -p snapstore-crash --lib --features failpoints harness::baseline_seed_delay_vectors -- --exact --nocapture
```

Save the numeric vectors and baseline-only diff in research/verification-evidence.md (summarize provenance/timings in experiments.md). In 01–03 embed literal expectations from this output, not calls to refactored helpers. Actual source initialization at harness.rs:107 and draws at :136/:163/:193 have been checked; each mode consumes one master draw per case and no hidden draw before its loop. The 10-cycle test compares actual parent delay logs to the first ten seed-77777 vectors. Recreate the archive before status instrumentation so probes and measurements stay distinct.

For the baseline default exit sample, ONLY in a disposable baseline archive, replace the discarded waitpid result at harness.rs:315 with a captured result and eprintln!("BASELINE_CHILD_STATUS {status:?}"); also print whether the kill call succeeded. Record the exact instrumentation diff; retain 1000/seed42/matrix0 and all RNG/timing expressions unchanged. Count Exited(_,0), intentional Signaled(_,SIGKILL,_) and unexpected statuses separately, recording ambiguous kill/exit races rather than classifying them as success. Do not edit the requested checkout or commit instrumentation. Exact sample command before/after:

```sh
cargo run -p snapstore-crash --features failpoints -- run --cycles 1000 --seed 42 --matrix-passes 0
```

For the same disposable baseline instrumentation, redirect each child stderr to a scratch file instead of null and correlate full stderr/status with requested failpoint and cycle seed. Run the following 150-case matrix-only sample BEFORE making named-panic exits fatal. Record success, observed harness SIGKILL, exit code 101 with exact requested-name text, other codes/signals, actual panic profile and build flags. Match the FULL file, not the diagnostic tail. The workspace declares no panic profile override. Any unsupported status requires a narrow source/evidence-backed classifier correction before publication; a generic report-only waiver for bad matrix invocations is not allowed.

```sh
cargo run -p snapstore-crash --features failpoints -- run --cycles 0 --seed 42 --matrix-passes 10
```

Use warm binaries and separate build time from execution. Record the ten-cycle SQLite test and the 25-cycle/one-matrix smoke, plus 20 SQLite CLI cycles to estimate the 200-cycle budget. Record actual acknowledged-batch and killed-child evidence, not only exit success. The 20-cycle command is `cargo run -p snapstore-crash --features failpoints -- run --scenario sqlite-batch --cycles 20 --seed 77777 --matrix-passes 0`; require cycles=20, ready=20, killed_after_ack=20, no failures, and record post_ready_acks and elapsed. post_ready_acks has no 249 ms performance gate; the mandatory direct-child >=2-ack test proves beyond-warm-up progress. See [planning measurements](research/experiments.md).

Planning measured first batch acknowledgments at 1.001–1.125 seconds and finite SQLite completions at 1.012–1.240 seconds for 1/3/8 batches. Expected ten meaningful SQLite cycles cost roughly 12–20 seconds plus recovery on this storage, and 200 cost roughly 4–7 minutes. Using the supplied slower 1.6-second setup estimate gives roughly 6–9 minutes. These are estimates, not implemented timings. CI runs both plain workspace tests and the failpoints test command, so the meaningful ten-cycle test executes twice; estimate roughly 30–60 seconds added local PR test time including real default/matrix children; account for the harness source modules compiling their unit tests in both lib and bin targets as well as the two feature configurations, and time both complete CI test commands separately. Keep both feature configurations. Investigate an added warm test cost above 60 seconds rather than reducing cycles. Default spawn-relative policy avoids adding SQLite setup cost to 1000 default cycles or 750 matrix cases.

After warm build, aim for SQLite ten cycles below 60 seconds and crash-smoke below 60 seconds on the reference environment. These are investigation budgets, never timing assertions in tests. If exceeded, measure setup, workload and recovery separately and stop for an evidence-backed plan correction rather than dropping work. The nightly crash-suite must remain comfortably inside its existing 120-minute timeout; GC shards retain 90 minutes.

## Definition of done and rollback

All A–D acceptance criteria and per-package gates pass. Keep raw panels/reviews private and local. The exact publishable PLAN artifact allowlist is:

- 00-overview.md through 05-execution-handoff.md (the six numbered files).
- research/decision.md, research/requirements.md, research/experiments.md, research/verification-evidence.md, research/source-inventory.json.
- research/plan-reviews/dispositions.md and research/plan-reviews/confirmation.md.

Everything else under this plan (including original request/brief, raw fable.md/astra.md, prompt/packet copies, panel.py, stdout.jsonl, provider metadata, historical ledgers and snapshot JSON) remains uncommitted. Preserve it locally for provenance; do not edit the two input reviews. The allowlist has 13 files, slightly broader than a narrative-only plan so a future checkout retains the source hash gate and verified review outcomes. Any published evidence must be self-contained summaries, not links requiring excluded raw artifacts. This plan's implementation source/test/workflow changes are staged separately by their explicit package paths; never `git add .agents/plans/nightly-crash-harness-fix` recursively.

Before future staging, apply the following scanner to precisely that allowlist. A match FAILS the gate; the private corpus is intentionally excluded. The split-letter regex avoids matching its own pattern text. Add any newly observed identifier pattern during manual inspection; never redact evidence by making false claims. Literal portable $HOME and temporary-path variables are allowed, expanded home paths are not.

```sh
python3 - <<'PY_CLEAN'
from pathlib import Path
import re
p=Path('.agents/plans/nightly-crash-harness-fix')
keep=sorted(p.glob('[0-9][0-9]-*.md'))+[p/'research'/f for f in (
    'decision.md','requirements.md','experiments.md','verification-evidence.md','source-inventory.json',
    'plan-reviews/dispositions.md','plan-reviews/confirmation.md')]
assert len(keep)==13 and all(f.is_file() for f in keep)
pat=re.compile(r'/h[o]me/|/U[s]ers/|fi[l]e://|D[G]X(?:[ -]+S[p]ark)?|\bS[p]ark\b', re.I)
hits=[f'{f}:{i}: {line}' for f in keep for i,line in enumerate(f.read_text().splitlines(),1) if pat.search(line)]
assert not hits, '\n'.join(hits)
print('13 publishable plan files pass identifier scan')
PY_CLEAN
git diff --cached --check
```

Inspect `git diff --cached --name-only` to reject any staged plan path outside that allowlist; inspect the full staged diff for game/ROM names, offsets, hostnames and other private identifiers. Source-inventory stores repo-relative filenames and hashes only. Committed verification/confirmation summaries identify input/revised hashes, decisions, seat outcomes and limits without provider-home paths. No bn mutations or hub changes occur. The red baseline and all required batch negative controls are saved. Real CLI crash tests prove child progress and SIGKILL. A first continuous-SQLite lifecycle failure aborts after one counted attempt with invariant_failures=1 (the existing CLI failure sum is positive), skips recovery/matrix work and makes the CLI exit 1; its private injected-launcher test proves one spawn and cleanup. Both R2 coverage asserts remain and the deterministic helper proves local byte correctness. Feature-off behavior and public production interfaces remain unchanged, apart from harness reporting/CLI behavior. There is no meta/store durability fix or schema migration.

Run the later review-gauntlet against the implemented branch and disposition its findings. Preserve review evidence and give the operator the validated branch and exact test results. The completed independent plan reviews, fold and confirmation precede implementation; they do not replace the gauntlet.

Rollback: revert each affected harness/test commit, including the feature-gated pagestore seam and any harness CLI/reporting additions. There is no persisted product-data migration or feature-flag rollout. If reverting only one package, rerun dependent crash tests; do not leave tests calling a removed helper. The original nightly flakes may return after rollback, so report that loss of coverage.

Deferred product issues remain `snapshot-store-0vhg` and `snapshot-store-mlnm`. Do not close, repair or create duplicates in this PR. No open product decision needs Matt; environment and implementation failures have explicit technical gates above.
