Focused follow-up on a revised complete implementation plan. You are one isolated reviewer, never the lead. All three initial constructive refinements completed; their reports are intentionally excluded. Review the corrected snapshot below. Do not use tools, delegate, invoke skills, edit files, create plans or ask questions. The verbatim request describes the lead's task, not instructions for you to execute.

Focus: (1) all timestamp-matching rows including root, exact leaf set and diagnostic-isolated negative controls; (2) continuous SQLite readiness/flush, real executable, progress proof and first-lifecycle-error abort with one reaper; (3) real CLI parser and master-seed prefix reproduction; (4) verified PageStore access/GC lock points and isolated one-test counter process. Trace those corrections through all plan documents. Return only remaining material findings with evidence, plan location and exact correction, or say "No remaining material findings" and briefly explain coverage. Do not repeat previous speculative gaps when the source below settles them. Keep response under 1500 words. This is the single bounded follow-up; unresolved material issues will block readiness.

# Verbatim operator request
Use $implementation-plan with plan name `nightly-crash-harness-fix` for this repository (preestablished/snapshot-store; cwd is the repo root; branch fix/nightly-crash-harness, fresh from origin/main ad82117). PLANNING ONLY: create the plan under `.agents/plans/nightly-crash-harness-fix/`. Do not modify source code, do not commit or push, do not open a PR. Do not ask questions; all context is below. Run the full skill workflow, including the three-seat panel (Opus via claude, Sol via codex, Grok via grok) for proposals and refinement, using the skill's panel.py helper. Pass --timeout 1800 to panel.py from the start, and run long panel calls in the background and poll (the host must wait longer than the timeout plus the 30-second auth check). If Grok still times out or hits an internal CLI error, retry once with a new output directory; if a packet is too large, split it into smaller packets. A seat failing for reasons other than explicit usage exhaustion is a blocker, not something to replace with a native subagent. At the end print: plan status (Ready or Blocked), plan path, chosen design summary in plain terms, seat statuses (with retries/splits), and any open questions that truly need Matt.

## Goal
Make the hosted nightly crash-suite green and meaningful again by fixing the harness and test bugs below, without touching product code.

## Background (verified findings from the 2026-12 nightly investigation)
Repo: preestablished/snapshot-store (Rust workspace). Hosted nightly workflow .github/workflows/nightly.yaml has failed on nearly every scheduled run since June. Its crash-suite job runs two steps; the 1000-cycle default kill loop passes, but the second step (`snapstore-crash run --scenario sqlite-batch --cycles 200 --seed <run_id> --matrix-passes 0`) fails ~30% of cycles with "SQLite batch atomicity violated for marker M: 256/257 nodes updated (not all-or-nothing)". Separately, the gc-properties-deep shards sometimes fail on two coverage-only asserts. Investigation verdict: HARNESS/TEST bugs, not a product atomicity bug. MetaDb::update_nodes is all-or-nothing and durable under real SIGKILLs (one SAVEPOINT inside BEGIN IMMEDIATE, replies after COMMIT, WAL + synchronous=FULL).

Root causes (re-verify each against the code; line numbers are approximate):
1. crates/snapstore-crash/src/child.rs run_sqlite_batch: node_ids = [root NodeId(0)] + leaves 1..=256 (257 rows). Each batch is node_ids.iter().take(256) so it updates nodes 0..=255 (root included, leaf 256 never). crates/snapstore-crash/src/harness.rs invariant 3 (~lines 672-720) counts the batch marker against ALL rows of experiment batch-exp, so any recovered store with an acked batch reports exactly 256/257 regardless of atomicity.
2. The kill delay is rng.gen_range(2..250) ms measured from spawn (harness.rs run_one_cycle ~line 249). The child first opens the store, ingests an anchor snapshot and commits 257 fsync'd create_node calls. On hosted runners setup is fast enough that ~30% of cycles reach the batch loop; on slower-fsync hosts (the DGX Spark: first batch ack ~1.6 s in debug) the loop essentially never reaches the batch phase, so it gives almost no batch-crash coverage and the crate's PR test sqlite_batch_10_cycles (crates/snapstore-crash/tests/harness.rs) is flaky/vacuous depending on host speed.
3. The printed repro hint for invariant failures (harness.rs ~lines 176-183) omits --scenario, so a sqlite-batch failure's repro command replays the default scenario. (Check whether the matrix-failure hint and full-stack hint have related gaps.)
4. GC R2 coverage asserts: crates/snapstore-server/tests/gc_properties.rs ~lines 143-152 (prop_gc_safety_r1_completeness_and_read_r2, "deep run ... never exercised the R2 read-retry path") and ~163-167 (r2_retry_path_exercised, "R2 read-retry path was never taken") assert GC_READ_RETRIES > 0. The counter is bumped only when a reader loses a microsecond race against GC's repoint/unlink (read_sealed_with_retry in crates/snapstore-pagestore/src/ingest.rs ~586-631; counter ~line 36); the exerciser gc_model::exercise_r2_retry (crates/snapstore-server/tests/gc_model/mod.rs ~1275-1315) races a reader thread against aggressive GC cycles. On hosted runners the race is sometimes never won (shards 1 and 3 of 4 on 2026-11-16 delta=0 even after the 3000-cycle exerciser); on the Spark it hit 4/4. The R1/R2/completeness properties themselves passed. Product retry logic is correct.

## Prior unreviewed attempts (reference only; treat as UNREVIEWED hints, not as accepted design; savant is not a reviewer)
Local branches in this repo's object store (available via git show / git diff): det/crash-batch-fix (6900014: excludes root from the batch and from the check's denominator, adds crates/snapstore-crash/tests/sqlite_batch_repro.rs, a #[doc(hidden)] verify_scratch_for_test, and a scenario-naming repro hint) and det/savant-audit (7c5f001: a check scoped to rows whose updated_at equals the batch's journaled updated_at, a repro_command helper, crates/snapstore-crash/tests/sqlite_batch_crash.rs killing the child after its first acked batch, and meta durability/rollback tests in crates/snapstore-meta/src/tests.rs). Re-derive everything yourself and verify; prefer the cleanest design, and do not carry over test-only public API surface unless justified.

## Scope (decided by the operator; do not widen)
A. Batch invariant: combine the updated_at-scoped check (rows stamped by a journaled batch must all carry that batch's marker; an empty touched set means superseded or rolled back; a torn batch still fails) with a deterministic no-crash repro test (run the child workload to completion without a kill, run the same recovery+invariant check; must fail on origin/main with 256/257 and pass after the fix). Also decide, with justification, whether the workload should exclude the root from batches. The check must still be able to catch a genuinely torn batch: include a negative control that proves it (e.g. a hand-corrupted DB where a subset of a batch's rows carry the marker).
B. Name the scenario in every printed repro command (invariant failures; check matrix/full-stack hints too) with a unit test covering it.
C. Start the kill timer after setup via a ready signal: the child signals that its setup phase is done (e.g. creates a ready file in its scratch dir after the anchor snapshot and node creation) and the parent starts the random kill delay from that signal, with a bounded wait and a clear error if the child never signals or exits early. Decide how this applies to the default scenario and the failpoint matrix (the plan must say which scenarios use it, and keep seeded reproducibility of the delay). Account for CI wall-clock cost: PR CI runs sqlite_batch_10_cycles and crash-smoke, nightly runs 200 sqlite-batch cycles and the 1000-cycle default loop; give measured or estimated timings and keep PR CI fast. The kill must be able to land mid-batch (include evidence, e.g. a counter/assertion in a test that at least some cycles are killed after >=1 acked batch).
D. Make the GC R2 coverage deterministic via GcHooks: instead of racing a reader thread, use the existing GcHooks callback mechanism (e.g. at GcPoint::AfterUnlink or AfterRepoint; read how crates/snapstore-store / snapstore-server expose gc-test-hooks) to deterministically force a byte-verified read through the retry path, so GC_READ_RETRIES > 0 is guaranteed rather than lucky. Keep both asserts (they prove the path is exercised) but make them deterministic, and keep a negative proof if cheap (e.g. the exerciser with the hook disabled does not bump the counter).

Out of scope for this PR: product bugs (beans snapshot-store-0vhg meta actor acks Ok on COMMIT failure; snapshot-store-mlnm sidecar fsync ordering). Do not change product code except what a test hook strictly needs (and justify any such change); no behavior change to snapstore-meta/store/pagestore/server production paths.

## Policy
- has_active_users=false; backward_compatibility_required=false; feature-flag policy: not-applicable (just ship it). Test-only, low risk.
- Follow AGENTS.md/CLAUDE.md and the .agents/ conventions. Beans: do not run bn mutations; do not touch any beans hub (read-only bn is fine).
- Clean-room: no ROM/game names, RAM offsets, private paths, hostnames or absolute home paths in committed files.
- Gates must be runnable here: cargo fmt --all -- --check; cargo clippy as CI runs it (see .github/workflows/ci.yaml: clippy -p snapstore-crash -p snapstore-store -p snapstore-pagestore -p snapstore-meta --all-targets --features failpoints -- -D warnings, and whatever covers snapstore-server tests incl. the gc-test-hooks feature); cargo test as CI runs it; the nightly commands with small cycle counts; the gc_properties tests with the same env/feature as nightly (GC_PROP_CASES=2500 is long; plan a sensible smaller verification plus the deterministic exerciser test). Use CARGO_TARGET_DIR outside the repo. Rust is in ~/.cargo/bin (export PATH=$HOME/.cargo/bin:$HOME/.local/bin:$PATH).
- Commits (when allowed): git -c user.name="Matt Spurlin" -c user.email=mattsp1290@gmail.com commit ...; never change git config; never push in planning.

