| Explicit requirement | Plan location | Observable acceptance |
|---|---|---|
| Planning only; preserve scope and ownership | 00: scope, design, risks | Changes remain within the plan directory during planning; implementation remains unauthorized. Product fixes and additional seams remain excluded. |
| Deterministic pre-fix failure through the private recovery path | 01: red test | Test-only baseline change produces the required `256/257` failure with three complete acknowledgments; identical test passes after the fix. |
| Fixed leaf cohort, unchanged root, timestamp-scoped oracle | 01: workload and oracle contract | Exactly leaves 1–256 mutate; root remains pristine; nonempty timestamp groups require the exact cohort and marker. |
| Reject genuine tears without rejecting superseded batches | 01: required controls | Marker, membership, timestamp-only and first-unacknowledged tears fail through their specified diagnostics; superseded and uniform unjournaled batches pass. |
| Trust only complete acknowledgments; distinguish interrupted setup | 01: journal contract and fixture tests | Unterminated/malformed records never count; ready fixtures require valid acknowledgments; unready partial setup passes; ready incomplete setup fails. |
| Readiness before the unchanged seeded delay | 02: timing policy and parent lifecycle | Literal baseline delay vectors remain unchanged; actual transition events prove ready → delay → kill → wait. The warm-up timing deviation is explicitly acknowledged. |
| Real ongoing workload and meaningful kills | 02: executable conversion and acceptance | Real CLI completes ten verified killed-after-ack cycles; bounded direct-child test proves continued execution beyond `ops=1`. |
| Cleanup, reaping, parent disappearance and bounded lifetime | 02: lifetime and parent lifecycle | Error-path tests prove direct children are reaped; parent-death and PID-mismatch tests prove termination. Lifetime-cap acceptance needs clarification below. |
| Defined lifecycle failure and finite-exit policies | 02: parent lifecycle and finite exit contract | Continuous lifecycle failure aborts after one counted attempt and skips the matrix; finite recovery still runs; named panic evidence and report-only default exits are distinguished. |
| Preserve existing assertions, counts, seeds and CI budgets | 02: reporting/tests/gates; 05 excerpt | Existing integration assertions survive conversion; baseline/default samples retain 1000 cycles and seed 42; actual CI commands and warm timings are recorded without reducing counts. |
| Shared replay/GC handoff | 00 and supplied split contract | Original build/master seed, shell quoting, GC-owned eviction, local probes, isolated equality and mandatory deep run remain contractual. Detailed verification belongs to the other slice. |

1. **P2 — implementation clarification, not a blocker. Plan sections: 01 journal ownership; 02 direct-child tests.**  
   **Evidence/gap:** The plan specifies a private journal reader and `BatchAck` parser, while integration tests require “shared-parser-valid” acknowledgments. Integration tests cannot directly call private library helpers; the supplied plan does not specify their observation interface.  
   **Implementing-agent failure mode:** Expose the parser unnecessarily or silently duplicate recovery parsing.  
   **Minimal correction:** Explicitly give integration tests a local acknowledgment observer using the documented strict grammar, used solely for progress synchronization. Keep the shared production parser authoritative for recovery and DONE counters, with its existing malformed/tail controls.

2. **P2 — verification improvement, not a blocker. Plan section: 02 child lifetime and tests.**  
   **Evidence/gap:** The 120-second watchdog is an explicit safety contract, but the shorter-duration helper and subprocess tests are described as optional. Parent-death tests do not exercise watchdog expiry.  
   **Implementing-agent failure mode:** A missing or ineffective watchdog passes every mandatory lifecycle test.  
   **Minimal correction:** Require one `readiness_` subprocess test using the private shortened deadline: keep the supervising parent alive, require nonzero child exit with `continuous child lifetime cap exceeded`, then wait/reap it. Include it in both existing feature configurations. This is a future implementation gate; no executed result is asserted.

Seat status: **Ready** for the supplied slice.
