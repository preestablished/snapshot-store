All acceptance below is proposed; no implementation or Rust gate execution is claimed.

| Explicit requirement | Plan location | Observable acceptance |
|---|---|---|
| Name the scenario in ordinary, matrix and full-stack repro hints | 03, selected contract and unit tests | All three call sites use the shared formatter; actual CLI parser tests accept each canonical scenario. |
| Replay the original seed stream | 03, prefix contract and seed tests | Original master seed, random-cycle prefix and matrix-pass prefix reach the original failing derived seed. Literal pristine vectors prevent a self-comparison-only test. |
| Preserve seeded delay behavior | 03, seed tests; 05, pristine evidence | Library XOR and `2..250` draw remain unchanged; full-stack retains direct cycle seeding and `10..500`. |
| Preserve operation budget, explicit failpoint and matrix semantics | 03, formatter contract | Parser tests verify `--ops-per-cycle`, original explicit failpoint, prefix lengths and matrix failpoint independence using actual `FAILPOINTS.len()`. |
| Preserve feature configuration and inherited failpoint settings | 03, originating-build contract | Feature-on/off cases retain their build selection; captured `FAILPOINTS` is reproduced, including absence, with explicit failpoint precedence. |
| Render runnable, safely quoted commands | 03, shell renderer and tests | Actual CLI parsing plus `/bin/sh` argv round trips preserve spaces, apostrophes and literal `$()` arguments. |
| Provide useful workload diagnostics without misrepresenting replay | 03, workload-only hint | Finite child command includes effective scenario, seed, operations and failpoint settings, creates a fresh temporary directory and is labeled as excluding kill/recovery. Full-stack emits its prefix command only. |
| Make R2 coverage deterministic through existing GcHooks | 04, deterministic exerciser | One synchronous GC cycle captures live old locations before finalize and probes matching packs after unlink; missing captures/hooks fail precisely. No racing-reader fallback remains in this exerciser. |
| Use only the strictly necessary existing-feature-gated pagestore seam | 04, allowed seam | One method directly invokes existing retry logic; feature-off compilation excludes it. No store forwarder, new feature or production read-body change is introduced. |
| Prove retry-path execution and byte correctness | 04, exerciser steps 3–5 | Old pack absence and direct-read ENOENT precede the stale-location call; returned bytes match the fixture. Local probe count advances only after verification. |
| Exercise production GC cache eviction | 04, exerciser and lock boundary | Server callback performs no manual invalidation. The stale precondition fails if an old cached handle remains usable. Callback-state locks are released before store reads. |
| Preserve both positive coverage assertions | 04, coverage assertions | Both call sites require `helper_delta >= local_probes >= 1` and retain their existing positive assertions/messages. Deep coverage always invokes the deterministic exercise. |
| Retain meaningful evidence scraping | 04, counter attribution; 05, deep gate | Every emitted `GC_READ_RETRIES` evidence line describes completed positive coverage; the mandatory deep run verifies the first-match scraper receives such a line. |
| Keep a deterministic negative control | 04, isolated target | Exactly one compiled test runs disabled then enabled fixtures, requiring zero retries when disabled and exact retry/probe equality when enabled; five fresh-process repetitions pass. |
| Preserve concurrent safety and sabotage proofs | 04, coverage and negative-proof sections | Generated-tape concurrent readers remain; `negative_proof_unlink_before_repoint` remains unchanged and passes. |
| Verify seam failure behavior | 04, pagestore tests | Separate fixtures prove missing-pack error propagation and `None` after index removal. |
| Integrate both GC targets into existing CI/nightly configuration | 04, control target; 05, gates | Existing feature forwarding is retained; both workflows run `gc_properties` and `gc_r2_retry`. Feature-on/off lint and test gates cover the change. |
| Preserve counts, assertions and seeds | 00, acceptance; 05, hosted acceptance | Nightly retains 1000 default cycles, 50 matrix passes, 200 SQLite cycles and four 2500-case GC shards. Smaller local profiles supplement them; one actual 1000-case property run is mandatory. |
| Carry the shared oracle/lifecycle contract | 00, acceptance; 05, work order and definition of done | Shared newline-valid acknowledgments, readiness after first ack, pristine timestamp checks, parent-death/watchdog behavior, synchronized events, real-binary evidence and finite-default report-only policy remain required. Detailed confirmation belongs to the other supplied slice. |
| Make implementation independently executable | 05, preparation, work order and gates | Pinned sibling dependency, external target directory, package order, commit boundaries, exact commands, evidence recording and failure conditions are explicit. The dependency is a technical prerequisite. |
| Account for CI cost and rollback | 03–04 rollback notes; 05, timing and rollback | Comparable pristine/modified timings are recorded; budget overruns trigger investigation without reduced coverage. Dependent tests and seam are reverted together. |
| Preserve planning and scope boundaries | 00; 05, execution policy and publication allowlist | No present source/Git/bn/publication action is authorized. Future implementation remains harness/test-only, excludes both deferred product issues and stages only explicitly allowed artifacts. |

No material findings after the coverage map.

Seat status: Ready for the supplied slice.
