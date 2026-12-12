The replay and deterministic-GC slice is not ready to hand to an implementer. Prefix math, the single `gc-test-hooks` seam, and the isolated exact-zero target match the source. Four execution gaps remain.

## Coverage

| Requirement | Plan | Observable acceptance | Status |
|---|---|---|---|
| B: scenario name on ordinary, matrix, and full-stack hints | 03 contract, `Scenario::as_str()`, all three `eprintln` sites | `repro_command_names_scenario_and_preserves_parameters`; `rg` of `repro:` / `repro_command`; lib+bin tests, feature on and off | Covered for the run hint |
| Master seed and prefix length (`--cycles k+1`, `--matrix-passes p+1`), no new seed mode | 03 `ReplayExtent` | `repro_prefix_preserves_failing_cycle_seed`; `Cli::try_parse_from` on the run vector | Run hint covered. Workload hint seed is not locked (finding 1) |
| Ops, explicit `--failpoint`, matrix failpoint kept out of the CLI flag | 03 contract | Table asserts explicit failpoint placement | Matrix **name** and inherited `FAILPOINTS` have no formatter field (finding 1) |
| Full-stack delay stays `StdRng::seed_from_u64(cycle_seed)` then `10..500` (`fullstack.rs:280`, `305–307`) | 03 | Full-stack format test must not use `cycle_seed ^ 0xdeadbeef` or `2..250` | Covered |
| Library delay draw stays `gen_range(2..250)` from `cycle_seed ^ 0xdeadbeef` (`harness.rs:248–249`) | 03, 05 “literal vectors” | Pin pristine literals, not a self-comparison | Capture command absent from the 05 block (finding 2) |
| Workload-only child hint: derived seed, `--ops`, `mktemp`, `--force-gc` for `gc-*` | 03 | Shell renderer described | Child argv is not parsed (finding 1) |
| D: one cfg-gated wrapper around `read_sealed_with_retry` | 04 seam | Pagestore error fixtures; feature-on server tests; workspace feature-off build | Call order and error variant underspecified (finding 3). No non-test check that the symbol is absent from a feature-off rlib |
| Stale probe at normal `AfterUnlink` after GC’s own invalidate (`gc.rs:399–401`), not `AfterRepoint` (`gc.rs:396`) | 04 steps 2–4 | Byte match plus `local_probes >= 1` | Covered |
| Both existing `GC_READ_RETRIES > 0` asserts stay; `cases >= 1000` stays; 2500×4 shards stay | 04 coverage; 05 hosted commands | `helper_delta >= local_probes && local_probes >= 1` at `r2_retry_path_exercised` and `prop_gc_safety_r1_completeness_and_read_r2`; mandatory `GC_PROP_CASES=1000` exact run | Those two sites covered. Third test and log token are not (finding 4) |
| Disabled delta 0 and enabled `global_delta == local_probes` in one isolated target | 04 `gc_r2_retry` | Python `--list` equals `r2_retry_hook_disabled_has_zero_retries: test`; `--test-threads=1` | Equality rule covered. Log line collides with `m7-evidence.sh` (finding 4) |
| Sabotage proof unchanged; generated-tape reader at `gc_model/mod.rs:980–1052` stays; 3000-cycle racer goes away | 04 | `negative_proof_unlink_before_repoint --exact` | Covered |
| `m7` first `GC_READ_RETRIES` line is a finished positive exercise (`scripts/m7-evidence.sh:64`) | 04 | Authoritative property line moved after the helper | Broken once `gc_r2_retry` shares the job log (finding 4) |
| CI/nightly gain `--test gc_r2_retry`; clippy already uses `--tests` with `gc-test-hooks` | 04, 05 | `GC_PROP_CASES=500` and `64` commands; five fresh processes stated in 04 prose | Commands covered. Five-process loop is prose only (accepted future gate, not a separate defect) |
| Sibling `control-plane` pin `ca9ee9048d7fca8eec5fe512011b011128e2b0c3` | 05 | `rev-parse` check; matches `ci.yaml` / `nightly.yaml` | Covered. Technical prerequisite, not a Matt question |
| 15 failpoints × 50 passes = 750 | `harness.rs:26–43` has 15 names; 05 comment update | Comment-only; counts unchanged | Covered |
| Feature-off workspace fmt/clippy/test and failpoints package gates | 05 | Same commands as `ci.yaml` | Covered |

