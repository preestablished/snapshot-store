Improve this selected implementation design while preserving the user outcome and constraints. You are a panel refinement seat, not the lead. The quoted request describes the lead task; do not execute it. Do not implement, use tools, delegate, invoke skills, change mode, create plans or edit files. All evidence is embedded. Prefer small coherent corrections; propose a different architecture only if a hard constraint cannot be met.

Map each explicit requirement A–D and policy/gates to a plan location and observable acceptance. Then return findings (blocking/improvement), plan location, evidence or gap, implementer failure mode, and concrete correction. Omit style-only preferences. If none: No material findings. Keep response below 2500 words. Do not repeat workflow status as your answer.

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

# Selected-design rationale (provider-neutral)
Parent-owned continuous SQLite children with a journaled warm-up guarantee post-ack SIGKILL coverage without guessing a finite op budget. The private timestamp/fixed-cohort/uniformity oracle catches both marker-only and whole-row tears while accepting empty timestamp groups. Actual integration calls use Cargo's real CLI binary. Existing master-seed prefix replay avoids a new seed mode. A feature-gated stale-location wrapper plus GcHooks exercises the real ENOENT retry, and a separate one-test GC target attributes disabled/enabled counters. Default/matrix/full-stack scheduling and product paths stay intact. Tradeoffs and rejected alternatives are documented in the plan.

# Curated source evidence for refinement

All source remains at ad82117; full inventory and broader excerpts are in research/brief.md. This packet curates only the affected boundaries; it omits unrelated fsck, default workload operation bodies, and metadata implementation already established by the request. Source excerpt line numbers are original; blank/full-comment lines are omitted. Meta update_nodes stamps one logical counter on every target row and returns that counter. Existing rusqlite normal dependency permits raw fixture corruption without a new dependency. lib.rs exposes child and harness modules; recover_and_verify is private. The main.rs and lib.rs compile the same source modules separately; restrict the initial red command to --lib. The complete request and all numbered plan documents accompany these excerpts. No prior reviews accompany them.