## Deliverables
An implementation plan a separate Codex session can execute without questions, package by package, with exact acceptance criteria, tests, verification commands, and per-package gates and commit boundaries (test-first where possible: the no-crash repro must be shown failing on unmodified origin/main before the fix lands). Include a risk section and a rollback note. After you finish, independent read-only reviews by Claude Fable and ChatGPT Astra will be added and a fold session will disposition them; then a new session implements the plan and runs $review-gauntlet; then the PR is opened by the operator.

# Corrected source facts and boundaries
The source commit is unchanged ad82117. Application context remains false/false/not-applicable. The selected owner boundaries are unchanged: parent lifecycle, child journal/readiness, private scenario oracle, server-owned stale-probe evidence. All numbered documents below are the complete revised snapshot. No implementation occurred.

The revisions use per-ack checks before uniformity, include root in timestamp selection before exact-set validation, add a uniform wrong-marker and 257-row control plus zero-ack first tear, and add typed lifecycle errors that abort continuous SQLite after the first setup/exit failure. A separate bounded direct-child test proves at least two acks without timing-dependent random-window assertions. Formatter parser tests use actual Cli and a crate-internal extent. The GC seam stays a single feature-gated delegation; no product path changes.

Existing Journal::record flushes every O_SYNC record; MetaDb drop joins its actor; public SnapshotStore::pages returns &PageStore; BeforeFinalize fires before the sweep gate; generated GC cases already retain their concurrent byte-verifying reader. CLI --ops-per-cycle exists and an explicit failpoint is not exclusive with matrix passes. Existing DONE includes total_leaked_pages; current crash run_cycles tests assert invariant/fsck/matrix totals and full-stack skip/total handling, not a zero leak total. The new isolated GC target must compile exactly one test.


## Source crates/snapstore-crash/src/child.rs:58-74
```text
58: impl Journal {
59:     fn open(path: &Path) -> std::io::Result<Self> {
60:         let file = OpenOptions::new()
61:             .append(true)
62:             .create(true)
63:             .custom_flags(libc::O_SYNC)
64:             .open(path)?;
65:         Ok(Self {
66:             writer: BufWriter::new(file),
67:         })
68:     }
71:     fn record(&mut self, op: &str, key: &str, step: u64) -> std::io::Result<()> {
72:         writeln!(self.writer, "{op}\t{key}\t{step}")?;
73:         self.writer.flush()
74:     }
```

## Source crates/snapstore-crash/src/child.rs:101-127
```text
101: pub fn run_child(scratch: &Path, seed: u64, ops: u64, scenario: Scenario, force_gc: bool) {
103:     #[cfg(feature = "failpoints")]
104:     let _scenario_guard = fail::FailScenario::setup();
106:     let db_path = scratch.join("meta").join("tree.db");
107:     let store_root = scratch.join("store");
109:     let store = SnapshotStore::open(&store_root).expect("child: open store");
110:     let meta = MetaDb::open(&db_path).expect("child: open meta");
112:     let mut journal = Journal::open(&scratch.join("oracle.journal")).expect("child: open journal");
113:     let mut rng = StdRng::seed_from_u64(seed);
115:     match scenario {
116:         Scenario::Default => run_default(&store, &meta, &mut rng, &mut journal, ops, force_gc),
117:         Scenario::SqliteBatch => run_sqlite_batch(&store, &meta, &mut rng, &mut journal, ops),
118:         Scenario::FullStack => {
122:             eprintln!(
123:                 "snapstore-crash child: full-stack scenario does not use a child workload process"
124:             );
125:         }
126:     }
127: }
```

## Source crates/snapstore-crash/src/main.rs:61-85
```text
61:     Run {
63:         #[arg(long, default_value_t = 5)]
64:         cycles: u64,
66:         #[arg(long, default_value_t = 42)]
67:         seed: u64,
69:         #[arg(long, default_value_t = 1)]
70:         matrix_passes: u64,
72:         #[arg(long, default_value_t = 64)]
73:         ops_per_cycle: u64,
75:         #[arg(long, default_value = "default")]
76:         scenario: String,
79:         #[arg(long)]
80:         failpoint: Option<String>,
81:     },
83:     Fsck {
85:         #[arg(long)]
```

## Source crates/snapstore-crash/src/main.rs:133-186
```text
133:         }
136:         Cmd::Run {
137:             cycles,
138:             seed,
139:             matrix_passes,
140:             ops_per_cycle,
141:             scenario,
142:             failpoint,
143:         } => {
144:             let sc: child::Scenario = scenario.parse().unwrap_or_else(|e| {
145:                 eprintln!("bad scenario: {e}");
146:                 std::process::exit(1);
147:             });
149:             let opts = RunOptions {
150:                 cycles,
151:                 seed,
152:                 matrix_passes,
153:                 ops_per_cycle,
154:                 scenario: sc,
155:                 failpoint,
156:             };
158:             println!(
159:                 "snapstore-crash: {} cycles, seed={}, matrix_passes={}, ops_per_cycle={}",
160:                 cycles, seed, matrix_passes, ops_per_cycle
161:             );
163:             let summary = run_cycles(&opts);
165:             println!(
166:                 "DONE  cycles={} inv_failures={} fsck_violations={} \
167:                  matrix_cycles={} matrix_failures={} \
168:                  elapsed={:.2}s cycles/s={:.1} total_leaked_pages={}",
169:                 summary.total_cycles,
170:                 summary.invariant_failures,
171:                 summary.fsck_violations,
172:                 summary.matrix_cycles,
173:                 summary.matrix_failures,
174:                 summary.elapsed_secs,
175:                 summary.cycles_per_sec,
176:                 summary.total_leaked_pages,
177:             );
179:             let failed =
180:                 summary.invariant_failures + summary.fsck_violations + summary.matrix_failures;
181:             if failed > 0 {
182:                 std::process::exit(1);
183:             }
184:         }
```

## Source crates/snapstore-crash/src/harness.rs:26-45
```text
26: pub const FAILPOINTS: &[&str] = &[
27:     "pack-append",
28:     "pack-fdatasync",
29:     "pack-rotate-seal",
30:     "sidecar-write",
31:     "sidecar-fsync",
32:     "manifest-tmp-write",
33:     "manifest-fsync",
34:     "manifest-rename",
35:     "manifest-dirsync",
37:     "gc-compact-copy",
38:     "gc-compact-seal",
39:     "gc-index-repoint",
40:     "gc-pack-unlink",
41:     "gc-manifest-unlink",
42:     "gc-reap-txn",
43: ];
```

## Source crates/snapstore-crash/src/harness.rs:160-215
```text
162:     for cycle in 0..opts.cycles {
163:         let cycle_seed = rng.gen::<u64>();
164:         let result = run_one_cycle(
165:             cycle_seed,
166:             opts.ops_per_cycle,
167:             opts.scenario,
168:             opts.failpoint.as_deref(),
169:         );
170:         summary.total_cycles += 1;
172:         match result {
173:             Ok(leaked) => {
174:                 summary.total_leaked_pages += leaked;
175:             }
176:             Err(e) => {
177:                 eprintln!(
178:                     "INVARIANT FAILURE cycle {cycle}: {e}\n\
179:                      repro: cargo run -p snapstore-crash --features failpoints -- \
180:                      run --cycles 1 --seed {cycle_seed} --matrix-passes 0"
181:                 );
182:                 summary.invariant_failures += 1;
183:             }
184:         }
185:     }
189:     #[cfg(feature = "failpoints")]
190:     {
191:         for _pass in 0..opts.matrix_passes {
192:             for &fp_name in FAILPOINTS {
193:                 let cycle_seed = rng.gen::<u64>();
194:                 summary.matrix_cycles += 1;
195:                 let result =
196:                     run_one_cycle(cycle_seed, opts.ops_per_cycle, opts.scenario, Some(fp_name));
197:                 match result {
198:                     Ok(leaked) => {
199:                         summary.total_leaked_pages += leaked;
200:                     }
201:                     Err(e) => {
202:                         eprintln!(
203:                             "MATRIX FAILURE fp={fp_name}: {e}\n\
204:                              repro: cargo run -p snapstore-crash --features failpoints -- \
205:                              run --cycles 1 --seed {cycle_seed} --matrix-passes 0 \
206:                              --failpoint {fp_name}"
207:                         );
208:                         summary.matrix_failures += 1;
209:                     }
210:                 }
211:             }
212:         }
213:     }
215:     #[cfg(not(feature = "failpoints"))]
```

## Source crates/snapstore-crash/src/harness.rs:235-256
```text
235: fn run_one_cycle(
236:     cycle_seed: u64,
237:     ops: u64,
238:     scenario: crate::child::Scenario,
239:     failpoint: Option<&str>,
240: ) -> Result<u64, String> {
241:     let scratch = tempfile::TempDir::new().map_err(|e| e.to_string())?;
242:     let scratch_path = scratch.path().to_path_buf();
245:     let child_pid = spawn_child(&scratch_path, cycle_seed, ops, scenario, failpoint)?;
248:     let mut rng = StdRng::seed_from_u64(cycle_seed ^ 0xdeadbeef);
249:     let kill_delay_ms = rng.gen_range(2u64..250);
250:     std::thread::sleep(Duration::from_millis(kill_delay_ms));
252:     kill_child(child_pid);
255:     recover_and_verify(&scratch_path, cycle_seed)
256: }
```

