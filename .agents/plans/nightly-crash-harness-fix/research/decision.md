# Decision record

## Predeclared hard constraints
Planning only. A–D must all be executable. No production behavior changes; a strictly needed feature-gated test seam is permitted. No meta durability/sidecar fixes. No public verifier export merely for tests. Three usable proposals and refinements required; no substitution except explicit quota exhaustion. Seeded delay draw preserved. PR tests must demonstrate real child work. No speculative redesign.

## Predeclared criteria (each 1–5, equal weight)
1. Oracle soundness: no-crash 256/257 red proof; supersession safe; meaningful negative torn control.
2. Crash lifecycle and coverage: precise readiness, bounded wait, actual binary, exit handling, reproducible draws, real SIGKILL evidence.
3. Deterministic GC coverage: genuine ENOENT retry and byte verification, feature gating, no timing/global-counter false proof.
4. Small coherent boundaries: private harness helpers, few moving parts, no new production semantics or gratuitous public API.
5. Executability and cost: dependency-ordered packages, exact runnable feature/gates, honest timing budget and failure gates.

Criteria and constraints fixed before any proposal response. Selection completed after reading all three usable responses end to end.

## Source freshness and proposal completion

All source inventory hashes still match ad82117. User answers, hard constraints and criteria are unchanged. Additional pristine measurements corrected a factual cost input: FAILPOINTS has 15 entries and nightly ×50 means 750 matrix cases, not the workflow comment's nine/450. This changes no hard constraint, rollout policy or selection criterion; all three original packets remain immutable and the correction is included in refinement evidence. The dependency pin built successfully in an external pristine workspace. See experiments.md.

Usable proposals: Opus at proposals/pass-1/opus/response.md; Sol at proposals/pass-1/sol/response.md; Grok at proposals/grok-retry-1/grok/response.md. All share packet SHA-256 c30ac60fb6e68257e55dcc50f42553f296fea94f5d114476d7348ba8004a6ff1. The initial Grok transport-success response is **unusable**, not a completed proposal: it attempted the lead workflow rather than proposing. One corrected retry succeeded with no model-family/provider substitution. See proposals/contract-retry.md. No quota exhaustion or native replacement occurred.

## Comparison against predeclared criteria

Scores assess the proposed architecture and its correctable gaps, not provider reputation. All viable bases keep product paths untouched and can satisfy A–D after the explicit dispositions below. Proposals include unnecessary or unsuitable additions; those additions are not approved by transport success.

| Approach | Oracle soundness | Lifecycle/coverage | GC determinism | Small boundaries | Execution/cost | Total |
|---|---:|---:|---:|---:|---:|---:|
| Opus: fixed cohort/uniformity + finite larger ops + options-based child binary injection | 5 | 4 | 5 | 3 | 4 | 21 |
| Sol: parent-owned continuous child + warm-up readiness + CLI-driven tests | 4 | 5 | 5 | 4 | 4 | 22 |
| Grok: journaled dynamic cardinality + setup readiness + binary discovery + bounded repeated GC fixture | 3 | 3 | 4 | 3 | 3 | 16 |

Sol's lifecycle is the selected base: continuous parent-owned execution removes host-speed-dependent natural completion, and readiness after one journaled warm-up guarantees nonvacuous acknowledged crash checks. Its real-CLI integration tests avoid another public child-path option. The post-ready delay retains the existing seeded draw and default/matrix timing, keeping the expensive wait confined to the 200-cycle SQLite workload.

Useful adopted ideas: fixed leaf membership and unacknowledged uniformity from Opus; deterministic stale-location wrapper shared across the proposals; isolated single-test disabled/enabled counter control from Opus. The caller selected prefix replay of the original master seed, avoiding both proposed new seed/replay modes. All fit the same ownership: child setup/journal/readiness, parent process lifecycle, private scenario oracle, server-owned GC evidence.

## Rejected or narrowed ideas