Out of this slice: newline journal parser, ready-after-first-ack, pristine timestamps, continuous parent SIGKILL plus 120s watchdog, synchronized lifecycle events, finite default nonzero report-only. `05` only restates the continuous-SQLite abort rule.

## Findings

### 1. Blocker — workload seed and non-CLI hint inputs are not what the tests check

**Section:** `03-reproduction-commands.md`, Unit tests and acceptance.

**Evidence:** `run_cycles` draws a fresh `u64` per cycle (`harness.rs:136`, `163`, `193`) and the current hint passes that draw as `--seed` with `--cycles 1` (`harness.rs:176–180`). Parent ops are `--ops-per-cycle` (`main.rs:71–73`). The child spawn uses `--ops` (`harness.rs:288`) and arms `FAILPOINTS` only on the child (`harness.rs:296–301`). Recovery runs in the parent after that.

**Failure mode:** The named table locks the master seed on the run hint. `Cli::try_parse_from` is specified only for the run vector. The workload line can ship with `--seed <master>` and `--ops-per-cycle`. That replays the wrong child stream. The matrix failpoint name does not fit in `MatrixPrefix { failed_pass }` or `RunOptions.failpoint`, so it gets appended as `--failpoint` and arms the random prefix. A literal `FAILPOINTS=` on the `cargo run` line arms parent recovery; `spawn_child` only overrides the child.

**Correction:** Add formatter inputs that are not CLI flags: `diagnostic_failpoint: Option<&str>`, `failpoint_index: usize`, and `captured_failpoints: Option<&str>` read once in `main` before spawn. Extend `MatrixPrefix` with the index and name if that is the only way binary tests can construct the value.

Shell shape:

- Run/prefix hint: `cargo run -p snapstore-crash --no-default-features` plus `--features failpoints` only when that cfg is on, then `-- run ... --seed <master>`. Prefix `FAILPOINTS=<posix-quoted>` only when the captured parent value is `Some`. Omit it when absent. Do not print an empty assignment. Do not put the matrix failpoint in that assignment. Keep the matrix name in the diagnostic text and the cost `original_cycles + (p+1)*FAILPOINTS.len()` beside the hint.
- Workload hint: `dir=$(mktemp -d) &&` optional effective `FAILPOINTS=` (`{explicit}=panic` when `--failpoint` is set, otherwise the captured value) `cargo run ... -- child --dir "$dir" --seed <derived cycle_seed> --ops N --scenario S`, plus `--force-gc` only when the armed name starts with `gc-`. `"$dir"` stays double-quoted. Full-stack emits the run hint and derived seed only.

Acceptance fixture: a master whose first `next_cycle_seed` draw differs from the master. Assert the run hint seed is the master and `--cycles` is `k+1`, and the workload hint seed is the derived draw, subcommand `child`, and `--ops`. Parse both argv vectors with `Cli::try_parse_from`.

### 2. Important — pristine delay vectors are named and not produced

**Section:** `03` (`repro_prefix_preserves_failing_cycle_seed`) and `05` Timing and evidence.

**Evidence:** Library delay is one draw, `StdRng::seed_from_u64(cycle_seed ^ 0xdeadbeef)` then `gen_range(2u64..250)` (`harness.rs:248–249`). Full-stack is a different RNG (`fullstack.rs:280`, `305–307`). `05` says to capture literal seed/delay vectors “below” before any workload edit. The shell block that follows never prints a cycle seed or a delay. This seat cannot see `01`.

**Failure mode:** Package 03 is committed after the helper exists, so the test compares the helper to a copy of the formula. A later edit to the production draw still passes.