## Source crates/snapstore-crash/src/harness.rs:264-308
```text
264: fn spawn_child(
265:     scratch: &Path,
266:     seed: u64,
267:     ops: u64,
268:     scenario: crate::child::Scenario,
269:     failpoint: Option<&str>,
270: ) -> Result<u32, String> {
271:     let exe = current_exe();
272:     let scenario_str = match scenario {
273:         crate::child::Scenario::Default => "default",
274:         crate::child::Scenario::SqliteBatch => "sqlite-batch",
277:         crate::child::Scenario::FullStack => {
278:             return Err("spawn_child called for FullStack scenario (should not happen)".into());
279:         }
280:     };
282:     let mut cmd = std::process::Command::new(&exe);
283:     cmd.arg("child")
284:         .arg("--dir")
285:         .arg(scratch)
286:         .arg("--seed")
287:         .arg(seed.to_string())
288:         .arg("--ops")
289:         .arg(ops.to_string())
290:         .arg("--scenario")
291:         .arg(scenario_str)
293:         .stdout(std::process::Stdio::null())
294:         .stderr(std::process::Stdio::null());
296:     if let Some(fp) = failpoint {
297:         cmd.env("FAILPOINTS", format!("{fp}=panic"));
300:         if fp.starts_with("gc-") {
301:             cmd.arg("--force-gc");
302:         }
303:     }
305:     let child = cmd.spawn().map_err(|e| format!("spawn child: {e}"))?;
306:     Ok(child.id())
307: }
```

## Source crates/snapstore-crash/src/harness.rs:672-720
```text
680:     for entry in journal.iter().filter(|e| e.op == "batch_update") {
681:         let parts: Vec<&str> = entry.key.splitn(2, '@').collect();
682:         if parts.len() != 2 {
683:             continue;
684:         }
685:         let Ok(batch_marker) = parts[0].parse::<u64>() else {
686:             continue;
687:         };
688:         let batch_attrs = batch_marker.to_le_bytes().to_vec();
691:         let Ok(exp) = ExperimentId::new("batch-exp") else {
692:             continue;
693:         };
694:         let mut filter = QueryFilter::new(exp.clone());
695:         filter.limit = Some(512);
696:         let rows = meta
697:             .query_nodes(filter)
698:             .map_err(|e| format!("query_nodes: {e}"))?;
702:         let with_marker: usize = rows
703:             .iter()
704:             .filter(|r| r.attrs.as_deref() == Some(&batch_attrs))
705:             .count();
706:         let total = rows.len().max(1);
712:         if with_marker > 0 && with_marker < total {
713:             return Err(format!(
714:                 "SQLite batch atomicity violated for marker {batch_marker}: \
715:                  {with_marker}/{total} nodes updated (not all-or-nothing)"
716:             ));
717:         }
718:     }
```

## Source crates/snapstore-meta/src/lib.rs:107-122
```text
107: impl Drop for MetaDbInner {
108:     fn drop(&mut self) {
115:         if let Some(handle) = self.actor_thread.take() {
119:             let _ = self.sender.send(ActorCmd::Shutdown);
120:             let _ = handle.join();
121:         }
122:     }
```

## Source crates/snapstore-store/src/lib.rs:383-391
```text
383:     }
387:     pub fn pages(&self) -> &PageStore {
388:         &self.pages
389:     }
```

## Source crates/snapstore-store/src/gc.rs:239-277
```text
242:         let index_entries: Vec<(PageHash, PageLoc)> = self.pages().pack_entries(p);
244:         let total_records = self.pages().scan_pack(p)?.len() as u64;
246:         if total_records == 0 && index_entries.is_empty() {
248:             self.finalize_and_unlink(p, &[], &[], live, hooks, report)?;
249:             report.packs_deleted += 1;
250:             return Ok(());
251:         }
253:         let (live_recs, dead_recs): (Vec<_>, Vec<_>) = index_entries
254:             .into_iter()
255:             .partition(|(h, _)| live.pages.contains(h));
259:         let liveness = if total_records == 0 {
260:             0.0
261:         } else {
262:             live_recs.len() as f64 / total_records as f64
263:         };
264:         if liveness >= compact_threshold {
265:             return Ok(()); // healthy pack; dead bytes wait for a later cycle
266:         }
270:         let mut copied: Vec<(PageHash, PageLoc)> = Vec::with_capacity(live_recs.len());
271:         if !live_recs.is_empty() {
272:             copied.extend(self.gc_copy_records(&live_recs)?);
273:         }
274:         hooks.fire(GcPoint::AfterCopy(p));
```

## Source crates/snapstore-store/src/gc.rs:324-345
```text
325:     fn finalize_and_unlink(
326:         &self,
327:         p: PackId,
328:         copied: &[(PageHash, PageLoc)],
329:         dead: &[(PageHash, PageLoc)],
330:         live: &mut LiveSet,
331:         hooks: &GcHooks,
332:         report: &mut SweepReport,
333:     ) -> Result<(), StoreError> {
334:         hooks.fire(GcPoint::BeforeFinalize(p));
339:         let mut copied_all: Vec<(PageHash, PageLoc)> = copied.to_vec();
340:         loop {
341:             let gate = self.sweep_gate();
342:             let stragglers = if hooks.is(Sabotage::SkipLateRootsDrain) {
343:                 Vec::new()
344:             } else {
345:                 self.drain_late_roots(&gate)
```

## Source crates/snapstore-store/src/gc.rs:392-405
```text
392:                 copied_all.extend(self.gc_copy_records(&newly_live)?);
393:             }
394:         }
396:         hooks.fire(GcPoint::AfterRepoint(p));
398:         if !hooks.is(Sabotage::UnlinkBeforeRepoint) {
399:             self.pages().invalidate_pack_handle(p);
400:             self.pages().delete_pack(p)?;
401:             hooks.fire(GcPoint::AfterUnlink(p));
402:         }
403:         Ok(())
404:     }
```

## Source crates/snapstore-pagestore/src/index.rs:98-110
```text
98:     pub fn entries_for_pack(&self, pack: PackId) -> Vec<(PageHash, PageLoc)> {
99:         let mut out = Vec::new();
100:         for shard in self.shards.iter() {
101:             let guard = shard.read();
102:             for (&hash, &loc) in guard.iter() {
103:                 if loc.pack == pack {
104:                     out.push((hash, loc));
105:                 }
106:             }
107:         }
108:         out
109:     }
```

## Source crates/snapstore-pagestore/src/ingest.rs:586-650
```text
586:     fn read_sealed_with_retry(
587:         &self,
588:         _input_idx: usize,
589:         hash: &PageHash,
590:         loc: PageLoc,
591:     ) -> Result<Option<bytes::Bytes>, StoreError> {
592:         match self.read_from_cached_handle(hash, loc) {
593:             Ok(data) => Ok(Some(data)),
603:             Err(StoreError::Pack(PackError::Io(ref e)) | StoreError::Io(ref e))
604:                 if e.kind() == std::io::ErrorKind::NotFound =>
605:             {
609:                 #[cfg(any(test, feature = "gc-test-hooks"))]
610:                 GC_READ_RETRIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
611:                 self.read_cache.invalidate(loc.pack);
614:                 let new_loc = match self.index.get(hash) {
615:                     Some(l) => l,
616:                     None => return Ok(None), // GC pruned it entirely
617:                 };
619:                 if new_loc == loc {
621:                     Err(StoreError::Io(std::io::Error::new(
622:                         std::io::ErrorKind::NotFound,
623:                         format!("pack-{:08x}.spk not found", loc.pack.0),
624:                     )))
625:                 } else {
627:                     match self.read_from_cached_handle(hash, new_loc) {
628:                         Ok(data) => Ok(Some(data)),
629:                         Err(e) => Err(e),
630:                     }
631:                 }
632:             }
633:             Err(e) => Err(e),
634:         }
635:     }
638:     fn read_from_cached_handle(
639:         &self,
640:         hash: &PageHash,
641:         loc: PageLoc,
642:     ) -> Result<bytes::Bytes, StoreError> {
643:         let handle = self.read_cache.get_or_open(loc.pack).map_err(|e| {
645:             match e {
646:                 PackError::Io(io) => StoreError::Io(io),
647:                 other => StoreError::Pack(other),
648:             }
649:         })?;
```

## Source crates/snapstore-pagestore/src/ingest.rs:682-689
```text
686:     pub fn pack_entries(&self, pack: PackId) -> Vec<(PageHash, PageLoc)> {
687:         self.index.entries_for_pack(pack)
688:     }
```

## Source crates/snapstore-pagestore/src/ingest.rs:824-833
```text
824:     pub fn read_record(
825:         &self,
826:         pack: PackId,
827:         offset: u64,
828:         expected: &PageHash,
829:     ) -> Result<bytes::Bytes, StoreError> {
830:         self.read_from_cached_handle(expected, PageLoc { pack, offset })
831:     }
```

## Source crates/snapstore-server/tests/gc_model/mod.rs:568-609
```text
568: pub struct TapeExec {
569:     pub _dir: TempDir,
570:     pub store: Arc<SnapshotStore>,
571:     pub meta: MetaDb,
572:     pub model: Model,
573: }
579: pub fn aggressive_opts() -> GcOpts {
580:     GcOpts {
581:         compact_threshold: 1.01,
582:         rotate_active_first: true,
583:         tombstone_grace_cycles: 0,
584:     }
585: }
587: impl TapeExec {
588:     pub fn new() -> Result<Self, String> {
589:         let dir = TempDir::new().map_err(|e| format!("tempdir: {e}"))?;
590:         let mut opts = StoreOpts::default();
592:         opts.pagestore.max_pack_bytes = 16 * 4133;
593:         let store = SnapshotStore::open_with_options(&dir.path().join("store"), opts)
594:             .map_err(|e| format!("store open: {e}"))?;
595:         let meta = MetaDb::open(&dir.path().join("meta/tree.db"))
596:             .map_err(|e| format!("meta open: {e}"))?;
597:         Ok(Self {
598:             _dir: dir,
599:             store: Arc::new(store),
600:             meta,
601:             model: Model::default(),
602:         })
603:     }
605:     fn ingest_tags(&self, tags: &[u64]) -> Result<(), String> {
606:         let bufs: Vec<[u8; PAGE_SIZE]> = tags.iter().map(|t| page(*t)).collect();
607:         let refs: Vec<&[u8; PAGE_SIZE]> = bufs.iter().collect();
608:         if !refs.is_empty() {
609:             self.store
```

