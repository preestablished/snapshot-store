# Refinement dispositions

Reviewed input: `research/refinement-packet.md`, SHA-256 `4d0887c2407dc6b5f3ec8824db37b5b6e03ac7bba1533055197049c0e5e27cf1`. All three seats received identical bytes in fresh CLI sessions. This ledger distinguishes repository facts from future implementation checks. Source remains ad82117.

## Sol

| Finding | Disposition | Evidence and plan correction |
|---|---|---|
| 1: first unacknowledged tear control may retain an old ack | Accepted | 01 now starts the control with a complete ops=0 fixture, asserts zero batch records and requires the distinct non-uniform-cohort diagnostic. No older timestamp group can mask it. |
| 2: beans prohibition must persist into execution/gauntlet | Accepted | 05 now prohibits bn mutations and hub changes through implementation and gauntlet unless explicitly superseded by the operator. Generic skill workflow text is not authorization. |

## Opus

| Finding | Disposition | Evidence and plan correction |
|---|---|---|
| F1 (blocking): uniformity can mask a broken per-ack check | Accepted, resolved in plan | 01 orders per-ack checks before uniformity, uses distinct diagnostics, requires diagnostic-specific controls, and adds uniform wrong-marker corruption that only the timestamp/marker check can reject. The no-ack control is also isolated as Sol requested. This changes tests/diagnostics, not the selected architecture. |
| F2: journal might remain buffered | Fact verified; small acceptance added | child.rs:58–74 already uses O_SYNC, writeln and flush per record. No writer behavior change is needed. 01 records the fact and asks a child-private second-handle visibility test. Package 01 already stops ignoring batch/journal errors. |
| F3: capture might deadlock on GC locks | Concern resolved by static evidence; extra barrier/timeout rejected | store/gc.rs:334 fires BeforeFinalize before acquiring sweep gate (341); caller 239–277 has materialized index entries and finished copying, without retained index guards. pagestore/ingest.rs:686–688 delegates pack_entries to index.rs:98–109, whose shard guards are scoped within the call. Normal AfterUnlink is post-gate at gc.rs:392–401. 04 records this boundary. A detached thread with recv_timeout cannot cancel a deadlock and adds choreography; no such fixture thread is needed. |
| F4: in-process run_child may exit or retain actors | Verified, no new wrapper needed | child.rs:101–127 and finite batch tail return normally; MetaDbInner::drop in meta/lib.rs:107–121 sends Shutdown and joins. 01 records this precondition. The actual red test still must produce 256/257, not an abort/build error. |
| F5: seed test/parser could drift | Accepted with smaller correction | 03 uses one small existing-semantics next-cycle-seed helper (no scheduler platform), and binary-only tests parse emitted run args with actual Cli::try_parse_from. Formatter visibility may be pub(crate), never an external public API. Prefix replay preserves original master RNG inputs. |
| F6: justify default policy with observed kills/completions | Partly accepted | 02 adds non-asserted default kill/completion fields and asks 25/200-cycle evidence. Default early-start crash coverage is retained; SQLite has the demonstrated expensive 257-create setup. Reject a new public failure-total category: the existing failure total plus `child lifecycle:` diagnostic preserves CLI exit semantics and makes unexpected nonzero default exits distinct. No scope expansion or timing change is authorized. |
| F7: warm-up alone could conceal a parked continuous loop | Accepted with deterministic test instead of a timing threshold | 02 reports post-ready ack totals without asserting them inside a fixed 249 ms window. A separate real-child process test uses --until-killed --ops 1, waits for at least two complete acks with a bound, then SIGKILLs/reaps. The existing CLI ten-cycle test exercises shared recovery. Requiring aggregate post-ready acks in ten random windows could flake on slower transactions and would revive the host-speed dependency; that threshold is rejected. |
| F8: PR feature runs duplicate meaningful tests | Accepted | 05 explicitly estimates roughly 30–60 seconds added local PR work across plain and failpoints runs, requires timing both full commands, and keeps both configurations/cycle counts. |
| F9: removing the dedicated racer may remove concurrent safety | Verified existing coverage; preserve it | gc_model/mod.rs:980–1052 already runs a byte-verifying reader during generated GC cases with prepared interleavings, then joins it and fails on reader errors. 04 explicitly preserves that mechanism. No extra 100–200-cycle race is needed. Only the dedicated coverage exerciser becomes deterministic. |
| F10: clean-room/beans acceptance | Accepted with precise check | 05 makes the no-mutation rule explicit and requires staged-diff/manual evidence inspection plus path scanning. Literal portable $HOME variables are allowed; expanded home paths are not. A hardware model supplied in a verbatim request is not a private hostname; implementation evidence uses neutral host wording. CLI logs/metadata are redacted with original hashes before plan evidence is committed later. |