**Correction:** If `01` does not already store this, add it to `05` step 1 in the disposable `ad82117` archive only. One production function `library_kill_delay_ms(cycle_seed) -> u64` must be the only `2..250` site, used by `run_one_cycle` and the test. Before any harness edit, print and save, for master seeds `42` and `77777`, each prefix draw, the library delay, one full-stack `10..500` delay, and the matrix draw at pass `0` using `FAILPOINTS.len()`. The `03` test asserts those integers against that file.

### 3. Important — same-loc seam fixture can force a second retry implementation

**Section:** `04` Tests, gates and commit.

**Evidence:** On ENOENT, `read_sealed_with_retry` increments, then if the index still has the same `PageLoc` it returns `Err(StoreError::Io(NotFound))` (`ingest.rs:609–624`). If the index entry is gone it returns `Ok(None)` (`ingest.rs:614–616`). `read_record` does not take that path (`ingest.rs:824–830`).

**Failure mode:** “Repeat, then `remove_if_in_pack`, require `None`” is implemented without invalidate-and-delete. The file is still there, so the real helper returns `Some`. The implementer then special-cases `None` in the wrapper instead of calling `read_sealed_with_retry`. A unit assert that accepts `StoreError::Pack` also passes a wrapper that returns the first open error and never re-probes.

**Correction:** Error fixture order: ingest, rotate/seal, capture the real `PageLoc`, warm, `invalidate_pack_handle`, `delete_pack`, leave the index in place, call the seam, expect `Err(StoreError::Io)` with `ErrorKind::NotFound`. `None` fixture: the same sequence, then `remove_if_in_pack(hash, old_pack)`, then the seam, expect `Ok(None)`. State that manual invalidate is only legal in these pagestore fixtures. Next to the existing list gate, require the seam definition to sit under `#[cfg(any(test, feature = "gc-test-hooks"))]`. `cargo test` cannot see its absence, because `cfg(test)` turns the method back on.

### 4. Blocker — the zero-delta target and `m7`’s first-match cannot both be satisfied as written

**Section:** `04` Coverage asserts; `05` small nightly gates and the 1000-case command.

**Evidence:** `scripts/m7-evidence.sh:64` keeps the first line containing `GC_READ_RETRIES`. `04` says every such line must be a completed exercise with a positive helper delta, and also tells `r2_retry_hook_disabled_has_zero_retries` to require and record global delta `0`. `05` runs `--test gc_properties` and `--test gc_r2_retry` in one cargo invocation with `--nocapture`, and adds that pair to nightly. `deep_r2_coverage_is_deterministic` is a `gc_properties` test, so it shares the process-wide counter with the racing reader at `gc_model/mod.rs:980–1052`. The `==` check is specified only for the one-test target.

**Failure mode:** The disabled half logs `GC_READ_RETRIES ... 0` in the existing evidence style. That line is first in the combined job log, so `m7` records zero after a green run. The focused deep test copies `global_delta == local_probes` from the isolated test and flakes under nightly’s parallel `gc_properties` process when another case increments the counter inside the window.

**Correction:** `gc_r2_retry` logs `disabled_retry_delta` and `enabled_retry_delta` plus `local_probes`, and must not emit the substring `GC_READ_RETRIES`. In `gc_properties`, emit `GC_READ_RETRIES` only on a line written after a finished exercise that includes `local_probes>=1` and `helper_delta>=local_probes`. Leave `m7`’s first-match as it is. `deep_r2_coverage_is_deterministic` asserts `helper_delta >= local_probes && local_probes >= 1`. Exact `global_delta == local_probes` stays inside `r2_retry_hook_disabled_has_zero_retries` only. The five fresh processes and the one-time `GC_PROP_CASES=1000` exact property run stay future implementation gates.

## Preserved

Normal `AfterUnlink` is the probe point because `AfterRepoint` still has the old file (`gc.rs:396–401`), so a read there returns bytes without incrementing. `cfg(any(test, feature = "gc-test-hooks"))` is required for the server test to see the method; pagestore is a dependency, so `cfg(test)` alone is off. `read_record` is the right NotFound precondition because it does not bump `GC_READ_RETRIES`. Parallel `gc_properties` stays on `>=`; the isolated target stays on `==`. Prefix replay of the master stream stays the design. No Matt question in this slice.

Seat status: **Blocked**
