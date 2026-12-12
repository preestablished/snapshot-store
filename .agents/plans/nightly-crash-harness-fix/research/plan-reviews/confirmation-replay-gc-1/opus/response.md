# Focused confirmation: replay (03), deterministic GC (04), shared handoff gates (05)

No tools were used. Nothing was implemented, and no Rust gate was run.

## Coverage map

| Requirement (source) | Plan location | Observable acceptance | Trace result |
|---|---|---|---|
| B: every printed repro names its scenario | 03 Selected contract, `Scenario::as_str`, shared `repro_command`; `rg` call-site check | Table test asserts the canonical scenario in ordinary, matrix and full-stack hints. All three `eprintln` sites route through the formatter. | Covered. The workload-only hint lacks test rows (F3). |
| B: the hint actually replays the failure | 03 master-seed prefix (`--cycles k+1` / `--matrix-passes p+1`), `next_cycle_seed` | `repro_prefix_preserves_failing_cycle_seed` and `Cli::try_parse_from` reach the same derived seed. | Source-consistent. harness.rs:136/163/193 draw exactly one master `u64` per cycle or case. Per-cycle RNGs are separate (harness.rs:248, fullstack.rs:280). Capture of the literal vectors is unspecified (F1). |
| B: preserve ops, explicit failpoint, build and FAILPOINTS | 03 contract bullets and shell renderer | Rows for both feature configurations; `/bin/sh` NUL-argv round-trip | Covered. main.rs:79 and 149–156 confirm failpoint and matrix are independent. |
| B: full-stack keeps its own delay formula | 03 Unit tests (fullstack.rs:280, 305–307) | Full-stack derived-seed test, with no XOR/2..250 applied | Covered. |
| D: deterministic retry via GcHooks | 04 Deterministic exerciser, steps 1–6, `BeforeFinalize` capture and `AfterUnlink` probe | Byte-equal `Some`, `local_probes>=1`, `helper_delta>=local_probes` at both sites | Source-consistent. gc.rs:334 runs before repoint, 399–401 invalidate, delete and fire. The `read_sealed_with_retry` ENOENT arm (ingest.rs:603–631) is the only success path for a stale location. |
| D: only one strictly needed seam | 04 Existing call path and allowed seam | `cfg(any(test, feature="gc-test-hooks"))`, no counter bump, no body change; pagestore None/NotFound unit tests | Justified. At `AfterUnlink` a fresh `get` reads the repointed location, and the retry re-probes the index, so index tampering cannot substitute. |
| D: keep both asserts | 04 Coverage asserts | Existing messages retained; deep branch always runs the helper | Covered. |
| D: cheap negative proof | 04 isolated `gc_r2_retry` target with required-features | Disabled delta 0; enabled `delta == local_probes`; checked `--list` gate for exactly one test | Covered and attributable, because a separate test binary is a separate process. |
| D: sabotage negative proof preserved | 04 last paragraph | `negative_proof_unlink_before_repoint` exact gate | Covered. |
| D: nightly evidence scraping | 04 (m7-evidence.sh:64 first-match ordering) | Completed-exercise line in the 1000-case log | Partially covered. The consumer's parsing is unverified (F5). |
| Gates: CI-equivalent and feature matrix | 05 Full CI-equivalent gates | Matches ci.yaml:40–63 and crash-smoke:79; `gc_r2_retry` added to the CI and nightly GC steps | Covered. Plain `--workspace` skips required-features targets. |
| Gates: small nightly and mandatory 1000-case deep pass | 05 Small nightly-equivalent gates | Exact commands, five fresh positive runs, completed-exercise line | Covered. A zero-test filter would pass silently (F2). |
| Counts, seeds, asserts unchanged; comments updated | 05 last paragraphs of the gate section | Hosted counts retained | Covered. The failpoint-count comment edit has no owning commit (F6). |

## Findings

**F1 — Medium — 05 Work order step 1 / 03 Unit tests (literal baseline vectors)**
- **Evidence/gap:** 03 requires pinning "literal baseline vectors captured before changes in 01". 05 step 1 says to capture "literal seed/delay vectors below", but no command, master seeds, vector lengths or storage location appear anywhere in 05.
- **Failure mode:** The implementer generates the literals from the refactored `next_cycle_seed`. The test then compares the helper with itself, which is exactly what 03 forbids, and a reordering in the elided harness.rs lines 120–161 goes undetected.
- **Correction:** In the pristine baseline archive, use a throwaway test or snippet that does not touch the requested checkout to record:
  - For masters 42 and 77777: the first `cycles + passes*FAILPOINTS.len()` values of `StdRng::seed_from_u64(m).gen::<u64>()`, using small cycles/passes such as 3 and 1.
  - Each value's `StdRng::seed_from_u64(s ^ 0xdeadbeef).gen_range(2u64..250)`.
  - The full-stack `StdRng::seed_from_u64(s).gen_range(10..500)`.

  Save the vectors in `research/experiments.md`, and have the 03 tests embed them verbatim.