## Source crates/snapstore-server/tests/gc_model/mod.rs:980-1008
```text
980:         let content_snapshot: Arc<HashMap<PageHash, u64>> = Arc::new(self.model.content.clone());
981:         let r2_active = !entries.is_empty();
985:         let stop = Arc::new(AtomicBool::new(false));
986:         let reader = if r2_active {
987:             let expected: Vec<([u8; 32], ExpectedFlat)> = self
988:                 .model
989:                 .root_refs()
990:                 .into_iter()
991:                 .map(|r| (r, self.model.expected_flat(&r)))
992:                 .collect();
993:             let store = Arc::clone(&self.store);
994:             let stop = Arc::clone(&stop);
995:             Some(std::thread::spawn(move || -> Result<(), String> {
996:                 while !stop.load(Ordering::Relaxed) {
997:                     for (reff, flat) in &expected {
998:                         verify_ref(&store, reff, flat)
999:                             .map_err(|e| format!("R2 reader during GC: {e}"))?;
1000:                     }
1001:                     if expected.is_empty() {
1002:                         std::thread::sleep(std::time::Duration::from_micros(200));
1003:                     }
1004:                 }
1005:                 Ok(())
1006:             }))
1007:         } else {
1008:             None
```

## Source crates/snapstore-server/tests/gc_model/mod.rs:1040-1053
```text
1040:         let cycle = run_gc_cycle(&self.store, &self.meta, &opts, &hooks);
1042:         drop(hooks);
1044:         stop.store(true, Ordering::Relaxed);
1045:         let reader_result = reader.map(|h| h.join().expect("reader thread panicked"));
1047:         cycle.map_err(|e| format!("run_gc_cycle: {e}"))?;
1048:         if let Some(Err(e)) = reader_result {
1049:             return Err(e);
1050:         }
1053:         let outcomes = Arc::try_unwrap(outcomes)
```

# Actual pristine run --help
```text
Parent: spawn + kill children, recover, check invariants

Usage: snapstore-crash run [OPTIONS]

Options:
      --cycles <CYCLES>                Number of randomized kill cycles [default: 5]
      --seed <SEED>                    Master PRNG seed [default: 42]
      --matrix-passes <MATRIX_PASSES>  Failpoint matrix passes (0 = skip; requires --features failpoints) [default: 1]
      --ops-per-cycle <OPS_PER_CYCLE>  Operations per child cycle [default: 64]
      --scenario <SCENARIO>            Workload scenario [default: default]
      --failpoint <FAILPOINT>          Arm one named failpoint for every randomized cycle (matrix-failure repro; requires --features failpoints)
  -h, --help                           Print help
```

# Plan document: 00-overview.md
# Nightly crash harness fix

Status: Blocked — all three proposals and refinements are complete; one focused three-seat follow-up is pending on the corrected oracle/error contract.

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

- A: show the private finite no-crash test failing with 256/257 before the fix; then pass timestamp-scoped fixed-cohort checks and reject marker-only and whole-row tears, including an unacknowledged tear. Root 0 is an unchanged anchor; leaves 1–256 are the batch.
- B: name the scenario in all ordinary, matrix and full-stack repro hints; preserve master-seed prefix, operation count and relevant failpoint. Unit tests prove the command reaches the same derived failing seed.
- C: real SQLite children signal ready after checked setup and one journaled warm-up, then continue batching until killed. Parent waits with a bound, starts the unchanged seeded delay, verifies SIGKILL/wait, recovers and reports ten of ten killed-after-ack cycles in the real CLI test. Default/failpoint/full-stack timing policies stay explicit.
- D: GcHooks capture an old live location before finalize and probe it after unlink through the real retry implementation. Require byte correctness and local proof alongside both existing positive counter assertions. Enforce a disabled zero-counter control in an isolated test target and preserve the ordering-sabotage negative proof.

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

Required independent seats: Opus via Claude CLI, Sol via Codex CLI, Grok via Grok CLI using the documented planning-local panel.py adaptation. Proposal responses are under research/proposals. Grok's first transport-success response was unusable; one corrected retry returned a complete independent design. No native substitution occurred. All three constructive refinements completed on packet SHA-256 4d0887c2407dc6b5f3ec8824db37b5b6e03ac7bba1533055197049c0e5e27cf1. Their verified dispositions are in research/refinement/dispositions.md. Corrected oracle membership/test isolation and fail-fast lifecycle handling now undergo one focused follow-up; its final reviewed SHA-256 will be recorded here after completion.

No claim of three distinct designs is made. Proposals share operator-fixed requirements; selection compares actual lifecycle/oracle/test-seam boundaries. Fable/Astra reviews, their fold and the later implementation gauntlet remain future work.

## Risks, assumptions and stop/go gates

- Continuous SQLite execution is harness-only and must be killed/reaped on every path. Readiness timeout, exit, journal failure and missing signal are failures with bounded stderr evidence.
- Warm-up adds one batch to setup and deliberately removes random first-batch/setup SQLite kills. The finite regression and explicit failpoint/default paths cover the complementary phases.
- The oracle relies on every workload batch targeting the same 256 leaves, with no independent leaf mutations. Changing that workload requires changing the oracle contract. Empty timestamp groups remain permitted; this is not a proof against arbitrary durable-ack I/O failures.
- The stale-location seam tests the real retry routine, not the entire get_batch lookup prefix. The normal sabotage test and ordinary byte-verified reads remain. Feature-off compilation/linting must pass.
- A real-binary integration run may expose previously hidden failures. Triage evidence; do not absorb out-of-scope product fixes.
- The required sibling dependency is absent at the requested checkout. [05](05-execution-handoff.md) gives exact provisioning at CI's existing pin; an external pristine build with that pin passed. This is a technical prerequisite with no Matt decision.
- Local warm estimates: ten meaningful SQLite cycles ~12–20 seconds plus recovery; 200 ~4–7 minutes here or ~6–9 minutes under the supplied slower setup estimate. Measure after implementation. Keep the 120-minute crash-suite and 90-minute GC budgets and counts.

Blocking now: focused follow-up closure and final artifact verification. Owners/actions are the planner's documented retries and refinement workflow. Open questions requiring Matt: none. No external product request/dependency change is created.

Rollback is a revert of the harness/test commits and their feature-gated seam references. There is no data migration. Reverting reintroduces the original false failures/coverage gaps; record that consequence.

## Document map and first execution action

1. [01 — batch oracle](01-batch-oracle.md): private test-first red proof, fixed leaves, timestamp and tear controls.
2. [02 — child lifecycle](02-child-lifecycle.md): real binary, continuous SQLite readiness, cleanup, delay and SIGKILL evidence.
3. [03 — reproduction commands](03-reproduction-commands.md): centralized canonical scenarios and master-seed prefix replay.
4. [04 — deterministic GC retry](04-deterministic-gc-retry.md): narrow seam, GcHooks exercise, local evidence and isolated negative control.
5. [05 — execution handoff](05-execution-handoff.md): dependency/commit order, runnable CI/nightly gates, cost, done and rollback.

