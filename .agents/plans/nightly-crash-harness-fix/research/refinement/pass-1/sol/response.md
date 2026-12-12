The selected design covers A–D without requiring an architecture change. Two small corrections would make its verification and policy boundaries clearer.

| Requirement or policy | Plan location | Observable acceptance |
|---|---|---|
| **A: correct batch oracle, deterministic baseline repro, root decision, torn-batch detection** | 01: red proof, workload membership, oracle contract, required tests | Test-only change fails against unchanged verifier with exactly `256/257`; identical test passes after the fix. Root remains unchanged; leaves 1–256 form the cohort. Superseded timestamp groups pass; marker and partial-row corruption fail through recovery with the intended batch diagnostic. |
| **B: scenario in every repro command** | 03: formatter contract and unit tests | Ordinary, matrix and full-stack hints include canonical scenario names. Parsed commands preserve master seed, replay prefix, operation count and applicable failpoint; tests reach the same derived failing seed and delay. |
| **C: setup-relative timing, bounded readiness, seeded delay, useful kills and CI cost** | 02: timing table, parent lifecycle, reporting/tests; 05: timing evidence | Real CLI test records ten ready SQLite children, ten SIGKILL statuses and ten killed-after-ack cycles. Timeout, early exit and error paths reap children and report context. Default/matrix/full-stack policies remain explicit. Implementation records warm ten-/twenty-cycle SQLite and crash-smoke timings against existing budgets. |
| **D: deterministic GcHooks retry coverage** | 04: seam, exerciser, coverage assertions, isolated control | Capture an old live location, confirm its pack is absent, invoke the real retry routine and verify bytes. Both existing positive counter asserts remain. Isolated disabled mode produces zero retries; enabled mode produces verified probes and positive retries. Existing sabotage proof still passes. |
| **Production scope and deferred bugs** | 00: non-goals; 01: scope; 04: allowed seam | Diff contains harness/tests/workflow selection plus the justified feature-gated seam. No production read/update algorithm, schema or deferred durability issue changes. Feature-off builds pass. |
| **Application context and rollout** | 00: application context, risks and rollback | Preserve supplied context/digest; no compatibility migration or rollout flag. Rollback removes dependent seam references together and documents restored coverage gaps. |
| **Planning-only and panel requirements** | 00: review coverage; 05: execution boundary | Planning changes remain under the requested plan directory. Review artifacts establish three usable proposal/refinement seats, helper invocation with `--timeout 1800`, background polling, required retries/splits and evidence-backed dispositions. No planning commit, push, PR or implementation. |
| **Repository instructions, beans and clean-room policy** | 00: scope; 05: preparation and commits | Applicable instructions are recorded; no beans mutations or hub changes; committed artifacts contain no prohibited identifiers or private paths. Later authorized commits use the supplied identity without changing Git configuration. See finding 2. |
| **Runnable gates and handoff** | Package gates in 01–04; aggregate commands in 05 | External `CARGO_TARGET_DIR`; required PATH; passing fmt, feature-off/workspace checks, exact failpoints clippy/test gates, server GC-feature gates, small nightly commands and smaller GC profile. Exact tests execute rather than filter out or skip. Red evidence, commit boundaries, timings, risks and rollback instructions accompany results. |

**1. Improvement — explicitly test a torn first batch with no acknowledgments**

- **Plan location:** 01, `sqlite_batch_unacked_partial_rows_are_detected`.
- **Evidence/gap:** The oracle promises to catch a tear in the *first* unacknowledged batch. The test says to “repeat the subset mutation without appending a journal line,” which permits retaining an earlier acknowledged batch.
- **Implementer failure mode:** An earlier acknowledgment’s now-partial timestamp group rejects the fixture before cohort uniformity runs. The test passes even if the no-acknowledgment protection is missing.
- **Concrete correction:** Require this control to start from a complete, zero-batch fixture (`ops=0`), assert zero complete `batch_update` records, then update only 128 leaves without recording an acknowledgment. Require recovery to reject specifically through the nonuniform-cohort check. Retain the acknowledged partial-row control separately.

**2. Improvement — carry the beans prohibition explicitly into the execution handoff**

- **Plan location:** 05, preparation and later gauntlet instructions.
- **Evidence/gap:** The beans restriction is described as applying to “this planning session,” while the referenced gauntlet instructs its caller to follow issue-close and hub-sync instructions.
- **Implementer failure mode:** A later executor could treat generic skill instructions as authorization to mutate beans or a hub.
- **Concrete correction:** State in 05 that implementation and gauntlet must preserve the operator’s no-beans-mutations/no-hub-touch restriction unless the operator explicitly supersedes it. Read-only issue inspection remains permitted.

No architectural blocker is demonstrated by the supplied evidence.