- Reject a durability floor/fabricated future-ack validator. Scope A explicitly permits an empty timestamp set as superseded/rolled back; this PR does not fix or claim proof against the COMMIT-error acknowledgment issue.
- Reject Sol's new replay subcommand and Opus's cycle-seed/child-exe public options. Existing CLI prefix replay reaches the original seed with fewer modes; real CLI integration calls make current_exe correct.
- Reject finite large op counts as the primary coverage guarantee. They remain host-speed-sensitive; the continuous child mode has a clear parent owner and cannot naturally finish before the kill.
- Reject dynamically journaling successful setup cardinality and ignoring create failures. A shrunken fixture is a harness failure, not a smaller successful atomicity workload. The intended cohort is fixed at 256 leaves; the old journal schema is sufficient.
- Reject Grok's fallback executable path search and CARGO_BIN_EXE runtime assumption. Cargo's compile-time env! is available at the integration call site; executing that binary directly avoids stale feature/profile binaries.
- Reject raw SQL dev-dependency additions (rusqlite already exists normally), public Journal/verifier exports and extra broad meta tests.
- Reject racing readers, wider random delay tuning, repeated GC retry loops and lookup/open barriers on the hot path. A known one-cycle compaction fixture plus captured stale location tests the exact retry function without production-body edits or cross-thread barriers.
- Reject in-process exact-zero counter checks. The counter is global and other tests exercise it. One separate required-feature target with one test has exact attribution and cheap CI integration.

## Convergence and distinctness

The user fixes the timestamp, readiness and GcHooks axes, so all three naturally converge on those. They are not three wholly distinct architectures. They differ materially in lifecycle (continuous warm-up vs finite setup gate), executable ownership (CLI vs override vs discovery), oracle membership (fixed vs dynamic), reproduction API and negative-control isolation. A divergence pass would manufacture alternatives on already decided axes; none is needed under the skill's materially-identical rule. We retain all three usable independent designs and record convergence honestly.

## Remaining selection tradeoffs

Warm-up deliberately excludes SQLite setup/first-batch random kills while making every timed cycle check an acknowledgment. Default/failpoint early kills remain. Prefix repro may replay many earlier cycles; this is preferable to a new seed mode for this harness fix. The feature-gated GC seam bypasses get_batch's lookup prefix but calls its real retry function; normal reads and sabotage proof remain. No Matt decision is needed. All three constructive refinements completed; their source-verified corrections are recorded in refinement/dispositions.md. One focused three-seat follow-up now checks root-inclusive exact membership, isolated tests and typed fail-fast lifecycle handling before final artifact checks. The base and predeclared criteria remain unchanged.

## Final closure

All three initial refinements and the single focused follow-up completed. Source-verified dispositions in refinement/dispositions.md resolve all findings. Final local corrections pin package-01 readiness fixtures, private launcher injection, checked GC test isolation and explicit existing failure-sum accounting. No additional architecture was selected and no material issue remains unresolved. This was the pre-external-review closure. The revised plan status and confirmation are governed by the section below; implementation and its red/green gates remain unperformed.


## Independent review fold and focused confirmation

All 24 external findings were checked against current source at ad82117 and the exact input corpus hash (see plan-reviews/dispositions.md). The selected ownership remains unchanged. Adopt timestamp-aware pristine checks, newline-framed shared ack parsing with ready/zero-ack failure, finite readiness, expected-parent signaling/cap, observable ordered lifecycle tests, named failpoint exit validation, cached-fixture reuse, correct feature-specific shell-safe replay, GC-owned eviction and local/equality counter assertions, comparable warm baselines and a mandatory actual deep property pass.

Do not add a random 249 ms post-ready acknowledgment threshold: the real direct-child >=2-ack bounded test and deterministic event ordering provide evidence without imposing a storage-speed requirement. A ready kill alone is acknowledged coverage, not proof of an interrupted SQL statement. Keep warm-up as an explicit scope-C deviation. Do not add an ack durability floor: scope A permits empty timestamp groups and product issue 0vhg remains out of scope. Retain default unexpected nonzero exits as report-only with baseline/after counts, while malformed invocations in failpoint mode fail. Avoid a guessed exact three-pack invariant; derive and record the live old-pack capture set. The 13-file publishable plan allowlist keeps private raw research out of future commits. Future authorized execution commits/pushes the feature branch; Matt opens the PR. Current planning authorizes none of those operations.

Focused three-seat confirmation completed across two size-bounded slices (six usable CLI responses, no retries/replacements). See plan-reviews/confirmation.md for preserved raw verdicts, source-verified correction/rejection evidence and post-review changes. Local corrections include operation-specific journal framing that preserves non-batch replay, observer-only test grammar, explicit watchdog subprocess tests, exact-test count/evidence gates, literal baseline probes, complete replay context and isolated log-token ownership. All confirmed blockers are resolved; final plan status Ready. No new architecture or material policy choice requires Matt.