**F2 — Medium — 04 Tests/gates and 05 Small nightly-equivalent gates (`--exact` commands)**
- **Evidence/gap:** The `--exact` gates are `r2_retry_path_exercised`, `deep_r2_coverage_is_deterministic`, `negative_proof_…`, the 1000-case property and the isolated test. libtest exits 0 with `running 0 tests` on a name mismatch. Only `gc_r2_retry` has a mechanical listing check. The rule "do not declare green on a filtered-out target" is prose only.
- **Failure mode:** A renamed or misspelled proposed test yields a silent green, including the mandatory 1000-case deep pass.
- **Correction:** Wrap each `--exact` gate so that it captures output with `set -o pipefail` and `tee` and requires `running 1 test` and `1 passed`. The existing Python `subprocess` pattern can be reused for this. For the 1000-case run, also require the completed-exercise `GC_READ_RETRIES` line.

**F3 — Medium — 03 Selected contract ("workload-only" hint) / Unit tests**
- **Evidence/gap:** The new `child … --scenario S` hint is a printed repro command, so requirement B demands a unit test for it. The 03 test table lists only run-command rows. The hint also needs a raw `"$d"` from the `mktemp -d` assignment, while the renderer single-quotes every untrusted argument.
- **Failure mode:** The renderer emits `--dir '$d'`, creating a literal directory named `$d`, or the `gc-*`/`--force-gc`/FAILPOINTS variant ships untested.
- **Correction:** Add table rows for default, sqlite-batch and one `gc-*` matrix workload hint. Parse each child argv with `Cli::try_parse_from` and assert scenario, seed, ops, `--force-gc` and the absence of `--until-killed`/`--parent-pid`. Run the `/bin/sh` round-trip on the rendered string and assert that `--dir` expands to the `mktemp` result, not the literal `$d`. Represent the dir as a distinct non-quoted shell-variable token in the argument vector.

**F4 — Low — 04 Deterministic exerciser step 6 (capture-set derivation)**
- **Evidence/gap:** `aggressive_opts` uses `rotate_active_first: true` (mod.rs:582), so GC seals the active pack inside `run_gc_cycle`. `sealed_pack_ids()` (ingest.rs:743) excludes the active pack. With ~4133-byte records and pack headers, 48 pages likely leave a non-empty active pack. "After rotation" is ambiguous.
- **Failure mode:** The expected set is computed before the cycle, the rotated pack fires an unexpected `BeforeFinalize`/`AfterUnlink`, and an equality assertion fails as a fixture error.
- **Correction:** Call `ex.store.pages().rotate_active()` before snapshotting `sealed_pack_ids()`, which makes GC's own rotate a no-op per ingest.rs:759–761. Then require the set of hooked packs to equal that snapshot exactly.

**F5 — Low — 04 Coverage asserts (m7-evidence.sh consumer)**
- **Evidence/gap:** Only the selection at m7-evidence.sh:64 was verified. How `retries` is parsed afterwards is not shown. The existing `r2_retry_path_exercised:` prefix contains the digit "2".
- **Failure mode:** The new line format breaks or misreports the scraped value without any gate noticing.
- **Correction:** Read the downstream use of `retries` and keep the new line parse-compatible, with the token first and the delta as the first integer after it. After the 1000-case run, apply the script's selection and parse logic to the saved log and record the extracted value.

**F6 — Low — 05 Small nightly-equivalent gates (failpoint-count comment)**
- **Evidence/gap:** "Update the stale nightly failpoint-count comments to 15 entries / 750 matrix cases" (nightly.yaml:16–18) is not assigned to any package commit. Step 5 has no commit.
- **Failure mode:** The edit is left uncommitted or lands as an unplanned extra commit.
- **Correction:** Assign it to the package 03 commit, which is crash-harness scoped, or to the 04 commit, which already edits nightly.yaml. Include it in that package's staged-path list.

## Not findings

These are already explicit or acknowledged:
- Prefix-replay cost and non-identical scheduling are explicitly accepted tradeoffs.
- Five-run repetition and the hosted 2500-case shards are explicit future gates.
- The M8 job limitation is acknowledged.
- Visibility of the pub(crate) formatter from the bin rests on 05's stated lib/bin dual compilation of the harness modules. If source shows main.rs consuming the lib crate instead, that is a source-drift stop under 05's inventory gate, not a plan defect.

**Seat status: Ready** for the replay, deterministic-GC and shared-gate slice. There are no true blockers; F1–F3 are recommended folds before implementation.
