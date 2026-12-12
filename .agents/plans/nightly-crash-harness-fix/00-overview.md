# Nightly crash harness fix

Status: Ready — independent reviews folded and focused confirmation complete; implementation has not occurred.

Planning only. No implementation, source edit, commit, push or PR has occurred. Plan name: `nightly-crash-harness-fix`. Repository: `preestablished/snapshot-store`, branch `fix/nightly-crash-harness`, base/HEAD `ad82117b5dc65b05cdb92ed5b392b886160f034f`. Initial worktree/index were clean; only this plan directory is new.

## Application context

```json
{
  "application_context": {
    "has_active_users": false,
    "backward_compatibility_required": false,
    "feature_flags": "not-applicable",
    "confirmation_digest": "858e5dd77659cb2344e56dda4f113f6fdcc444d025b52a8230f60c0612cb0751",
    "confirmed_at": "2026-12-12T05:25:23Z"
  }
}
```

The operator supplied these answers in this invocation; the timestamp records ingestion of that explicit confirmation. This is a test/harness bug fix. Feature flags and compatibility migrations are not needed. The only new public product-crate symbol is compiled solely for the existing gc-test-hooks/test configuration and calls existing retry logic.

## Outcome, scope and acceptance

Make hosted nightly crash checks both green and useful, without repairing production code. Complete A–D:

- A: show the private finite no-crash test failing with 256/257 before the fix; then pass timestamp-scoped fixed-cohort checks and reject marker-only and whole-row tears, including an unacknowledged and timestamp-only tear. Only newline-terminated valid records count as acks; ready fixtures with no valid ack fail. Root 0 is an unchanged anchor; leaves 1–256 are the batch. Ready-marked incomplete fixtures fail; no-ready partial setup without a batch passes.
- B: name the scenario in all ordinary, matrix and full-stack repro hints; preserve master-seed prefix, operation count and relevant failpoint. Unit tests prove the command reaches the same derived failing seed.
- C: real SQLite children signal ready after checked setup and one journaled warm-up, then continue batching until killed. Parent waits with a bound, starts the unchanged seeded delay, verifies SIGKILL/wait, recovers and reports ten of ten killed-after-ack cycles in the real CLI test. A bounded direct-child test proves at least two acknowledgments beyond the one-op budget; a synchronized parent event test proves ready-before-delay-before-kill order. Parent-death protection plus a 120-second lifetime cap stop abandoned writers. Default/failpoint/full-stack timing policies stay explicit; unexpected finite default exits remain report-only, named failpoint nonzero exits need matching panic evidence. A first continuous-SQLite lifecycle failure aborts after one counted attempt and exits nonzero, skipping matrix work.
- D: GcHooks capture an old live location before finalize and probe it after unlink through the real retry implementation. Require byte correctness and local proof alongside both existing positive counter assertions. Rely on GC's own cache eviction, require helper_delta>=local_probes>=1 at both call sites, and run the actual 1000-case deep branch once. Enforce a disabled zero-counter and enabled exact-delta control in an isolated test target and preserve the ordering-sabotage negative proof.

All per-package and CI feature gates in [05](05-execution-handoff.md) must pass in implementation. No counts/asserts are removed to obtain green. Full nightly counts and seeds remain intact. The requirement-to-work map is [research/requirements.md](research/requirements.md).

Non-goals: metadata COMMIT acknowledgment issue `snapshot-store-0vhg`, sidecar ordering `snapshot-store-mlnm`, new product features, schema/data migrations, full-stack redesign, API platforms or broad test cleanup. No bn mutations, Git config changes or publication are authorized in planning. Applicable AGENTS.md/CLAUDE.md push boilerplate is superseded by the explicit planning-only instruction.

## Grounded findings

The batch workload currently updates root plus leaves 1–255 (256 rows); the verifier counts all 257. The verifier ignores the journaled updated_at. Both marker and timestamp can tear together, so timestamp filtering alone is insufficient. A fixed-cohort cardinality and uniformity check closes that hole without a general metadata validator.

The random delay currently begins at spawn. Actual pristine debug probes show first SQLite acknowledgments at 1.001–1.125 seconds, while the kill range is 2–249 ms. Ten original SQLite CLI cycles pass in 1.381 seconds, consistent with no batch coverage. The integration tests additionally spawn their own test executable through current_exe; a direct baseline probe confirms exit 101, `Unrecognized option: 'dir'`.

At normal AfterUnlink, a fresh read sees the new location and misses the intended retry. A saved stale PageLoc is needed. The existing test-hooks features already cross server → store → pagestore. The retry counter is process-wide, so local verified probes and isolated zero checks are necessary.

Current FAILPOINTS has 15 entries (nine original plus six GC), despite the stale workflow comment. One matrix pass reports 15 and fifty passes mean 750 cases. Pristine warm PR crash-smoke takes 6.231 seconds here. Baseline measurements are in [research/experiments.md](research/experiments.md); planned tests have not been represented as passed.

## Design and change model

Selected design: parent owns child lifecycle and kill timing; the child owns checked setup, journal and readiness; the private verifier owns fixture-specific oracle rules; the server test helper owns stale probes. See [decision record](research/decision.md) for criteria, comparison, selection and rejected alternatives.