## Grok

| Finding | Disposition | Evidence and plan correction |
|---|---|---|
| 1 (blocking): journal visibility | Verified/resolved as Opus F2 | child.rs:58–74 already flushes every O_SYNC record. 01 records that fact and a before-drop second-handle test; 02 publishes ready only after the checked flushed warm-up. No reliance on Drop or readiness fsync exists. |
| 2 (blocking): parent ops flag unconfirmed | Verified/resolved | main.rs:71–76 declares ops_per_cycle with #[arg(long)]; actual pristine run --help confirms --ops-per-cycle (baseline-run-help.txt). 03 records this and adds actual parser tests. No parent flag is added. |
| 3 (blocking): PageStore access from server unconfirmed | Verified/resolved | store/lib.rs:387 exposes pub fn pages(&self) -> &PageStore; existing external gc_model callers already use it. 04 records ex.store.pages().read_via_stale_loc_for_gc_test. No store forwarder is needed. |
| 4: exact set could be masked / root filtered away | Accepted | 01 selects ALL timestamp-matching experiment rows, then requires the exact leaf set. A root+leaves uniform 257-row synthetic group must fail before root control; marker/partial/zero-ack tests assert distinct counts/diagnostics, with prior ack lines removed from the synthetic partial control. |
| 5: capture fire site absent in packet | Verified/resolved | gc.rs:334 fires BeforeFinalize, before gate at 341 and repoint; 04 records this and requires captured victim-pack identity. No synthetic location or alternate capture needed. |
| 6: three hint sites / seed schedule / failpoint interaction | Accepted/verified | 03 requires shared formatter at every site, production seed helper and actual parser tests plus an rg inspection. main.rs:149–156 independently forwards failpoint and matrix_passes; harness loops do not make them exclusive. |
| 7: lifecycle, assertion inventory and setup-state controls | Accepted with scope precision | 02 preserves all existing assertions and DONE total_leaked_pages (already printed; no zero-leak assertion exists). It deletes PID-only reaping and adds a private typed lifecycle/verification error distinction so the first continuous-SQLite lifecycle failure aborts the run. 01 adds complete-ready/missing-leaf rejection and partial-no-ready/no-batch acceptance. 05 updates stale matrix comments to 15/750. |
| 8: isolated target must contain one test only | Accepted | gc_model has no #[test] functions today. 04 requires --list to show exactly one compiled gc_r2_retry test and no thread/3000-cycle fallback. |
| 9: durable red evidence sink | Already required; retained | 01 and 05 require revision, test-only diff, exact command, exit status and 256/257 transcript before fixes. Store clean portable evidence for the later PR body, never a red commit or private path. |

## Follow-up classification

The blocking packet gaps (flush, CLI flag, PageStore path) are now closed with definitive source/runtime-help evidence. Test isolation and diagnostics are corrected. The root-inclusive timestamp selection and fail-fast typed lifecycle error clarify material oracle/error semantics, so the revised complete snapshot goes to all three seats for **one focused follow-up** under the skill. No further loops are authorized; any unresolved material finding after that pass leaves the plan Blocked with an owner/action. Earlier findings and reports remain immutable evidence.