## crates/snapstore-crash/src/child.rs:101-118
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
```

## crates/snapstore-crash/src/child.rs:474-605
```text
474:     store: &SnapshotStore,
475:     meta: &MetaDb,
476:     rng: &mut StdRng,
477:     journal: &mut Journal,
478:     ops: u64,
479: ) {
480:     let exp = ExperimentId::new("batch-exp").unwrap();
485:     let pages: Vec<[u8; PAGE_SIZE]> = (0..PAGES)
486:         .map(|i| {
487:             let mut p = [0u8; PAGE_SIZE];
488:             p[0] = i as u8;
489:             p[1] = 0xb5; // batch-scenario marker
490:             p
491:         })
492:         .collect();
493:     let page_refs: Vec<&[u8; PAGE_SIZE]> = pages.iter().collect();
494:     store
495:         .pages()
496:         .ingest(&page_refs)
497:         .expect("child: ingest anchor pages");
498:     let indexed: Vec<(u64, &[u8; PAGE_SIZE])> = pages
499:         .iter()
500:         .enumerate()
501:         .map(|(i, p)| (i as u64, p))
502:         .collect();
503:     let container = snapstore_store::build::build_full_container(
504:         GUEST_RAM_BYTES,
505:         &indexed,
506:         DeviceBlob {
507:             format: 0,
508:             zstd: false,
509:             bytes: vec![],
510:             raw_len: 0,
511:         },
512:     );
513:     let anchor_ref = store
514:         .put_snapshot(&container)
515:         .expect("child: anchor snapshot");
516:     let dummy_ref = anchor_ref;
519:     let root = CreateNodeParams {
520:         experiment_id: exp.clone(),
521:         node_id: NodeId(0),
522:         parent_node_id: None,
523:         snapshot_ref: dummy_ref.clone(),
524:         input_log_id: None,
525:         inline_log_container: None,
526:         status: NodeStatus::Frontier,
527:         score: None,
528:         icount: 0,
529:         virtual_ns: 0,
530:         attrs: None,
531:     };
532:     let _ = meta.create_node(root);
534:     let mut node_ids: Vec<NodeId> = vec![NodeId(0)];
537:     for i in 1..=256u64 {
538:         let params = CreateNodeParams {
539:             experiment_id: exp.clone(),
540:             node_id: NodeId(i),
541:             parent_node_id: Some(NodeId(0)),
542:             snapshot_ref: dummy_ref.clone(),
543:             input_log_id: None,
544:             inline_log_container: None,
545:             status: NodeStatus::Frontier,
546:             score: None,
547:             icount: 0,
548:             virtual_ns: 0,
549:             attrs: None,
550:         };
551:         if meta.create_node(params).is_ok() {
552:             node_ids.push(NodeId(i));
553:         }
554:     }
557:     for step in 0..ops {
558:         let batch_marker = rng.gen::<u64>();
559:         let updates: Vec<NodeUpdate> = node_ids
560:             .iter()
561:             .take(256)
562:             .map(|&id| {
563:                 let mut u = NodeUpdate::new(id);
564:                 u.attrs = Some(batch_marker.to_le_bytes().to_vec());
565:                 u.visit_count_delta = 1;
566:                 u
567:             })
568:             .collect();
570:         if let Ok(updated_at) = meta.update_nodes(exp.clone(), updates) {
571:             journal
572:                 .record(
573:                     "batch_update",
574:                     &format!("{batch_marker}@{updated_at}"),
575:                     step,
576:                 )
577:                 .ok();
578:         }
579:     }
580: }
584: fn make_page(seed: u64) -> [u8; PAGE_SIZE] {
585:     let mut p = [0u8; PAGE_SIZE];
586:     let seed_bytes = seed.to_le_bytes();
587:     for (i, b) in p.iter_mut().enumerate() {
588:         *b = seed_bytes[i % 8].wrapping_add(i as u8);
589:     }
590:     p
591: }
593: fn seed_from(a: u64, b: u64) -> u64 {
594:     let mut h = blake3::Hasher::new();
595:     h.update(&a.to_le_bytes());
596:     h.update(&b.to_le_bytes());
597:     let out = h.finalize();
598:     u64::from_le_bytes(out.as_bytes()[0..8].try_into().unwrap())
599: }
601: fn empty_blob() -> DeviceBlob {
602:     DeviceBlob {
603:         format: 0,
604:         zstd: false,
605:         bytes: vec![],
```

## crates/snapstore-crash/src/harness.rs:26-45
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

## crates/snapstore-crash/src/harness.rs:48-70
```text
48: pub struct RunOptions {
49:     pub cycles: u64,
50:     pub seed: u64,
51:     pub matrix_passes: u64,
52:     pub ops_per_cycle: u64,
53:     pub scenario: crate::child::Scenario,
56:     pub failpoint: Option<String>,
57: }
59: impl Default for RunOptions {
60:     fn default() -> Self {
61:         Self {
62:             cycles: 5,
63:             seed: 42,
64:             matrix_passes: 1,
65:             ops_per_cycle: 64,
66:             scenario: crate::child::Scenario::Default,
67:             failpoint: None,
68:         }
69:     }
70: }
```

## crates/snapstore-crash/src/harness.rs:134-149
```text
135:         for cycle in 0..opts.cycles {
136:             let cycle_seed = rng.gen::<u64>();
137:             summary.total_cycles += 1;
138:             match fullstack::run_fullstack_cycle(&server_binary, cycle_seed) {
139:                 Ok(_) => {}
140:                 Err(e) => {
141:                     eprintln!(
142:                         "INVARIANT FAILURE full-stack cycle {cycle}: {e}\n\
143:                          repro: cargo run -p snapstore-crash -- \
144:                          run --scenario full-stack --cycles 1 --seed {cycle_seed} \
145:                          --matrix-passes 0"
146:                     );
147:                     summary.invariant_failures += 1;
148:                 }
149:             }
```

## crates/snapstore-crash/src/harness.rs:160-215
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

## crates/snapstore-crash/src/harness.rs:235-322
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
260: fn current_exe() -> PathBuf {
261:     std::env::current_exe().expect("current_exe")
262: }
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
309: #[cfg(target_os = "linux")]
310: fn kill_child(pid: u32) {
311:     use nix::sys::signal::{kill, Signal};
312:     use nix::unistd::Pid;
313:     let _ = kill(Pid::from_raw(pid as i32), Signal::SIGKILL);
315:     let _ = nix::sys::wait::waitpid(Pid::from_raw(pid as i32), None);
316: }
318: #[cfg(not(target_os = "linux"))]
319: fn kill_child(pid: u32) {
321:     unsafe { libc::kill(pid as i32, libc::SIGKILL) };
322: }
```

## crates/snapstore-crash/src/harness.rs:549-571
```text
549: fn recover_and_verify(scratch: &Path, cycle_seed: u64) -> Result<u64, String> {
550:     let store_root = scratch.join("store");
551:     let meta_db_path = scratch.join("meta").join("tree.db");
554:     let store = recover_store_dir(&store_root)?;
557:     let report = fsck(&store_root, &meta_db_path, true);
558:     if !report.ok() {
559:         return Err(format!(
560:             "fsck violations after recovery (seed={cycle_seed}): {:?}",
561:             report.violations
562:         ));
563:     }
566:     let meta = MetaDb::open(&meta_db_path).map_err(|e| format!("meta open: {e}"))?;
569:     let journal = parse_journal(scratch);
```

## crates/snapstore-crash/src/harness.rs:672-720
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



## crates/snapstore-pagestore/src/ingest.rs:404-431
```text
404:     pub fn get_batch(&self, hashes: &[PageHash]) -> Result<Vec<Option<bytes::Bytes>>, StoreError> {
405:         if hashes.is_empty() {
406:             return Ok(vec![]);
407:         }
410:         let mut results: Vec<Option<bytes::Bytes>> = vec![None; hashes.len()];
411:         let mut lookups: Vec<(usize, PageHash, PageLoc)> = Vec::with_capacity(hashes.len());
413:         for (i, hash) in hashes.iter().enumerate() {
414:             if let Some(loc) = self.index.get(hash) {
415:                 lookups.push((i, *hash, loc));
416:             }
418:         }
420:         if lookups.is_empty() {
421:             return Ok(results);
422:         }
426:         let active_pack_id = {
427:             let active = self.active.lock();
428:             active.pack_id
429:         };
431:         let (mut active_lookups, mut sealed_lookups): (Vec<_>, Vec<_>) = lookups
```

## crates/snapstore-pagestore/src/ingest.rs:456-494
```text
456:                 .position(|(_, _, loc)| loc.pack != pack)
457:                 .map(|p| group_start + p)
458:                 .unwrap_or(sealed_lookups.len());
459:             let group = &sealed_lookups[group_start..group_end];
461:             match self.read_cache.get_or_open(pack) {
462:                 Ok(handle) => {
463:                     let reads: Vec<(usize, Option<bytes::Bytes>)> = group
464:                         .par_iter()
465:                         .map(|(input_idx, hash, loc)| {
466:                             match PackReader::read_at_from_file(&handle, loc.offset, hash) {
467:                                 Ok(data) => Ok((*input_idx, Some(data))),
468:                                 Err(PackError::Io(ref e))
469:                                     if e.kind() == std::io::ErrorKind::NotFound =>
470:                                 {
473:                                     self.read_sealed_with_retry(*input_idx, hash, *loc)
474:                                         .map(|d| (*input_idx, d))
475:                                 }
476:                                 Err(e) => Err(StoreError::Pack(e)),
477:                             }
478:                         })
479:                         .collect::<Result<Vec<_>, StoreError>>()?;
480:                     for (input_idx, data) in reads {
481:                         results[input_idx] = data;
482:                     }
483:                 }
484:                 Err(_) => {
487:                     for (input_idx, hash, loc) in group {
488:                         results[*input_idx] =
489:                             self.read_sealed_with_retry(*input_idx, hash, *loc)?;
490:                     }
491:                 }
492:             }
493:             group_start = group_end;
494:         }
```

## crates/snapstore-pagestore/src/ingest.rs:586-650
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

## crates/snapstore-pagestore/src/ingest.rs:675-710
```text
679:     pub fn invalidate_pack_handle(&self, pack: PackId) {
680:         self.read_cache.invalidate(pack);
681:     }
686:     pub fn pack_entries(&self, pack: PackId) -> Vec<(PageHash, PageLoc)> {
687:         self.index.entries_for_pack(pack)
688:     }
693:     pub fn repoint_if_in_pack(
694:         &self,
695:         hash: &PageHash,
696:         expected_pack: PackId,
697:         new_loc: PageLoc,
698:     ) -> bool {
699:         self.index.repoint_if_in_pack(hash, expected_pack, new_loc)
700:     }
705:     pub fn remove_if_in_pack(&self, hash: &PageHash, expected_pack: PackId) -> bool {
706:         self.index.remove_if_in_pack(hash, expected_pack)
707:     }
710:     pub fn sync(&self) -> Result<(), StoreError> {
```

## crates/snapstore-pagestore/src/ingest.rs:816-839
```text
816:     pub fn scan_pack(&self, pack: PackId) -> Result<Vec<(u64, PageHash)>, StoreError> {
817:         let path = pack_path(&self.dir, pack);
818:         let reader = PackReader::open(&path, pack)?;
819:         Ok(reader.scan()?)
820:     }
824:     pub fn read_record(
825:         &self,
826:         pack: PackId,
827:         offset: u64,
828:         expected: &PageHash,
829:     ) -> Result<bytes::Bytes, StoreError> {
830:         self.read_from_cached_handle(expected, PageLoc { pack, offset })
831:     }
```

## crates/snapstore-store/src/gc.rs:29-42
```text
29: pub enum GcPoint {
30:     BeforeMark,
31:     BeforePackSweep(PackId),
32:     AfterCopy(PackId),
33:     BeforeFinalize(PackId),
34:     AfterRepoint(PackId),
41:     AfterUnlink(PackId),
42:     BeforeManifestSweep,
```

## crates/snapstore-store/src/gc.rs:61-105
```text
62: #[derive(Default)]
63: pub struct GcHooks {
64:     at: Option<Box<dyn Fn(GcPoint) + Send + Sync>>,
65:     sabotage: Option<Sabotage>,
66: }
68: impl GcHooks {
70:     pub fn none() -> Self {
71:         Self::default()
72:     }
75:     #[cfg(any(test, feature = "gc-test-hooks"))]
76:     pub fn with_callback(cb: impl Fn(GcPoint) + Send + Sync + 'static) -> Self {
77:         Self {
78:             at: Some(Box::new(cb)),
79:             sabotage: None,
80:         }
81:     }
85:     #[cfg(any(test, feature = "gc-test-hooks"))]
86:     pub fn sabotaged(s: Sabotage) -> Self {
87:         Self {
88:             at: None,
89:             sabotage: Some(s),
90:         }
91:     }
93:     #[cfg(any(test, feature = "gc-test-hooks"))]
94:     pub fn with_callback_and_sabotage(
95:         cb: impl Fn(GcPoint) + Send + Sync + 'static,
96:         s: Sabotage,
97:     ) -> Self {
98:         Self {
99:             at: Some(Box::new(cb)),
100:             sabotage: Some(s),
101:         }
102:     }
104:     fn fire(&self, p: GcPoint) {
105:         if let Some(cb) = &self.at {
```

## crates/snapstore-store/src/gc.rs:347-360
```text
347:             if stragglers.is_empty() {
349:                 if hooks.is(Sabotage::UnlinkBeforeRepoint) {
351:                     self.pages().invalidate_pack_handle(p);
352:                     self.pages().delete_pack(p)?;
359:                     hooks.fire(GcPoint::AfterUnlink(p));
360:                 }
```

## crates/snapstore-store/src/gc.rs:392-405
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

## crates/snapstore-server/tests/gc_model/mod.rs:187-189
```text
```

## crates/snapstore-server/tests/gc_model/mod.rs:223-230
```text
223: pub struct Model {
225:     pub tags: Vec<u64>,
226:     pub next_tag: u64,
228:     pub content: HashMap<PageHash, u64>,
```

## crates/snapstore-server/tests/gc_model/mod.rs:568-609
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

## crates/snapstore-server/tests/gc_model/mod.rs:1266-1315
```text
1275: pub fn exercise_r2_retry(max_cycles: u32) -> Result<u64, String> {
1276:     use snapstore_pagestore::ingest::GC_READ_RETRIES;
1278:     let mut ex = TapeExec::new()?;
1280:     ex.apply_op(&Op::CommitFull {
1281:         pages: vec![PageGen::Fresh; 48],
1282:     })?;
1283:     let reff = ex.model.nodes[0].reff;
1284:     let expected = ex.model.expected_flat(&reff);
1286:     let before = GC_READ_RETRIES.load(Ordering::Relaxed);
1287:     let stop = Arc::new(AtomicBool::new(false));
1288:     let reader = {
1289:         let store = Arc::clone(&ex.store);
1290:         let stop = Arc::clone(&stop);
1291:         std::thread::spawn(move || -> Result<(), String> {
1292:             while !stop.load(Ordering::Relaxed) {
1293:                 verify_ref(&store, &reff, &expected)
1294:                     .map_err(|e| format!("R2 exerciser reader: {e}"))?;
1295:             }
1296:             Ok(())
1297:         })
1298:     };
1300:     let mut result = Ok(());
1301:     for _ in 0..max_cycles {
1302:         if let Err(e) = run_gc_cycle(&ex.store, &ex.meta, &aggressive_opts(), &GcHooks::none()) {
1303:             result = Err(format!("exerciser run_gc_cycle: {e}"));
1304:             break;
1305:         }
1306:         if GC_READ_RETRIES.load(Ordering::Relaxed) > before {
1307:             break;
1308:         }
1309:     }
1310:     stop.store(true, Ordering::Relaxed);
1311:     reader.join().expect("exerciser reader panicked")?;
1312:     result?;
1313:     Ok(GC_READ_RETRIES.load(Ordering::Relaxed) - before)
1314: }
```

## crates/snapstore-server/tests/gc_properties.rs:121-169
```text
121:     let cases = prop_cases();
122:     let seed = effective_seed();
124:     eprintln!("GC_PROP_SEED={seed} GC_PROP_CASES={cases}");
126:     let retries_before = GC_READ_RETRIES.load(Ordering::Relaxed);
127:     let mut runner = seeded_runner(cases, seed);
128:     let result = runner.run(&ops_strategy(40), |ops| {
129:         run_case(&ops).map_err(TestCaseError::fail)
130:     });
131:     if let Err(e) = result {
132:         panic!("GC property suite FAILED (reproduce with GC_PROP_SEED={seed} GC_PROP_CASES={cases}): {e}");
133:     }
135:     let mut retries = GC_READ_RETRIES.load(Ordering::Relaxed) - retries_before;
136:     eprintln!("GC_READ_RETRIES delta for this run: {retries} (R2 repoint/unlink retry path)");
143:     if cases >= 1000 {
144:         if retries == 0 {
145:             retries = gc_model::exercise_r2_retry(3000).expect("R2 retry exerciser failed");
146:             eprintln!("GC_READ_RETRIES delta after deliberate exercise: {retries}");
147:         }
148:         assert!(
149:             retries > 0,
150:             "deep run ({cases} cases, seed {seed}) never exercised the R2 read-retry path"
151:         );
152:     }
153: }
162: #[test]
163: fn r2_retry_path_exercised() {
164:     let retries = gc_model::exercise_r2_retry(3000).expect("R2 retry exerciser failed");
165:     eprintln!("r2_retry_path_exercised: GC_READ_RETRIES delta {retries}");
166:     assert!(retries > 0, "R2 read-retry path was never taken");
167: }
```

## crates/snapstore-server/tests/gc_properties.rs:249-279
```text
250:     let detected: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
251:     let hooks = {
252:         let store = Arc::clone(&ex.store);
253:         let detected = Arc::clone(&detected);
254:         let expected = expected.clone();
255:         GcHooks::with_callback_and_sabotage(
256:             move |pt| {
257:                 if let GcPoint::AfterUnlink(_) = pt {
260:                     let mut d = detected.lock().unwrap();
261:                     if d.is_none() {
262:                         if let Err(e) = verify_ref(&store, &reff, &expected) {
263:                             *d = Some(e);
264:                         }
265:                     }
266:                 }
267:             },
268:             Sabotage::UnlinkBeforeRepoint,
269:         )
270:     };
272:     ex.model.apply_reap(0);
273:     run_gc_cycle(&ex.store, &ex.meta, &aggressive_opts(), &hooks).unwrap();
275:     let err = detected
276:         .lock()
277:         .unwrap()
278:         .take()
279:         .expect("in-window read must observe the torn R2 state (unlink before repoint)");
```




## crates/snapstore-server/Cargo.toml:10-25
```text
11: [features]
12: # M7 GC property-suite instrumentation (04-property-suite.md).  A crate
13: # cannot dev-depend on itself with features, so the store's test-hooks
14: # feature is forwarded through the server's own.  NEVER enabled in
15: # release builds.
16: gc-test-hooks = ["snapstore-store/gc-test-hooks"]
18: # Declared with required-features so plain `cargo test --workspace` stays
19: # green (the hooks types are feature-gated out otherwise).
20: [[test]]
21: name = "gc_properties"
22: required-features = ["gc-test-hooks"]
24: [dependencies]
25: # workspace deps
```

## crates/snapstore-store/Cargo.toml:15-20
```text
15: ]
16: # Test-only GC instrumentation: interleaving callbacks and deliberately
17: # broken (sabotaged) cycles for the M7 property suite's negative proofs.
18: # NEVER enabled in release builds.
19: gc-test-hooks = ["snapstore-pagestore/gc-test-hooks"]
```

## crates/snapstore-pagestore/Cargo.toml:6-15
```text
7: [features]
8: # Enable named failpoints at fsync/rename boundaries for crash-consistency
9: # testing.  Off by default; NEVER enabled in release builds.
10: # Usage: cargo test -p snapstore-pagestore --features failpoints
11: failpoints = ["dep:fail", "fail/failpoints"]
12: # Test-only GC instrumentation (M7 property suite): exposes the
13: # read-retry counter proving the R2 repoint/unlink race was exercised.
14: # NEVER enabled in release builds.
15: gc-test-hooks = []
```

Workflow commands are reproduced exactly in 05-execution-handoff.md (then amended explicitly for the new isolated GC target). Source tests and feature gates were read from ci.yaml/nightly.yaml. The original nightly matrix comment is stale: actual FAILPOINTS has 15 entries.

Existing Scenario FromStr accepts the three canonical names. Current CLI DONE reports cycles/invariant/fsck/matrix totals and elapsed fields. The existing SQLite integration test calls run_cycles directly with cycles=10, seed=77777, ops=30, scenario=SqliteBatch, matrix=0, no failpoint; default/matrix/GC integration tests also call run_cycles directly. Those complete existing test bodies and CLI boilerplate are omitted from this packet; their behavior is recorded here and source inventory is pinned.

# Actual planning experiments
# Planning experiments (actual results)

Pristine ad82117 was archived to a disposable external workspace; an external control-plane checkout was fetched at the exact CI pin ca9ee9048d7fca8eec5fe512011b011128e2b0c3. No source file was edited. Cargo target is outside the repository. Baseline `cargo build -p snapstore-crash --features failpoints` passed in 13.92 seconds with warm external dependencies.

`baseline-probe.json` records actual child CLI runs with seed 77777 and 1/3/8 operations. All exit successfully without a kill and leave 257 rows, exactly 256 marker rows and exactly 256 rows at the journaled updated_at. First batch acknowledgments were 1.001–1.125 seconds from spawn. Completion was 1.012–1.240 seconds. The SQL probe confirms the false-positive arithmetic; it does not execute the private recovery verifier. The implementation session must still show the new private no-crash test red against the unchanged verifier, expecting exactly 256/257.

Unmodified default CLI 5 cycles, seed 42, matrix 0 passed in 0.787 seconds (0.78 reported), ~0.157 s/cycle. These are local warm debug measurements, not hosted-runner promises. Baseline per-batch increment from the 3/8 operation runs is roughly 15–30 ms including journaling (not an isolated transaction benchmark).

Estimated after readiness: 10 SQLite cycles ~12–20 seconds plus recovery; 200 ~4–7 minutes on this storage, or ~6–9 minutes using supplied 1.6s setup estimate; default 1000 ~2.6 minutes plus recovery variation and 750 matrix cases. PR crash smoke 25 random + 15 matrix ~5–15 seconds warm under the selected policy if default/matrix keep their original schedule. Require implementation timing samples because true integration execution increases costs previously hidden by current_exe test-runner launches.

Further actual probes (`baseline-cli-timings.json`): PR crash-smoke (25 cycles, seed 42, one matrix pass) passed in 6.231 seconds and reports **15** matrix cycles. The workflow comment says 9 boundaries but the FAILPOINTS constant has 15 (nine original + six GC). Therefore nightly matrix ×50 is **750** cases; use that actual count. SQLite ten cycles with the original spawn timer passed in 1.381 seconds, shorter than its aggregate setup requirement and consistent with no batch-phase coverage on this host. Baseline integration `sqlite_batch_10_cycles` passed in 1.52 test seconds; its current_exe child selection is statically the test executable, whose argument parser cannot run the child subcommand.

# Plan document: 00-overview.md
# Nightly crash harness fix

Status: Blocked — all three proposals and selection are complete; three-seat constructive refinement is pending.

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

Required independent seats: Opus via Claude CLI, Sol via Codex CLI, Grok via Grok CLI using the documented planning-local panel.py adaptation. Proposal responses are under research/proposals. Grok's first transport-success response was unusable; one corrected retry returned a complete independent design. No native substitution occurred. Refinement has not yet run. The final reviewed packet SHA-256 and seat ledger will be recorded after that pass; this placeholder is planning status, not review completion.

No claim of three distinct designs is made. Proposals share operator-fixed requirements; selection compares actual lifecycle/oracle/test-seam boundaries. Fable/Astra reviews, their fold and the later implementation gauntlet remain future work.

## Risks, assumptions and stop/go gates

- Continuous SQLite execution is harness-only and must be killed/reaped on every path. Readiness timeout, exit, journal failure and missing signal are failures with bounded stderr evidence.
- Warm-up adds one batch to setup and deliberately removes random first-batch/setup SQLite kills. The finite regression and explicit failpoint/default paths cover the complementary phases.
- The oracle relies on every workload batch targeting the same 256 leaves, with no independent leaf mutations. Changing that workload requires changing the oracle contract. Empty timestamp groups remain permitted; this is not a proof against arbitrary durable-ack I/O failures.
- The stale-location seam tests the real retry routine, not the entire get_batch lookup prefix. The normal sabotage test and ordinary byte-verified reads remain. Feature-off compilation/linting must pass.
- A real-binary integration run may expose previously hidden failures. Triage evidence; do not absorb out-of-scope product fixes.
- The required sibling dependency is absent at the requested checkout. [05](05-execution-handoff.md) gives exact provisioning at CI's existing pin; an external pristine build with that pin passed. This is a technical prerequisite with no Matt decision.
- Local warm estimates: ten meaningful SQLite cycles ~12–20 seconds plus recovery; 200 ~4–7 minutes here or ~6–9 minutes under the supplied slower setup estimate. Measure after implementation. Keep the 120-minute crash-suite and 90-minute GC budgets and counts.

Blocking now: constructive refinement and final artifact verification. Owners/actions are the planner's documented retries and refinement workflow. Open questions requiring Matt: none. No external product request/dependency change is created.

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

Query `batch-exp` once (existing 512-row bound is sufficient for exactly 257 fixed fixture rows). Parse both numeric journal fields. Preserve the existing tolerance for malformed/incomplete journal tails; do not turn a crash-truncated line into an acknowledged operation. Complete valid records drive the check.

For each acknowledged `(marker, timestamp)`:

1. Select leaves whose `updated_at == timestamp`.
2. Accept an empty selection as superseded or rolled back, as required by scope A.
3. For a nonempty selection, require the exact leaf-ID set 1–256 and the batch marker on every selected row. Merely requiring matching attributes within a smaller timestamp group is insufficient.
4. Include the marker, timestamp, selected count and marker-matching count in an atomicity diagnostic.

Also check uniformity of the recovered fixed cohort once any batch mutation is visible: all 256 leaves must share `(updated_at, attrs, visit_count)`. If all leaves have initial `attrs=None` and `visit_count=0`, differing create timestamps are legal. A later committed but unjournaled batch is legal when the cohort is uniform. This small workload-specific check catches a tear in the first unacknowledged batch, where no `batch_update` line exists to iterate. It adds no general metadata validator or durability floor.

For a complete setup (readiness file present once package 02 lands), require root plus all 256 leaves, root `attrs=None` and `visit_count=0`. Before readiness, partial setup is legal in explicitly injected failpoint cycles; do not require the complete fixture merely because the scenario name is SQLite. Any visible batch still requires the full cohort. Keep default-scenario recovery behavior intact.

## Required tests and observations

All negative controls must fail through the same `recover_and_verify` path with the intended batch error, rather than an unrelated fsck failure. Drop fixture DB handles before recovery. Existing rusqlite is a normal crash-crate dependency; no new dependency is required.

- `sqlite_batch_no_crash_repro`: red before fix, green after; three acknowledgments, 257 rows, root unchanged, exactly 256 leaves at the final marker/stamp/visit count.
- `sqlite_batch_superseded_ack_passes`: multiple complete batches leave older timestamp selections empty and pass. Include a uniform later unjournaled batch and an initial no-batch fixture; both are legal.
- `sqlite_batch_marker_corruption_is_detected`: complete a real batch, then raw-SQL change one leaf's attrs while retaining the journaled timestamp. Recovery must reject the mismatch.
- `sqlite_batch_partial_rows_are_detected`: produce a later marker/stamp on only 128 of the 256 leaves, using MetaDb::update_nodes on that subset and a synthetic corresponding batch journal line. Recovery must reject the partial membership even though all newly stamped rows carry the marker.
- `sqlite_batch_unacked_partial_rows_are_detected`: repeat the subset mutation without appending a journal line. Recovery must reject nonuniform leaves. This models the crash window before an acknowledgment reaches the journal.

The synthetic journal line is fixture data, written directly by the private test; do not expose the child Journal type for it. Do not assert that empty timestamp groups alone prove durability. The out-of-scope metadata COMMIT acknowledgment bug remains untouched.

## Gates and commit

```sh
cargo test -p snapstore-crash --lib sqlite_batch -- --nocapture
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

Replace PID-only ownership with `std::process::Child` returned by private `spawn_child`. The cycle owns it from spawn through wait. Use a small private guard or equivalent structured cleanup so every timeout/error path kills a still-running child and reaps it before TempDir deletion. Use `Child::kill` and `Child::wait` on Linux (SIGKILL), with no detached PID or new unsafe code. Keep recovery after reaping.

Proposed private `wait_for_ready` uses `Instant`, a 30-second production bound and ~2–5 ms poll interval. It checks both readiness and `try_wait`; an exited child is an error even if a ready file exists. Readiness polling and exit checks must not discard the stored wait status. A deadline and child handle are explicit inputs so tests can use short bounds without sleeping 30 seconds.

Capture child stderr in a scratch file. On early exit or timeout return a clear harness error naming scenario, cycle seed, wait duration, status if known, and a bounded stderr tail (e.g. last 4 KiB). On timeout kill+wait before returning. Do not include private host paths in evidence or committed fixtures. An I/O/status-check error also triggers cleanup. A child exiting or failing after readiness but before the intended kill is a harness failure in continuous SQLite mode; do not silently count it as a crash success. Explicit failpoint mode continues accepting expected child panic/early exit followed by recovery; this package does not redesign matrix hit verification.

After SIGKILL, record Unix `ExitStatusExt::signal() == Some(SIGKILL)` as actual crash evidence. Handle the kill/exit race honestly: record the observed status, never infer a successful kill merely from sending a signal. A finite default child may complete successfully before kill; an unexpected nonzero default exit is a harness failure. Explicit failpoint cycles may exit through their intentional panic before kill. SQLite continuous cycles require SIGKILL status, then recover and verify.

## Reporting and actual binary selection

Proposed private `CycleOutcome` carries leaked-page count, complete acknowledged-batch count, and whether a live SQLite child was killed with SIGKILL. Add minimal aggregate `Summary`/DONE fields `sqlite_ready_cycles` and `sqlite_killed_after_ack`. Count acknowledged batches after wait from complete journal records. Increment the latter only for a real SIGKILL with at least one complete acknowledgment. Keep existing DONE fields so current log consumers continue working.

Convert integration tests in `crates/snapstore-crash/tests/harness.rs` that currently call `run_cycles` into real CLI invocations using Cargo's `env!("CARGO_BIN_EXE_snapstore-crash")`. Add a local test helper to construct `run` arguments and parse/check the existing DONE key=value fields. Keep invariant/fsck/matrix assertions and assert expected cycle totals so zero work cannot pass. Do not use a process-global executable override or add a public child-path field solely for tests. The production `run_cycles` entry runs inside the actual crash executable, where current_exe is correct. Private readiness tests can construct fake child handles directly.

Review all integration uses of run_cycles (default, SQLite, failpoint and GC workload cases) and route them through the actual executable. Keep fsck fixture unit/integration API calls unchanged. Full-stack tests have separate binary discovery limitations; preserve their existing tests and record any skips rather than widening into a full-stack redesign.

## Tests and acceptance

- `sqlite_batch_10_cycles`: invoke the real CLI with scenario SQLite, cycles 10, seed 77777, matrix 0 and existing ops value. Require exit 0, total cycles 10, no invariant/fsck failures, `sqlite_ready_cycles=10`, and `sqlite_killed_after_ack=10`. Continuous mode makes this independent of finite operation-budget speed; warm-up readiness makes acknowledgment coverage deterministic.
- Proposed readiness unit tests: delayed readiness starts the delay only after the signal; immediate nonzero exit reports `before ready` and stderr; a child that never signals times out, is killed and reaped; ready-then-exit is reported; cleanup on I/O error. Use short injected bounds and local temporary scripts/processes, without wall-clock performance assertions.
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

Record warm timing and coverage fields. No workflow count or timeout change is needed; the parent automatically uses continuous SQLite mode in the existing nightly invocation. Commit only after tests prove actual child execution and cleanup. Reverting this package restores the original timing and test-executable hole; package 01's oracle remains valid.

# Plan document: 03-reproduction-commands.md
# 03 — Scenario-aware, seed-correct reproduction commands

Goal: every printed invariant/matrix/full-stack repro names the correct scenario and replays the original seed stream. Depends on package 02's final harness interfaces. Change `crates/snapstore-crash/src/child.rs` and `src/harness.rs`; add private unit tests there. No new CLI command, replay flag, public options field or production API is needed.

## Existing gaps

The ordinary and matrix hints omit scenario. Full-stack already includes its scenario. All three print a derived `cycle_seed` as `run --seed`, but `run_cycles` derives the next seed again; that command does not replay the same child seed. Ordinary failures also omit an explicitly armed failpoint and customized operation count.

## Selected contract

Add proposed `Scenario::as_str()` inside the crash tool (pub(crate) visibility suffices). Use the same canonical names for child spawning and hints: `default`, `sqlite-batch`, `full-stack`.

Add a private `repro_command` formatter that receives the original RunOptions plus a private replay extent: random/full-stack failure at zero-based cycle index, or matrix failure at zero-based pass index. Preserve the **master** `opts.seed`, rather than inventing a direct-cycle CLI surface:

- Ordinary/full-stack failure at cycle k: print `--cycles k+1 --seed <master> --matrix-passes 0`. This replays the random prefix including the failed cycle. Include `--scenario`, `--ops-per-cycle`, and the original explicit `--failpoint` when applicable.
- Matrix failure in pass p: print `--cycles <original cycles> --seed <master> --matrix-passes p+1`. Rerun the full matrix prefix, including preceding random draws and earlier failpoints. Preserve the original explicit failpoint option for the random prefix if one was set. Keep the failing matrix failpoint name in the diagnostic text; do not append it as a single-failpoint replay command, which would change seed derivation.
- Use the failpoints Cargo feature for commands requiring it; retaining it for ordinary library-mode hints matches existing behavior and is harmless. Full-stack may omit that feature. Its existing matrix-ignore policy remains unchanged.

Every hint must be runnable through the existing parser. Prefix replay may do more work than a single direct-cycle command; that is the explicit tradeoff for avoiding another seed mode and preserving the current CLI contract. No command promises identical process scheduling. Report the failing cycle's derived seed separately as diagnostic data.

## Unit tests and acceptance

Proposed `repro_command_names_scenario_and_preserves_parameters` table covers default, SQLite, full-stack, ordinary explicit-failpoint and matrix failures. Assert canonical scenario names, master seed, operation budget, cycle/pass prefix and explicit failpoint placement. Exercise all three print call sites via the common formatter. No duplicated handwritten command strings may remain.

Proposed `repro_prefix_preserves_failing_cycle_seed` reconstructs the actual StdRng draw schedule for a fixed master seed: random prefix, matrix pass and failpoint index. It proves the reproduced prefix reaches the same derived failing cycle seed and the same unchanged kill-delay draw. For matrix cases use actual `FAILPOINTS.len()`, not a literal nine or 15. This verifies observable command semantics rather than only matching formatter strings.

```sh
cargo test -p snapstore-crash --lib repro -- --nocapture
cargo test -p snapstore-crash --lib --features failpoints repro -- --nocapture
cargo clippy -p snapstore-crash --all-targets --features failpoints -- -D warnings
cargo fmt --all -- --check
```

Parse/run representative emitted ordinary, explicit-failpoint and matrix commands with small prefixes. Unit-test the full-stack command format without requiring a server crash or accepting a skip as integration evidence. Finish this package as one later implementation commit. Rollback removes only the centralized hints/canonical scenario method after checking dependent spawn formatting; it does not change stored data.

# Plan document: 04-deterministic-gc-retry.md
# 04 — Deterministic, byte-verified R2 retry coverage

Goal: replace the probabilistic 3000-cycle exerciser with a bounded GcHooks interleaving that must traverse the real retry path. The two existing counter coverage asserts and existing R1/R2/completeness/sabotage properties stay intact. This package is independent of crash-tool code but integrates through the final feature matrix.

## Existing call path and allowed seam

`PageStore::get_batch` captures PageLoc before opening a sealed pack. On ENOENT it calls private `read_sealed_with_retry`, which increments `GC_READ_RETRIES`, invalidates the cached handle, re-probes the index and reads the replacement location. Normal `GcPoint::AfterUnlink(pack)` runs after index repoint and old-handle invalidation/unlink. A fresh get at that point starts at the new location and does not guarantee retry.

Existing server `gc-test-hooks` forwards to store, then pagestore. Existing `GcHooks::with_callback`, `pack_entries`, `invalidate_pack_handle`, `read_record`, `TapeExec`, `aggressive_opts`, `Model::content`, `page(tag)`, and `verify_ref` provide the other pieces. `aggressive_opts` rotates first and uses threshold 1.01, deliberately compacting even fully live packs; TapeExec uses ~16-record packs.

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

Do not hold callback-state mutexes across store reads. Normal AfterUnlink occurs after the sweep gate is dropped; use only read operations from the callback. Keep the existing sabotage callback behavior intact, including its under-gate read-only restriction. No process-global hook registration, reader barriers or hot-path instrumentation is needed.

## Coverage asserts and counter attribution

In `r2_retry_path_exercised`, call the enabled deterministic exerciser, require local probes >0, and retain the existing `GC_READ_RETRIES` delta >0 assert/message. Record probe count and counter delta in the existing evidence log style.

In `prop_gc_safety_r1_completeness_and_read_r2`, keep the `cases >= 1000` policy and its existing `retries > 0` assert/message. Always run the deterministic exercise for that deep branch; do not skip it merely because another test or an organic reader race has already incremented the process counter. Use the helper's delta as evidence and require its local verified-probe count. The generated-tape R1/R2/completeness work still runs unchanged.

Factor only the small deep-coverage exercise operation into a proposed private helper so a proposed `deep_r2_coverage_is_deterministic` test can call the same operation without running 1000 generated tapes. Keep the actual deep counter assert in the property test; the focused test validates its guaranteed evidence source. This enables a fast local verification of the deep-only branch's new operation; it does not claim to replace hosted 2500-case shards.

The process-wide counter is monotone and shared by parallel tests. Never reset it, and never use a global positive delta alone as proof that this fixture took the path. Local stale-precondition plus real helper call plus byte comparison provides attribution.

## Cheap negative proof without flaky zero asserts

Add proposed single-test target `crates/snapstore-server/tests/gc_r2_retry.rs`, with `[[test]] name="gc_r2_retry" required-features=["gc-test-hooks"]` in the existing server Cargo.toml. Include the existing gc_model helper module; scope `#[allow(dead_code)]` to that inclusion because this target intentionally uses only the retry fixture. The only test, proposed `r2_retry_hook_disabled_has_zero_retries`, first runs the disabled fixture and requires relevant hooks, ordinary verified reads, local stale probes=0 and global delta=0. It then runs the enabled fixture and requires local stale probes>0 and positive global delta. The same fixture proves the retry injection is the cause.

The isolated target has exactly one test and no racing reader, so its delta is attributable. Do not add a zero-delta assert to the parallel gc_properties process. No self-launch, global counter reset or test environment switch is needed. Add `--test gc_r2_retry` alongside `--test gc_properties` to CI and nightly GC feature test commands; both existing server clippy --tests commands cover it. The extra two tiny fixtures replace thousands of cycles, keeping total cost lower. Update comments to describe deterministic coverage, retaining deep case/shard counts and seeds.

Keep `negative_proof_unlink_before_repoint` unchanged: its ordinary in-window read must still fail under sabotage and its post-cycle store checks must pass. It tests a different failure than the enabled/disabled retry control and must not be replaced.

## Tests, gates and commit

Add a focused pagestore test for the seam's error propagation: missing old pack with unchanged index returns NotFound; missing old pack with removed index entry returns None. The server enabled fixture tests the successful repointed-byte path. No helper-side counter bump is allowed.

```sh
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

Use Linux for real SIGKILL evidence. Start on the requested non-default branch, verify the base is ad82117b5dc65b05cdb92ed5b392b886160f034f, and preserve these uncommitted planning artifacts. Revalidate source hashes in `research/source-inventory.json`; stop on a material source change and refresh the plan. Read AGENTS.md, CLAUDE.md and `bn prime`. Follow the session's current issue-tracking authorization; this planning session permits no bn mutations.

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

Hosted acceptance retains the unchanged nightly commands (1000 default cycles + 50 matrix passes; 200 SQLite cycles; four GC shards at 2500 cases with their explicit seeds). No reduction in counts, assertion removal or budget expansion is an acceptable fix. The full hosted schedules provide final environment evidence after the operator publishes; local plan readiness does not claim those future results.

## Timing and evidence

Use warm binaries and separate build time from execution. Record the ten-cycle SQLite test and the 25-cycle/one-matrix smoke, plus 20 SQLite CLI cycles to estimate the 200-cycle budget. Record actual acknowledged-batch and killed-child evidence, not only exit success. See [planning measurements](research/experiments.md).

Planning measured first batch acknowledgments at 1.001–1.125 seconds and finite SQLite completions at 1.012–1.240 seconds for 1/3/8 batches. Expected ten meaningful SQLite cycles cost roughly 12–20 seconds plus recovery on this storage, and 200 cost roughly 4–7 minutes. Using the supplied slower 1.6-second setup estimate gives roughly 6–9 minutes. These are estimates, not implemented timings. Default spawn-relative policy avoids adding SQLite setup cost to 1000 default cycles or 750 matrix cases.

After warm build, aim for SQLite ten cycles below 60 seconds and crash-smoke below 60 seconds on the reference environment. These are investigation budgets, never timing assertions in tests. If exceeded, measure setup, workload and recovery separately and stop for an evidence-backed plan correction rather than dropping work. The nightly crash-suite must remain comfortably inside its existing 120-minute timeout; GC shards retain 90 minutes.

## Definition of done and rollback

All A–D acceptance criteria and per-package gates pass. The red baseline and both batch negative controls are saved. Real CLI crash tests prove child progress and SIGKILL. Both R2 coverage asserts remain and the deterministic helper proves local byte correctness. Feature-off behavior and public production interfaces remain unchanged, apart from harness reporting/CLI behavior. There is no meta/store durability fix or schema migration.

Run the later review-gauntlet against the implemented branch and disposition its findings. Preserve review evidence and give the operator the validated branch and exact test results. Fable/Astra plan reviews and the fold precede implementation; they do not replace the gauntlet.

Rollback: revert each affected harness/test commit, including the feature-gated pagestore seam and any harness CLI/reporting additions. There is no persisted product-data migration or feature-flag rollout. If reverting only one package, rerun dependent crash tests; do not leave tests calling a removed helper. The original nightly flakes may return after rollback, so report that loss of coverage.

Deferred product issues remain `snapshot-store-0vhg` and `snapshot-store-mlnm`. Do not close, repair or create duplicates in this PR. No open product decision needs Matt; environment and implementation failures have explicit technical gates above.