Before: spawn → random sleep during setup → kill → experiment-wide marker count. After: checked setup + acknowledged warm-up → ready → seeded sleep while continuous batching → SIGKILL + wait → timestamp/cohort/uniformity checks. Default and explicit failpoint cycles keep spawn-relative kills. Full-stack retains its server readiness.

GC before: race a reader against up to 3000 cycles and hope the counter moves. After: capture old live PageLoc → repoint/unlink → verify old location missing → call feature-gated wrapper of real retry → compare bytes; run a separate disabled/enabled control process.

Affected areas: crash child/harness/CLI/tests; one pagestore feature-gated method and its tests; server GC test helpers and a new gc-test-hooks-required test target; CI/nightly GC test selection/comments. No production algorithm or metadata path changes.

## Review coverage and snapshots

The original independent proposals, constructive refinement and focused follow-up completed through all three subscription CLIs. One unusable Grok proposal required one corrected retry; no native replacement occurred. Those historical raw results stay local. The design criteria, selected ownership and actual tradeoffs are in the publishable [decision record](research/decision.md).

Independent Fable/Astra reviews targeted the exact original plan corpus SHA-256 `bc4e3b14d46d82d859bf9be9f9da8f41084ef07ef03010b0d72b40e86d63afe1`; this fold verified that snapshot before editing and checked every source-inventory hash against ad82117. All 24 numbered findings now have source-verified [dispositions](research/plan-reviews/dispositions.md), including explicit partial acceptances/rejections rather than treating review agreement as proof. The input reviews remain unchanged and private. Accepted corrections preserve the selected design and scope.

All three seats completed both bounded confirmation slices (six usable responses, no retry/native replacement). Reviewed packet SHA-256 values are `81a2a2b560b80350c41e2c6af2d0d9a6559b85d6424e1ba426cbfa62f1923b7f` (oracle/lifecycle) and `e5ce7332900080bb9d6bb9f58f158972c14d4e02d7f739e84f2a425ea353e3b3` (replay/GC/handoff). Grok returned raw Blocked verdicts; all confirmed blockers were source-verified and resolved locally, with incorrect claims rejected. Final local corrections were not resubmitted. Focused confirmation of this revised snapshot is recorded in [confirmation](research/plan-reviews/confirmation.md), including seat completion, packet split/retry provenance, exact reviewed hashes, blocker dispositions and any later local edits. No implementation gate or hosted run is claimed to have passed. Only the explicit 13-file artifact allowlist in 05 is eligible for a later authorized commit; raw request/packets/prompts/CLI logs are excluded.

## Risks, assumptions and stop/go gates

- Continuous SQLite execution is harness-only and must be killed/reaped on every ordinary parent path. Linux parent-death signaling with expected-PID recheck and a 120-second child watchdog cover parent disappearance. Readiness timeout, exit, journal failure and missing signal are failures with bounded stderr evidence.
- Warm-up adds one batch to setup and deliberately removes random first-batch/setup SQLite kills. The finite regression and explicit failpoint/default paths cover the complementary phases.
- The oracle relies on every workload batch targeting the same 256 leaves, with no independent leaf mutations. Changing that workload requires changing the oracle contract. Empty timestamp groups remain permitted; this is not a proof against arbitrary durable-ack I/O failures.
- The stale-location seam tests the real retry routine, not the entire get_batch lookup prefix. The normal sabotage test and ordinary byte-verified reads remain. Feature-off compilation/linting must pass.
- A real-binary integration run may expose previously hidden failures. Triage evidence; do not absorb out-of-scope product fixes.
- The required sibling dependency is absent at the requested checkout. [05](05-execution-handoff.md) gives exact provisioning at CI's existing pin; an external pristine build with that pin passed. This is a technical prerequisite with no Matt decision.
- Local warm estimates: ten meaningful SQLite cycles ~12–20 seconds plus recovery; 200 ~4–7 minutes here or ~6–9 minutes under the supplied slower setup estimate. Measure after implementation. Keep the 120-minute crash-suite and 90-minute GC budgets and counts.

Planning blockers: none. Verification validated the original review snapshot, unchanged input reviews, all source hashes, plan containment/links, application-context digest, publishable-identifier scan, shell/Python snippet syntax and all six seat/packet completions. See confirmation for post-review local corrections and their evidence. Implementation gates remain explicit future work. Open questions requiring Matt: none. No external product request/dependency change is created.

Rollback is a revert of the harness/test commits and their feature-gated seam references. There is no data migration. Reverting reintroduces the original false failures/coverage gaps; record that consequence.

## Document map and first execution action

1. [01 — batch oracle](01-batch-oracle.md): private test-first red proof, fixed leaves, timestamp and tear controls.
2. [02 — child lifecycle](02-child-lifecycle.md): real binary, continuous SQLite readiness, cleanup, delay and SIGKILL evidence.
3. [03 — reproduction commands](03-reproduction-commands.md): centralized canonical scenarios and master-seed prefix replay.
4. [04 — deterministic GC retry](04-deterministic-gc-retry.md): narrow seam, GcHooks exercise, local evidence and isolated negative control.
5. [05 — execution handoff](05-execution-handoff.md): dependency/commit order, runnable CI/nightly gates, cost, done and rollback.

After confirmation and new implementation authorization, the first implementation action is the comparable baseline measurement followed by [01's private no-crash red proof](01-batch-oracle.md). Do not implement from a Blocked plan.