## Focused follow-up (single bounded pass)

Input SHA-256: `b395aca121cb1b4b76cf545ce80bb5ae8d690296d9cc6243e0e9cf9e0b6e1e6d` (`research/refinement-followup-packet.md`). All three receive the same revised complete plan and direct evidence for flush, CLI flags, public pages access and hook lock boundaries. Results live in refinement/followup-1.

### Sol

No remaining material findings. Its coverage summary confirms the oracle, lifecycle, reproduction, GC seam and handoff agree.

### Opus

| Remaining finding | Final disposition and exact local correction |
|---|---|
| 1: package-01 setup controls depend on a package-02 signal and lack filter-matching names | Accepted/resolved. 01 defines READY_FILE="child.ready" before 02, with manually marked fixture semantics. Tests are named sqlite_batch_ready_fixture_missing_leaf_is_detected and sqlite_batch_unready_partial_setup_passes; the first requires SQLite fixture incomplete. 02 publishes that same constant and its progress test checks the path. 00 A includes both controls. |
| 2: timeout-abort loop cannot be tested through hardcoded current_exe/30s | Accepted/resolved. 02 defines private ChildLauncher { program, ready_timeout } and private run_cycles_with. Production run_cycles supplies existing current_exe/30s; tests inject an exec-sleep script plus a short (~1s) bound and a spawn counter. The named readiness_lifecycle_error_aborts_continuous_run test requires one spawn, total=1, failure=1, matrix=0, cleanup. 00/05 define existing CLI nonzero exit semantics. No public API/environment override is added. |
| 3: direct GC invocation and one-test isolation need enforcement | Accepted/resolved. 04 explicitly calls run_gc_cycle directly, excluding TapeExec's reader-spawning GC-op path. 04/05 use a checked Python subprocess --list gate that requires exactly the expected test name and preserves cargo stderr/exit failure. The helper has no JoinHandle or racing fallback; generated-tape concurrency remains intact. |

These are concrete package sequencing, private test injection and executable gate corrections within the selected parent/test-helper ownership. They introduce no new product behavior or unresolved design choice. The corrected numbered files are the caller's local disposition after the final bounded review; no further panel loop is claimed or needed to specify these exact changes.

### Grok

One remaining finding: ChildLifecycle could leave the existing CLI failure sum zero. The final local Opus correction already specifies total_cycles=1, invariant_failures=1, matrix=0 and the existing nonzero CLI failure sum. Source main.rs:179–182 proves that this produces exit 1. We accept the need for explicit failure accounting and now also state that continuous-SQLite lifecycle errors return after the one reap without recovery or success counters; recovery runs only after a verified intentional SIGKILL. Default/failpoint recovery policies remain intact.

The suggested new lifecycle_failures public field and another main failure-sum term are rejected as unnecessary: the existing failure total plus typed private CycleError and `child lifecycle:` diagnostic provides the promised outcome with fewer reporting/API changes. The named injected-launcher test requires a positive exact existing sum, so this cannot silently become green. The timeout is short (~1s), without a tight duration assertion, to avoid a process-startup race in the test itself.

All other oracle, parser/repro and GC traces were confirmed. No architecture change or unresolved material finding remains after these concrete local dispositions.


## Closure

All three proposal seats, constructive refinements and the one focused follow-up completed through their subscription CLIs. One initial Grok proposal was unusable and its single corrected retry succeeded. No packet split, native fallback or usage-exhaustion substitution occurred. The selected architecture is unchanged. The final numbered documents include caller-verified local corrections after the focused packet; they are not claimed to have been resubmitted. Those corrections and final file hashes are recorded in final-snapshot.json and panel-ledger.md. No further review loop was run. All planning blockers are resolved; all implementation commands/tests remain future gates.