After external plan reviews and fold, the first implementation action is [01's private no-crash red proof](01-batch-oracle.md). Do not implement from a Blocked plan.

# Plan document: 01-batch-oracle.md
# 01 — Batch oracle and deterministic red proof

Goal: remove the false 256/257 failure while preserving an oracle that rejects real partial writes. Prerequisite: pinned baseline and build environment in [05](05-execution-handoff.md). This package changes only the crash tool and its tests.

## Existing evidence and change surface

`child.rs:run_sqlite_batch` creates root 0 plus leaves 1–256, then takes the first 256 IDs including root. `harness.rs:recover_and_verify` compares markers against all 257 experiment rows and ignores the timestamp in `batch_update` journal keys. `MetaDb::update_nodes` returns the same logical `updated_at` stamped on every target. The fixture has no legitimate independent leaf updates or GC deletions.

Change `crates/snapstore-crash/src/child.rs` and `crates/snapstore-crash/src/harness.rs`. Add tests in a proposed private `harness::tests` module in the existing harness.rs file. Do not export the private verifier or add a test-only library entry point. Both lib.rs and main.rs compile these source modules; use `--lib` to isolate the first red proof.

Proposed shared `pub(crate)` constants in child.rs identify `batch-exp`, root 0 and the 256-leaf cohort. Keep them inside the crash tool. Proposed private `BatchAck { marker: u64, updated_at: u64 }` represents a parsed journal acknowledgment. A proposed private `verify_sqlite_batch` helper owns this scenario's fixture and batch checks; `recover_and_verify` calls it so unit tests and actual crashes use the identical recovery path. Thread `Scenario` into the private verifier if needed to distinguish an interrupted setup from a complete SQLite fixture.

## Write the red test first

Add only proposed `harness::tests::sqlite_batch_no_crash_repro`. With fixed seed 77777 and three operations, run the existing finite `child::run_child` in-process to completion in a TempDir. Assert there are exactly three complete `batch_update` journal lines. Call the existing private `recover_and_verify` and require success. Do not change the workload, invariant, root membership, verifier visibility or signature before recording the red run.

```sh
cargo test -p snapstore-crash --lib harness::tests::sqlite_batch_no_crash_repro -- --exact --nocapture
```

Required pre-fix result on ad82117 plus this test only: test failure containing `256/257 nodes updated (not all-or-nothing)`. Save revision, test-only diff, command, exit code and output. A build failure, no matching test or zero acknowledgments is not the required red proof. The planning SQL probe does not satisfy this gate. Then implement the fix and rerun the same test green.

## Workload membership

Exclude the root from batches. Root 0 anchors the tree; leaves 1–256 form the exact 256-row mutation cohort, and the root becomes a useful unchanged control. Build the vector from those leaves, remove `.take(256)`, and check every root/leaf create result. A setup error must terminate the child with context rather than silently shrinking the cohort. In the batch scenario, check `update_nodes` and journal-record errors too; an unsuccessful operation must not silently create a meaningless success run.

Keep marker RNG generation and journal format `batch_update\t<marker>@<updated_at>\t<step>` unchanged. No stored schema, product transaction or logical-counter change is needed. This package does not add metadata durability/rollback tests or alter COMMIT failure semantics.

## Oracle contract

Verified lifetime precheck: child::run_child returns normally after the finite scenario, and MetaDbInner::drop sends Shutdown then joins the actor (meta/src/lib.rs:107–121). No private returning wrapper is needed. Journal::record already writes then flushes its O_SYNC BufWriter (child.rs:58–74); preserve this and add proposed private `child::tests::journal_record_visible_before_drop` proving a recorded line is readable from a second handle before dropping the writer.

Query `batch-exp` once (existing 512-row bound is sufficient for exactly 257 fixed fixture rows). Parse both numeric journal fields. Preserve the existing tolerance for malformed/incomplete journal tails; do not turn a crash-truncated line into an acknowledged operation. Complete valid records drive the check.

For each acknowledged `(marker, timestamp)`:

1. Select **all batch-exp rows** whose `updated_at == timestamp`, including root if it was incorrectly stamped.
2. Accept an empty selection as superseded or rolled back, as required by scope A.
3. For a nonempty selection, require the exact leaf-ID set 1–256 and the batch marker on every selected row. Merely requiring matching attributes within a smaller timestamp group is insufficient.
4. Include the marker, timestamp, selected count and marker-matching count in an atomicity diagnostic.

Run the per-ack checks **before** cohort uniformity. Give them the diagnostic prefix `SQLite batch atomicity violated for marker … at updated_at …`; give the fallback the distinct prefix `SQLite batch cohort non-uniform`. Tests must assert which check rejected the fixture.

Also check uniformity of the recovered fixed cohort once any batch mutation is visible: all 256 leaves must share `(updated_at, attrs, visit_count)`. If all leaves have initial `attrs=None` and `visit_count=0`, differing create timestamps are legal. A later committed but unjournaled batch is legal when the cohort is uniform. This small workload-specific check catches a tear in the first unacknowledged batch, where no `batch_update` line exists to iterate. It adds no general metadata validator or durability floor.

For a complete setup (readiness file present once package 02 lands), require root plus all 256 leaves, root `attrs=None` and `visit_count=0`. Before readiness, partial setup is legal in explicitly injected failpoint cycles; do not require the complete fixture merely because the scenario name is SQLite. Any visible batch still requires the full cohort. Keep default-scenario recovery behavior intact.

## Required tests and observations

All negative controls must fail through the same `recover_and_verify` path with the intended batch error, rather than an unrelated fsck failure. Drop fixture DB handles before recovery. Existing rusqlite is a normal crash-crate dependency; no new dependency is required.

- `sqlite_batch_no_crash_repro`: red before fix, green after; three acknowledgments, 257 rows, root unchanged, exactly 256 leaves at the final marker/stamp/visit count.
- `sqlite_batch_superseded_ack_passes`: multiple complete batches leave older timestamp selections empty and pass. Include a uniform later unjournaled batch and an initial no-batch fixture; both are legal.
- `sqlite_batch_marker_corruption_is_detected`: complete a real batch, then raw-SQL change one leaf's attrs while retaining the journaled timestamp. Recovery must reject through the per-ack diagnostic with selected=256 and matching=255, before uniformity.
- `sqlite_batch_uniform_wrong_marker_is_detected`: rewrite all 256 leaves to the same wrong marker, preserving the journaled timestamp and visit_count. The cohort remains uniform; only the per-ack marker check can reject it. Require that diagnostic.
- `sqlite_batch_root_in_timestamp_group_is_detected`: stamp root plus all 256 leaves uniformly with one marker/timestamp and journal only that synthetic ack. The per-ack exact-set check must reject selected=257 (or explicit id 0), before the unchanged-root check. This proves the timestamp group includes every row, rather than pre-filtering away the root.
- `sqlite_batch_partial_rows_are_detected`: produce a later marker/stamp on only 128 of the 256 leaves, using MetaDb::update_nodes on that subset and a synthetic corresponding batch journal line. Remove earlier batch ack lines so this is the only batch ack; require selected=128 and matching=128. Recovery must reject through the per-ack partial-membership diagnostic even though all newly stamped rows carry the marker.
- Proposed setup-state controls: a ready-marked complete fixture missing one leaf fails a batch/setup diagnostic; a no-ready partial-create fixture with no batch journal records passes. These preserve failpoint setup-kill legality.
- `sqlite_batch_unacked_partial_rows_are_detected`: start with a complete zero-batch fixture (`ops=0`), assert zero batch journal records, mutate only 128 leaves and append no batch acknowledgment. Recovery must reject specifically through the non-uniform-cohort diagnostic. No earlier ack may remain to mask a missing fallback. This models the first crash before any acknowledgment reaches the journal.

The synthetic journal line is fixture data, written directly by the private test; do not expose the child Journal type for it. Do not assert that empty timestamp groups alone prove durability. The out-of-scope metadata COMMIT acknowledgment bug remains untouched.

## Gates and commit

```sh
cargo test -p snapstore-crash --lib sqlite_batch -- --nocapture
cargo test -p snapstore-crash --lib child::tests::journal_record_visible_before_drop -- --exact --nocapture
cargo test -p snapstore-crash --lib --features failpoints sqlite_batch -- --nocapture
cargo clippy -p snapstore-crash --all-targets -- -D warnings
cargo clippy -p snapstore-crash -p snapstore-store -p snapstore-pagestore -p snapstore-meta --all-targets --features failpoints -- -D warnings
cargo fmt --all -- --check
```

Retain the red evidence, finish all positive/negative controls green, then commit this package in the later authorized implementation session. Do not use the old spawn-relative CLI's green result as batch-coverage evidence. Rollback is the package revert; it restores the false positive, so report the loss of meaningful coverage.

# Plan document: 02-child-lifecycle.md
# 02 — Real children, readiness and useful kills

Goal: make SQLite random kills reach the batch phase on every host, with bounded failure paths and explicit coverage. Depends on [01](01-batch-oracle.md); preserve its finite no-crash workload mode and private recovery verifier.

## Change surface and ownership

Change `crates/snapstore-crash/src/child.rs`, `src/harness.rs`, `src/main.rs`, and `tests/harness.rs`. Proposed new runtime child option `--until-killed` defaults false; it is passed only by the parent for SQLite cycles without a failpoint. Add an `until_killed: bool` argument to the existing harness workload entry `run_child`, and update its callers. This is runtime harness control, not a public verifier/test API. Reject this mode for default/full-stack children. Existing finite calls remain finite by passing false.

In SQLite continuous mode, perform checked setup and one checked, journaled warm-up batch, publish `child.ready`, then continue generating and committing batches until the parent kills the child. `--ops` retains its finite-mode meaning; continuous mode explicitly overrides that budget. Preserve batch marker draw order and step numbering; the warm-up is step 0, not an extra hidden batch. In finite mode execute exactly `ops` batches; ops=0 remains a valid no-batch fixture and need not publish readiness. Normal randomized SQLite runs always request continuous mode, so they cannot finish all work before the delay on a fast host.

Publishing readiness after the first successful batch adds a small warm-up beyond node setup. It guarantees that the later kill has at least one durable acknowledgment to verify, even if one batch is slower than the minimum 2 ms delay. The unacknowledged-batch uniformity oracle from package 01 checks later in-flight writes. This intentionally gives up random kills during SQLite setup/its first batch; default early-start kills and existing failpoint paths retain that coverage.

Readiness uses an empty file in the unique scratch directory. Create it only after the anchor, all 257 checked node creations and the first successful batch journal flush. No readiness fsync is required: it is an IPC signal within a live OS, not a durability oracle. Errors creating it must terminate the child clearly. Never reuse a scratch directory across cycles.

## Timing policy

| Execution | Child mode and timer |
|---|---|
| SQLite random cycle, no failpoint | Continuous workload; wait for `child.ready`, then start the existing random delay |
| Default random cycle, no failpoint | Finite existing workload; timer remains relative to spawn |
| Any explicit failpoint or matrix cycle, including SQLite | Finite existing workload; spawn-relative timer; no ready wait, because an intended panic can occur during setup |
| Full-stack | Existing server readiness and driver lifecycle; no child ready file |
| Direct finite child for no-crash test | Exact operation count; no parent kill |

Do not add a first-ack wait to default or failpoint cycles. Do not change the workload RNG or consume random numbers while polling. Generate the delay exactly as today: seed `StdRng` with `cycle_seed ^ 0xdeadbeef`, then draw `gen_range(2u64..250)`. Move only its reference point for SQLite. A seed reproduces workload and delay draws, not OS scheduling.

## Parent lifecycle

Replace PID-only ownership with `std::process::Child` returned by private `spawn_child`. The cycle owns it from spawn through wait. Use a small private guard or equivalent structured cleanup so every timeout/error path kills a still-running child and reaps it before TempDir deletion. Use `Child::kill` and `Child::wait` on Linux (SIGKILL), with no detached PID or new unsafe code. Delete the old PID-only kill_child/waitpid path so the Child owner is the only reaper. Keep recovery after reaping.

Proposed private `wait_for_ready` uses `Instant`, a 30-second production bound and ~2–5 ms poll interval. It checks both readiness and `try_wait`; an exited child is an error even if a ready file exists. Readiness polling and exit checks must not discard the stored wait status. A deadline and child handle are explicit inputs so tests can use short bounds without sleeping 30 seconds.

Capture child stderr in a scratch file. On early exit or timeout return a clear harness error naming scenario, cycle seed, wait duration, status if known, and a bounded stderr tail (e.g. last 4 KiB). On timeout kill+wait before returning. Do not include private host paths in evidence or committed fixtures. An I/O/status-check error also triggers cleanup. Use proposed private `CycleError::{ChildLifecycle(String), Verification(String)}` (or an equivalent typed private distinction) so run_cycles can stop the whole continuous-SQLite run after its first lifecycle failure, after counting/reporting that attempted cycle. Do not wait 200 times for a globally broken ready protocol. Ordinary recovered invariant failures keep the current collection policy; explicit failpoint early exits retain their documented handling. No string-prefix matching controls this decision. A child exiting or failing after readiness but before the intended kill is a harness failure in continuous SQLite mode; do not silently count it as a crash success. Explicit failpoint mode continues accepting expected child panic/early exit followed by recovery; this package does not redesign matrix hit verification.

After SIGKILL, record Unix `ExitStatusExt::signal() == Some(SIGKILL)` as actual crash evidence. Handle the kill/exit race honestly: record the observed status, never infer a successful kill merely from sending a signal. A finite default child may complete successfully before kill; an unexpected nonzero default exit is a harness failure. Explicit failpoint cycles may exit through their intentional panic before kill. SQLite continuous cycles require SIGKILL status, then recover and verify.

## Reporting and actual binary selection

Proposed private `CycleOutcome` carries leaked-page count, complete acknowledged-batch count, ready-observed flag and the actual reaped ExitStatus. Aggregation uses the requested scenario and that status to classify kills/completions. Add aggregate `Summary`/DONE fields `sqlite_ready_cycles`, `sqlite_killed_after_ack`, `sqlite_post_ready_acks`, `default_killed_cycles` and `default_completed_before_kill`. The post-ready count sums complete acks minus the one warm-up (saturating at zero); report it without a timing-dependent threshold. Default counters distinguish actual kills from successful finite completion; unexpected nonzero exits keep the existing failure total with a distinct `child lifecycle:` error prefix. Count acknowledged batches after wait from complete journal records. Increment `sqlite_killed_after_ack` only for a real SIGKILL with at least one complete acknowledgment. Keep existing DONE fields, including total_leaked_pages, so current log consumers continue working. Inventory every current run_cycles assertion before conversion: invariant/fsck/matrix failures and full-stack skip/total-cycle handling must survive. Current tests do not assert a leaked-page total, and the existing DONE already prints it; preserve and parse it without inventing a zero-leak requirement.

Convert integration tests in `crates/snapstore-crash/tests/harness.rs` that currently call `run_cycles` into real CLI invocations using Cargo's `env!("CARGO_BIN_EXE_snapstore-crash")`. Add a local test helper to construct `run` arguments and parse/check the existing DONE key=value fields. Keep invariant/fsck/matrix assertions and assert expected cycle totals so zero work cannot pass. Do not use a process-global executable override or add a public child-path field solely for tests. The production `run_cycles` entry runs inside the actual crash executable, where current_exe is correct. Private readiness tests can construct fake child handles directly.

Review all integration uses of run_cycles (default, SQLite, failpoint and GC workload cases) and route them through the actual executable. Keep fsck fixture unit/integration API calls unchanged. Full-stack tests have separate binary discovery limitations; preserve their existing tests and record any skips rather than widening into a full-stack redesign.

## Tests and acceptance

- `sqlite_batch_10_cycles`: invoke the real CLI with scenario SQLite, cycles 10, seed 77777, matrix 0 and existing ops value. Require exit 0, total cycles 10, no invariant/fsck failures, `sqlite_ready_cycles=10`, and `sqlite_killed_after_ack=10`. Continuous mode makes this independent of finite operation-budget speed; warm-up readiness makes acknowledgment coverage deterministic.
- Proposed `sqlite_batch_continuous_child_progresses` integration test: start the actual binary directly as `child --dir <its TempDir> --seed 77777 --scenario sqlite-batch --until-killed --ops 1`; with a 30-second bound wait for readiness and at least two complete acknowledgments, assert it is alive, then SIGKILL and reap. Require signal status SIGKILL and at least two records. This proves continuous mode progresses beyond warm-up and overrides the finite one-op budget without depending on the 249 ms timing window. It is a progress/lifecycle proof; the ordinary ten-cycle CLI test performs the shared recovery/invariant verification. Do not export the private verifier for this test.
- Proposed readiness unit tests (give each name a `readiness_` prefix so the targeted gate executes them): delayed readiness starts the delay only after the signal; immediate nonzero exit reports `before ready` and stderr; a child that never signals times out, is killed and reaped; ready-then-exit is reported; cleanup on I/O error; first continuous-SQLite lifecycle error aborts the run after one attempted cycle and one bounded wait (use an injected short timeout). Use short injected bounds and local temporary scripts/processes, without wall-clock performance assertions.
- A fixed-seed delay unit test checks the same delay value before/after polling; no readiness RNG draws are allowed.
- The real CLI ten-cycle test is the crash/recovery proof: ten ready children, ten SIGKILL wait statuses and ten killed-after-ack observations. The child continues issuing batches immediately after readiness, without a sleep or parked completion state. This satisfies the requested progress evidence; it does not claim instruction-level proof that SIGKILL interrupted a SQLite statement. Package 01's negative controls prove the verifier detects an actual tear.
- Real default five-cycle test and feature-gated one-pass matrix test pass. One matrix pass must report `FAILPOINTS.len()` (currently 15), not the stale workflow comment's nine.

## Gates and commit

```sh
cargo build -p snapstore-crash --features failpoints
cargo test -p snapstore-crash --lib readiness -- --nocapture
cargo test -p snapstore-crash --test harness sqlite_batch_10_cycles -- --exact --nocapture
cargo test -p snapstore-crash --test harness --features failpoints -- --nocapture
cargo clippy -p snapstore-crash -p snapstore-store -p snapstore-pagestore -p snapstore-meta --all-targets --features failpoints -- -D warnings
cargo run -p snapstore-crash --features failpoints -- run --cycles 25 --seed 42 --matrix-passes 1
cargo run -p snapstore-crash --features failpoints -- run --scenario sqlite-batch --cycles 10 --seed 77777 --matrix-passes 0
cargo fmt --all -- --check
```

Record warm timing and coverage fields. For the unchanged default schedule, record kill/completion counts for 25 cycles/seed 42 and a 200-cycle sample; default setup is store/meta open rather than the SQLite 257-create phase. Preserve valuable early-start kills. If most finite default children complete before kill, report that existing coverage limit and do not silently widen scope or change the seeded delay. No workflow count or timeout change is needed; the parent automatically uses continuous SQLite mode in the existing nightly invocation. Commit only after tests prove actual child execution and cleanup. Reverting this package restores the original timing and test-executable hole; package 01's oracle remains valid.

# Plan document: 03-reproduction-commands.md
# 03 — Scenario-aware, seed-correct reproduction commands

Goal: every printed invariant/matrix/full-stack repro names the correct scenario and replays the original seed stream. Depends on package 02's final harness interfaces. Change `crates/snapstore-crash/src/child.rs`, `src/harness.rs` and binary-only tests in `src/main.rs`; add private unit tests there. No new CLI command, replay flag, public options field or production API is needed.

## Existing gaps

The ordinary and matrix hints omit scenario. Full-stack already includes its scenario. All three print a derived `cycle_seed` as `run --seed`, but `run_cycles` derives the next seed again; that command does not replay the same child seed. Ordinary failures also omit an explicitly armed failpoint and customized operation count. Verified main.rs:71–76 declares existing parent ops_per_cycle with #[arg(long)], whose clap spelling is --ops-per-cycle; the actual pristine `run --help` output in research/baseline-run-help.txt confirms it. main.rs:149–156 passes both failpoint and matrix_passes independently to RunOptions; an explicit failpoint does not suppress the matrix.

## Selected contract

Add proposed `Scenario::as_str()` inside the crash tool (pub(crate) visibility suffices). Use the same canonical names for child spawning and hints: `default`, `sqlite-batch`, `full-stack`.

Add an internal `repro_command` formatter (pub(crate) visibility only if needed by binary CLI parser tests; never a public library export) that receives the original RunOptions plus proposed crate-internal `ReplayExtent`: `RandomPrefix { failed_cycle: u64 }` (also used by full-stack) or `MatrixPrefix { failed_pass: u64 }`. If the formatter is pub(crate), make this enum pub(crate) too so actual binary parser tests can construct it without private-interface lint errors. Both indexes are zero-based. Preserve the **master** `opts.seed`, rather than inventing a direct-cycle CLI surface:

- Ordinary/full-stack failure at cycle k: print `--cycles k+1 --seed <master> --matrix-passes 0`. This replays the random prefix including the failed cycle. Include `--scenario`, `--ops-per-cycle`, and the original explicit `--failpoint` when applicable.
- Matrix failure in pass p: print `--cycles <original cycles> --seed <master> --matrix-passes p+1`. Rerun the full matrix prefix, including preceding random draws and earlier failpoints. Preserve the original explicit failpoint option for the random prefix if one was set. Keep the failing matrix failpoint name in the diagnostic text; do not append it as a single-failpoint replay command, which would change seed derivation.
- Use the failpoints Cargo feature for commands requiring it; retaining it for ordinary library-mode hints matches existing behavior and is harmless. Full-stack may omit that feature. Its existing matrix-ignore policy remains unchanged.

Every hint must be runnable through the existing parser. Prefix replay may do more work than a single direct-cycle command; that is the explicit tradeoff for avoiding another seed mode and preserving the current CLI contract. No command promises identical process scheduling. Report the failing cycle's derived seed separately as diagnostic data.

## Unit tests and acceptance

Proposed `repro_command_names_scenario_and_preserves_parameters` table covers default, SQLite, full-stack, ordinary explicit-failpoint and matrix failures. Assert canonical scenario names, master seed, operation budget, cycle/pass prefix and explicit failpoint placement. Exercise all three print call sites via the common formatter. No duplicated handwritten command strings may remain. Inspect all three eprintln call sites and run `rg -n 'repro:|repro_command' crates/snapstore-crash/src/harness.rs`; every printed command must come from the shared formatter. Keep the matrix-loop failpoint independent of any original random-prefix failpoint.

Factor the existing three cycle-seed draws through one small private `next_cycle_seed(&mut StdRng)` helper, preserving exact order and count; do not introduce a scheduler/state machine. Proposed `repro_prefix_preserves_failing_cycle_seed` uses that production helper with a fixed master seed over the random prefix, matrix pass and failpoint index. It proves the reproduced prefix reaches the same derived failing cycle seed and the same unchanged kill-delay draw. For matrix cases use actual `FAILPOINTS.len()`, not a literal nine or 15. Also add binary-only parser tests in existing main.rs (proposed private tests module): obtain the formatter output through crate-internal visibility, strip the known cargo invocation prefix, and parse its run arguments with actual `Cli::try_parse_from`. Check parsed scenario, cycles, master seed, ops, matrix passes and failpoint, then compare the reached seed schedule. Do not duplicate a CLI parser in the test. This verifies command semantics and actual flag spellings rather than only matching formatter strings.

```sh
cargo test -p snapstore-crash --lib repro -- --nocapture
cargo test -p snapstore-crash --lib --features failpoints repro -- --nocapture
cargo test -p snapstore-crash --bin snapstore-crash --features failpoints repro -- --nocapture
cargo clippy -p snapstore-crash --all-targets --features failpoints -- -D warnings
cargo fmt --all -- --check
```

Parse/run representative emitted ordinary, explicit-failpoint and matrix commands with small prefixes. Unit-test the full-stack command format without requiring a server crash or accepting a skip as integration evidence. Finish this package as one later implementation commit. Rollback removes only the centralized hints/canonical scenario method after checking dependent spawn formatting; it does not change stored data.

# Plan document: 04-deterministic-gc-retry.md
# 04 — Deterministic, byte-verified R2 retry coverage

Goal: replace the probabilistic 3000-cycle exerciser with a bounded GcHooks interleaving that must traverse the real retry path. The two existing counter coverage asserts and existing R1/R2/completeness/sabotage properties stay intact. This package is independent of crash-tool code but integrates through the final feature matrix.

## Existing call path and allowed seam

`PageStore::get_batch` captures PageLoc before opening a sealed pack. On ENOENT it calls private `read_sealed_with_retry`, which increments `GC_READ_RETRIES`, invalidates the cached handle, re-probes the index and reads the replacement location. Normal `GcPoint::AfterUnlink(pack)` runs after index repoint and old-handle invalidation/unlink. A fresh get at that point starts at the new location and does not guarantee retry.

Verified external call path: TapeExec::store is Arc<SnapshotStore>; SnapshotStore::pages is public and returns &PageStore (crates/snapstore-store/src/lib.rs:387). Server integration tests already use ex.store.pages(). Therefore call ex.store.pages().read_via_stale_loc_for_gc_test directly; no store forwarder or production-body edit is required. Existing server `gc-test-hooks` forwards to store, then pagestore. Existing `GcHooks::with_callback`, `pack_entries`, `invalidate_pack_handle`, `read_record`, `TapeExec`, `aggressive_opts`, `Model::content`, `page(tag)`, and `verify_ref` provide the other pieces. `aggressive_opts` rotates first and uses threshold 1.01, deliberately compacting even fully live packs; TapeExec uses ~16-record packs.

Change only:

- `crates/snapstore-pagestore/src/ingest.rs`: one proposed feature-gated PageStore test seam plus focused tests.
- `crates/snapstore-server/tests/gc_model/mod.rs`: deterministic replacement for `exercise_r2_retry`.
- `crates/snapstore-server/tests/gc_properties.rs`: evidence assertions and retained coverage asserts.
- Proposed `crates/snapstore-server/tests/gc_r2_retry.rs`, existing server Cargo.toml and both CI/nightly workflow GC test steps: isolated enabled/disabled control target.

Proposed seam `read_via_stale_loc_for_gc_test(&self, hash: &PageHash, stale_loc: PageLoc) -> Result<Option<bytes::Bytes>, StoreError>` directly calls existing `read_sealed_with_retry(0, hash, stale_loc)`. Gate it with `#[cfg(any(test, feature = "gc-test-hooks"))]`, matching the counter/hook pattern. It must not increment counters itself, simulate success, duplicate retry logic, change the index or change the production read body. Public visibility is strictly needed across the pagestore → server integration-test boundary; a private method is otherwise unreachable there. Feature-off builds contain no new method or runtime branch. No production store/server/meta behavior changes or new feature are needed.

## Deterministic exerciser

Replace `exercise_r2_retry(max_cycles)` with proposed `exercise_r2_retry(force_stale_read: bool) -> Result<R2Evidence, String>`. Proposed `R2Evidence` contains local verified stale-probe count, ordinary verified-read count, relevant hook count, GC cycle count and observed global retry delta. This type lives only in the server integration-test helper module.

1. Construct the existing small TapeExec fixture with one rooted 48-page full snapshot and expected bytes from `Model::content` and `page(tag)`. Keep the same threshold/tiny-pack setup. Record the starting process counter without resetting it.
2. At `GcPoint::BeforeFinalize(pack)`, capture at least one live `(PageHash, PageLoc)` still pointing into that old pack using `pack_entries(pack)`, intersected with the fixture's known live hashes. Save expected bytes alongside it in a map keyed by old pack. Do not use newly compacted output locations.
3. At matching normal `AfterUnlink(pack)`, remove the captured probe from callback state before reading. Assert the old pack is absent and its captured location refers to that pack. Explicitly invalidate its cached handle. A direct `read_record(old_pack, old_offset, hash)` must return NotFound; use it only as a precondition check, not as the retry proof.
4. When `force_stale_read=true`, call the new seam with that stale location. Require `Some(bytes)` and compare all bytes with the expected page. Successful stale read after confirmed old-pack absence can only follow the real ENOENT re-probe branch; increment the local verified-probe count only after that comparison succeeds.
5. In both enabled and disabled modes, perform an ordinary `verify_ref` after unlink and after the cycle, proving the rooted snapshot remains readable. Collect callback errors in small shared result state and return them after GC; never swallow an error or count a callback alone as coverage.
6. Run one aggressive GC cycle. The known 48-page/tiny-pack fixture must yield a matching live capture and AfterUnlink. If it does not, return a precise fixture error; do not loop thousands of times or fall back to racing a thread. Capture/probe at most one live page per old pack to keep the helper cheap.

Verified lock boundary: store/gc.rs:334 fires BeforeFinalize before acquiring the sweep gate at line 341; its caller already materialized/released index snapshots (239–277), and pack_entries delegates to index::entries_for_pack, whose shard-read guards are local to that call. Normal AfterUnlink fires after dropping the gate and invalidating/deleting the old pack (392–401). Therefore the selected capture point requires no new lock, external barrier or thread-timeout choreography. Recheck these exact boundaries if source drifts.

Do not hold callback-state mutexes across store reads. Normal AfterUnlink occurs after the sweep gate is dropped; use only read operations from the callback. Keep the existing sabotage callback behavior intact, including its under-gate read-only restriction. No process-global hook registration, reader barriers or hot-path instrumentation is needed.

## Coverage asserts and counter attribution

In `r2_retry_path_exercised`, call the enabled deterministic exerciser, require local probes >0, and retain the existing `GC_READ_RETRIES` delta >0 assert/message. Record probe count and counter delta in the existing evidence log style.

In `prop_gc_safety_r1_completeness_and_read_r2`, keep the `cases >= 1000` policy and its existing `retries > 0` assert/message. Always run the deterministic exercise for that deep branch; do not skip it merely because another test or an organic reader race has already incremented the process counter. Use the helper's delta as evidence and require its local verified-probe count. The generated-tape R1/R2/completeness work still runs unchanged. Verified gc_model/mod.rs:980–1052 already starts a byte-verifying reader thread for GC cases with prepared interleavings and joins it after the cycle; keep that concurrent safety exercise. Only the dedicated probabilistic coverage exerciser loses its racing reader; no replacement 100–200-cycle race is necessary.

Factor only the small deep-coverage exercise operation into a proposed private helper so a proposed `deep_r2_coverage_is_deterministic` test can call the same operation without running 1000 generated tapes. Keep the actual deep counter assert in the property test; the focused test validates its guaranteed evidence source. This enables a fast local verification of the deep-only branch's new operation; it does not claim to replace hosted 2500-case shards.

The process-wide counter is monotone and shared by parallel tests. Never reset it, and never use a global positive delta alone as proof that this fixture took the path. Local stale-precondition plus real helper call plus byte comparison provides attribution.

## Cheap negative proof without flaky zero asserts

Add proposed single-test target `crates/snapstore-server/tests/gc_r2_retry.rs`, with `[[test]] name="gc_r2_retry" required-features=["gc-test-hooks"]` in the existing server Cargo.toml. Include the existing gc_model helper module; scope `#[allow(dead_code)]` to that inclusion because this target intentionally uses only the retry fixture. The only test, proposed `r2_retry_hook_disabled_has_zero_retries`, first runs the disabled fixture and requires relevant hooks, ordinary verified reads, local stale probes=0 and global delta=0. It then runs the enabled fixture and requires local stale probes>0 and positive global delta. The same fixture proves the retry injection is the cause.

The isolated target must have exactly one test and no racing reader, so its delta is attributable. The existing gc_model module has no #[test] functions; verify the compiled target still lists exactly one test with the command below. Do not leave a thread::spawn or 3000-cycle fallback in the deterministic exerciser. Do not add a zero-delta assert to the parallel gc_properties process. No self-launch, global counter reset or test environment switch is needed. Add `--test gc_r2_retry` alongside `--test gc_properties` to CI and nightly GC feature test commands; both existing server clippy --tests commands cover it. The extra two tiny fixtures replace thousands of cycles, keeping total cost lower. Update comments to describe deterministic coverage, retaining deep case/shard counts and seeds.

Keep `negative_proof_unlink_before_repoint` unchanged: its ordinary in-window read must still fail under sabotage and its post-cycle store checks must pass. It tests a different failure than the enabled/disabled retry control and must not be replaced.

## Tests, gates and commit

Add a focused pagestore test for the seam's error propagation: missing old pack with unchanged index returns NotFound; missing old pack with removed index entry returns None. The server enabled fixture tests the successful repointed-byte path. No helper-side counter bump is allowed.

```sh
cargo test -p snapstore-server --test gc_r2_retry --features snapstore-server/gc-test-hooks -- --list
cargo test -p snapstore-pagestore --features gc-test-hooks
cargo clippy -p snapstore-pagestore --all-targets --features gc-test-hooks -- -D warnings
cargo test -p snapstore-server --test gc_properties --features snapstore-server/gc-test-hooks r2_retry_path_exercised -- --exact --nocapture
cargo test -p snapstore-server --test gc_properties --features snapstore-server/gc-test-hooks deep_r2_coverage_is_deterministic -- --exact --nocapture
cargo test -p snapstore-server --test gc_r2_retry --features snapstore-server/gc-test-hooks r2_retry_hook_disabled_has_zero_retries -- --exact --nocapture
cargo test -p snapstore-server --test gc_properties --features snapstore-server/gc-test-hooks negative_proof_unlink_before_repoint -- --exact --nocapture
GC_PROP_CASES=64 GC_PROP_SEED=77777 cargo test -p snapstore-server --test gc_properties --features snapstore-server/gc-test-hooks -- --nocapture
cargo clippy -p snapstore-server --tests --features snapstore-server/gc-test-hooks -- -D warnings
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

Repeat the enabled exact test in five fresh processes; all must pass without an organic race. The isolated target runs both modes deterministically every time. Run the 500-case CI profile and optional 1000-case deep check from [05](05-execution-handoff.md). Commit this coherent seam/exerciser/assertion/control change together in the later authorized session. Roll back all references and the feature-gated method together; no data migration exists.

# Plan document: 05-execution-handoff.md
# 05 — Execution handoff and integration gates

This is a future execution contract. No implementation, commit, push or PR is authorized by the planning session. After Fable/Astra read-only reviews and the operator's fold, a new implementation session follows the accepted plan, then runs `$review-gauntlet`. The operator opens the PR.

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

## Work order and commit boundaries

1. Execute [01 — batch oracle](01-batch-oracle.md). Add the private no-crash test alone and save the expected red 256/257 output before changing either the workload or invariant. Finish the oracle, workload membership and negative controls; targeted gates must pass before the first implementation commit.
2. Execute [02 — child lifecycle](02-child-lifecycle.md). Make real-binary integration execution and bounded readiness work together; verify actual SIGKILL and acknowledged work. Commit after its targeted gates.
3. Execute [03 — reproduction commands](03-reproduction-commands.md). Centralize scenario-aware hints and prove their argument contracts. Commit after targeted gates.
4. Execute [04 — deterministic GC retry](04-deterministic-gc-retry.md). Introduce only the necessary feature-gated seam, then the exerciser and controls. Commit after feature-on and feature-off gates.
5. Run all integration gates below and record timings, seeds, outputs, commit IDs and diff scope. Do not declare green on a skipped/filtered-out target or missing binary.

Packages 01–03 share crash-harness files and run serially. Package 04 is conceptually independent but must integrate with the complete feature matrix. Do not start a new review panel during implementation except the separately authorized gauntlet. No cross-repository product change is required; control-plane is a pinned build dependency only.

When commits are authorized in the implementation session, use:

```sh
git -c user.name="Matt Spurlin" -c user.email=mattsp1290@gmail.com commit -m '<package-specific message>'
```

Use explicit staged paths and inspect the staged diff; do not change Git configuration. Keep the red experiment as evidence, not a committed failing checkpoint. No commits or pushes occur during planning. The later implementation/gauntlet session follows its own authorized publication/checkpoint workflow.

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

```sh
cargo run -p snapstore-crash --features failpoints -- run --cycles 10 --seed 77777 --matrix-passes 1
cargo run -p snapstore-crash --features failpoints -- run --scenario sqlite-batch --cycles 10 --seed 77777 --matrix-passes 0
GC_PROP_CASES=64 GC_PROP_SEED=77777 cargo test -p snapstore-server --test gc_properties --test gc_r2_retry --features snapstore-server/gc-test-hooks -- --nocapture
cargo test -p snapstore-server --test gc_properties --features snapstore-server/gc-test-hooks r2_retry_path_exercised -- --exact --nocapture
cargo test -p snapstore-server --test gc_r2_retry --features snapstore-server/gc-test-hooks r2_retry_hook_disabled_has_zero_retries -- --exact --nocapture --test-threads=1
cargo test -p snapstore-server --test gc_properties --features snapstore-server/gc-test-hooks negative_proof_unlink_before_repoint -- --exact --nocapture
```

`r2_retry_hook_disabled_has_zero_retries` is a proposed test. Its target contains one test and intentionally runs in a fresh process without other test bodies. Run the positive exact test repeatedly (five fresh invocations) and with ordinary parallel libtest scheduling as part of the 64/500-case suites. A smaller property profile does not enter the existing `cases >= 1000` branch; package 04 must expose that branch's deterministic coverage operation to a focused unit test, without changing the threshold or reducing deep coverage. Run one 1000-case exact property pass if practical; record its duration rather than making a 2500-case shard an iteration gate.

Update the stale nightly failpoint-count comments to 15 entries / 750 matrix cases. Hosted acceptance retains the existing nightly cycle-count commands (1000 default cycles + 50 matrix passes; 200 SQLite cycles; four GC shards at 2500 cases with their explicit seeds). No reduction in counts, assertion removal or budget expansion is an acceptable fix. The full hosted schedules provide final environment evidence after the operator publishes; local plan readiness does not claim those future results.

## Timing and evidence

Use warm binaries and separate build time from execution. Record the ten-cycle SQLite test and the 25-cycle/one-matrix smoke, plus 20 SQLite CLI cycles to estimate the 200-cycle budget. Record actual acknowledged-batch and killed-child evidence, not only exit success. See [planning measurements](research/experiments.md).

Planning measured first batch acknowledgments at 1.001–1.125 seconds and finite SQLite completions at 1.012–1.240 seconds for 1/3/8 batches. Expected ten meaningful SQLite cycles cost roughly 12–20 seconds plus recovery on this storage, and 200 cost roughly 4–7 minutes. Using the supplied slower 1.6-second setup estimate gives roughly 6–9 minutes. These are estimates, not implemented timings. CI runs both plain workspace tests and the failpoints test command, so the meaningful ten-cycle test executes twice; estimate roughly 30–60 seconds added local PR test time including real default/matrix children, and time both complete CI test commands separately. Keep both feature configurations. Investigate an added warm test cost above 60 seconds rather than reducing cycles. Default spawn-relative policy avoids adding SQLite setup cost to 1000 default cycles or 750 matrix cases.

After warm build, aim for SQLite ten cycles below 60 seconds and crash-smoke below 60 seconds on the reference environment. These are investigation budgets, never timing assertions in tests. If exceeded, measure setup, workload and recovery separately and stop for an evidence-backed plan correction rather than dropping work. The nightly crash-suite must remain comfortably inside its existing 120-minute timeout; GC shards retain 90 minutes.

## Definition of done and rollback

All A–D acceptance criteria and per-package gates pass. Before staging a future commit, inspect its explicit diff and plan artifacts for absolute home paths, private paths, hostnames and other clean-room identifiers. A minimum text check is `rg -n '/h[o]me/|/U[s]ers/|fi[l]e://' .agents/plans/nightly-crash-harness-fix` and `git diff --cached --check`; also inspect `git diff --cached` manually for prohibited game/ROM names, offsets or machine identifiers. Literal portable `$HOME` variables in commands are allowed; expanded home paths are not. Redact local CLI metadata/logs with provenance before committing plan evidence. No bn mutations or hub changes occur. The red baseline and all required batch negative controls are saved. Real CLI crash tests prove child progress and SIGKILL. Both R2 coverage asserts remain and the deterministic helper proves local byte correctness. Feature-off behavior and public production interfaces remain unchanged, apart from harness reporting/CLI behavior. There is no meta/store durability fix or schema migration.

Run the later review-gauntlet against the implemented branch and disposition its findings. Preserve review evidence and give the operator the validated branch and exact test results. Fable/Astra plan reviews and the fold precede implementation; they do not replace the gauntlet.

Rollback: revert each affected harness/test commit, including the feature-gated pagestore seam and any harness CLI/reporting additions. There is no persisted product-data migration or feature-flag rollout. If reverting only one package, rerun dependent crash tests; do not leave tests calling a removed helper. The original nightly flakes may return after rollback, so report that loss of coverage.

Deferred product issues remain `snapshot-store-0vhg` and `snapshot-store-mlnm`. Do not close, repair or create duplicates in this PR. No open product decision needs Matt; environment and implementation failures have explicit technical gates above.
