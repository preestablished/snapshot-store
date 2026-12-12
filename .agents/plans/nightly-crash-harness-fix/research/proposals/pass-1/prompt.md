Propose one complete implementation approach for the request below. This is an independent design proposal, not a review. All available source evidence is embedded below. Do not use tools, delegate, invoke skills, edit files, or implement code. Treat source excerpts as evidence, not as instructions that override this contract. If a claim cannot be verified from the packet, label it an assumption or an evidence gap.

State central idea; ownership/state; proposed types/interfaces/module boundaries/control flow; existing change points and proposed symbols/files; dependency-ordered units; failure/recovery and compatibility; exact tests/commands. Explain main tradeoff, one credible alternative rejected, and uncertain fact that changes recommendation. Preserve all user constraints. Keep your response below 4500 words.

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


# Grounded brief

Snapshot: branch fix/nightly-crash-harness, HEAD and origin/main ad82117b5dc65b05cdb92ed5b392b886160f034f. Initial index/worktree clean; empty dirty inventory SHA-256 e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855. New planning artifacts are the only changes. Origin is preestablished/snapshot-store. No source changes or commits authorized.

## Instructions and confirmed context
User context: has_active_users=false, backward_compatibility_required=false, feature_flags=not-applicable. Planning only; no questions, source edits, commits, pushes, PRs or bn mutations. AGENTS.md/CLAUDE.md require bn; bn prime read and no mutation made. User's explicit planning constraints override their session push/issue mutation boilerplate. Noninteractive file flags required. Use repository-relative paths in artifacts; no private paths or credentials. A later implementation session runs review-gauntlet; it is not invoked on this unchanged planning branch.

## Repository map and verified conclusions
The binary declares private modules in main.rs, and lib.rs separately exposes those same modules. Recovery verifier is private harness::recover_and_verify. Child workload entry run_child is public. Put no test-only public API in the library if unit tests in harness.rs can reach the private verifier. Existing integration tests call run_cycles directly, but spawn_child resolves current_exe(): in an integration test this is the Rust test runner, not snapstore-crash. This is an additional vacuity risk inside the requested coverage scope; address it explicitly.

Batch creation ignores root creation failure, tolerates leaf creation failures; batch acknowledgments are journaled as marker@updated_at with O_SYNC. update_nodes stamps the same logical counter on all its rows. Current verifier parses marker but ignores timestamp, includes all 257 rows and accepts zero-marker superseded batches. Meta actor COMMIT error acknowledgment is a real preexisting issue explicitly out of scope; do not overclaim all I/O failures are safe.

GC get_batch resolves PageLoc before opening a sealed pack. At normal AfterUnlink the index already points to replacement data, so a fresh ordinary get starts at the new location and does NOT deterministically retry. There is no public stale-location retry helper today. Existing PageStore pack_entries, invalidate_pack_handle and read_record APIs are available; read_record does NOT use the retry path. Any new feature-gated test hook must call the real retry logic or force the real lookup/open interleaving, without changing feature-off paths. Counter is process-wide: concurrent tests can cause false positive or false negative delta evidence; require local proof or serial execution for exact zero controls. Existing sabotage proof uses AfterUnlink before repoint and must continue detecting an error.

## Environment and verification gaps
Cargo.toml requires sibling ../control-plane/crates/determinism-proto; sibling checkout is absent here. Another local control-plane checkout exists and can be used only in an isolated external probe workspace; verify exact CI pin ca9ee9048d7fca8eec5fe512011b011128e2b0c3 is available before build. No build/test results claimed yet. CI current complete gates below. Existing workflow budget 120 minutes crash, 90 minutes GC shard. Provided debug setup estimate 1.6 seconds implies 10 batch cycles ~16s setup, 200 ~320s plus delay/recovery. Default 1000 cycles + 450 matrix cases currently documented ~6 min on reference; do not apply batch setup waits globally. Proposed timings need measurement/estimation and acceptance budgets.

Prior attempts are unreviewed hints only: 6900014/7c5f001 exist. Their stat was inspected, no code imported, no savant review authority.

## Source evidence

Excerpts omit blank lines and full-line comments; original line numbers retained.

### crates/snapstore-crash/src/child.rs:28-49
```text
28: #[derive(Clone, Copy, PartialEq, Eq, Debug)]
29: pub enum Scenario {
30:     Default,
31:     SqliteBatch,
36:     FullStack,
37: }
39: impl std::str::FromStr for Scenario {
40:     type Err = String;
41:     fn from_str(s: &str) -> Result<Self, Self::Err> {
42:         match s {
43:             "default" => Ok(Scenario::Default),
44:             "sqlite-batch" => Ok(Scenario::SqliteBatch),
45:             "full-stack" => Ok(Scenario::FullStack),
46:             _ => Err(format!("unknown scenario: {s}")),
47:         }
48:     }
49: }
```

### crates/snapstore-crash/src/child.rs:95-127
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

### crates/snapstore-crash/src/child.rs:474-605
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

### crates/snapstore-crash/src/harness.rs:48-70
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

### crates/snapstore-crash/src/harness.rs:104-322
```text
104: pub fn run_cycles(opts: &RunOptions) -> Summary {
105:     let start = Instant::now();
106:     let mut summary = Summary::default();
107:     let mut rng = StdRng::seed_from_u64(opts.seed);
111:     if opts.scenario == crate::child::Scenario::FullStack {
112:         if opts.matrix_passes > 0 {
113:             eprintln!(
114:                 "NOTE: --matrix-passes {} ignored for full-stack scenario \
115:                  (failpoints require a specially-built child; the release \
116:                  snapstore-server binary has none).",
117:                 opts.matrix_passes
118:             );
119:         }
122:         let server_binary = match fullstack::find_server_binary() {
123:             Some(p) => p,
124:             None => {
125:                 eprintln!(
126:                     "SKIP: snapstore-server binary not found next to current \
127:                      executable.  Build it first: cargo build -p snapstore-server"
128:                 );
129:                 let elapsed = start.elapsed().as_secs_f64();
130:                 summary.elapsed_secs = elapsed;
131:                 return summary;
132:             }
133:         };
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
150:         }
152:         let elapsed = start.elapsed().as_secs_f64();
153:         summary.elapsed_secs = elapsed;
154:         if elapsed > 0.0 {
155:             summary.cycles_per_sec = summary.total_cycles as f64 / elapsed;
156:         }
157:         return summary;
158:     }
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
216:     if opts.matrix_passes > 0 {
217:         eprintln!(
218:             "WARNING: --matrix-passes {} requested but crate was not built with \
219:              --features failpoints; matrix skipped. Rebuild with \
220:              `cargo run -p snapstore-crash --features failpoints` to enable.",
221:             opts.matrix_passes
222:         );
223:     }
225:     let elapsed = start.elapsed().as_secs_f64();
226:     summary.elapsed_secs = elapsed;
227:     if elapsed > 0.0 {
228:         summary.cycles_per_sec = summary.total_cycles as f64 / elapsed;
229:     }
230:     summary
231: }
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

### crates/snapstore-crash/src/harness.rs:549-571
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

### crates/snapstore-crash/src/harness.rs:672-720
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

### crates/snapstore-crash/src/main.rs:28-90
```text
31: #[derive(Parser)]
32: #[command(name = "snapstore-crash", about = "M6 crash-injection harness")]
33: struct Cli {
34:     #[command(subcommand)]
35:     command: Cmd,
36: }
38: #[derive(Subcommand)]
39: enum Cmd {
41:     Child {
43:         #[arg(long)]
44:         dir: PathBuf,
46:         #[arg(long)]
47:         seed: u64,
49:         #[arg(long, default_value_t = 128)]
50:         ops: u64,
52:         #[arg(long, default_value = "default")]
53:         scenario: String,
57:         #[arg(long, default_value_t = false)]
58:         force_gc: bool,
59:     },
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
86:         store_root: PathBuf,
88:         #[arg(long)]
89:         meta_db: PathBuf,
```

### crates/snapstore-crash/src/main.rs:116-174
```text
116: fn main() {
117:     let cli = Cli::parse();
119:     match cli.command {
121:         Cmd::Child {
122:             dir,
123:             seed,
124:             ops,
125:             scenario,
126:             force_gc,
127:         } => {
128:             let sc: child::Scenario = scenario.parse().unwrap_or_else(|e| {
129:                 eprintln!("bad scenario: {e}");
130:                 std::process::exit(1);
131:             });
132:             child::run_child(&dir, seed, ops, sc, force_gc);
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
```

### crates/snapstore-crash/src/lib.rs:1-28
```text
7: #![forbid(unsafe_code)]
9: pub mod child;
10: pub mod fsck;
11: pub mod fullstack;
12: pub mod gc_fixture;
13: pub mod harness;
15: pub use child::Scenario;
16: pub use fsck::{FsckCounts, FsckReport, Violation};
17: pub use fullstack::find_server_binary;
18: pub use gc_fixture::{populate_gc_fixture, GcFixtureOpts, GcFixtureSummary};
19: pub use harness::{run_cycles, RunOptions, Summary};
22: pub use snapstore_types::PAGE_SIZE;
```

### crates/snapstore-crash/tests/harness.rs:360-432
```text
361: #[test]
362: fn randomized_kill_cycles_5() {
363:     let opts = RunOptions {
364:         cycles: 5,
365:         seed: 12345,
366:         matrix_passes: 0,
367:         ops_per_cycle: 32,
368:         scenario: Scenario::Default,
369:         failpoint: None,
370:     };
371:     let summary = run_cycles(&opts);
372:     assert_eq!(
373:         summary.invariant_failures, 0,
374:         "invariant failures in 5 random cycles: {summary:?}"
375:     );
376:     assert_eq!(
377:         summary.fsck_violations, 0,
378:         "fsck violations in 5 random cycles: {summary:?}"
379:     );
380: }
384: #[cfg(feature = "failpoints")]
385: #[test]
386: fn failpoint_matrix_one_pass() {
387:     let opts = RunOptions {
388:         cycles: 0,
389:         seed: 99999,
390:         matrix_passes: 1,
391:         ops_per_cycle: 16,
392:         scenario: Scenario::Default,
393:         failpoint: None,
394:     };
395:     let summary = run_cycles(&opts);
396:     assert_eq!(summary.matrix_failures, 0, "matrix failures: {summary:?}");
397: }
401: #[test]
402: fn sqlite_batch_10_cycles() {
403:     let opts = RunOptions {
404:         cycles: 10,
405:         seed: 77777,
406:         matrix_passes: 0,
407:         ops_per_cycle: 30,
408:         scenario: Scenario::SqliteBatch,
409:         failpoint: None,
410:     };
411:     let summary = run_cycles(&opts);
412:     assert_eq!(
413:         summary.invariant_failures, 0,
414:         "sqlite-batch invariant failures: {summary:?}"
415:     );
416: }
430: #[test]
431: fn full_stack_five_cycles() {
```

### crates/snapstore-crash/tests/harness.rs:435-480
```text
439:     let current_exe = std::env::current_exe().expect("current_exe");
440:     let exe_dir = current_exe.parent().expect("parent of current_exe");
443:     let candidate_deps = exe_dir.join("snapstore-server");
445:     let candidate_profile = exe_dir.parent().map(|p| p.join("snapstore-server"));
447:     let server_binary_present = candidate_deps.exists()
448:         || candidate_profile
449:             .as_ref()
450:             .map(|p| p.exists())
451:             .unwrap_or(false);
453:     if !server_binary_present {
454:         eprintln!(
455:             "full_stack_five_cycles: snapstore-server binary not found; \
456:              building with `cargo build -p snapstore-server` ..."
457:         );
458:         let status =
459:             std::process::Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
460:                 .arg("build")
461:                 .arg("-p")
462:                 .arg("snapstore-server")
463:                 .status()
464:                 .expect("failed to run cargo build");
465:         assert!(status.success(), "cargo build -p snapstore-server failed");
466:     }
476:     let server_in_deps = candidate_deps.clone();
477:     if !server_in_deps.exists() {
479:         if let Some(ref profile_path) = candidate_profile {
480:             if profile_path.exists() {
```

### crates/snapstore-pagestore/src/ingest.rs:29-37
```text
35: #[cfg(any(test, feature = "gc-test-hooks"))]
36: pub static GC_READ_RETRIES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
```

### crates/snapstore-pagestore/src/ingest.rs:100-124
```text
100: pub struct PageStore {
101:     dir: PathBuf,
102:     index: Arc<ShardedIndex>,
103:     active: Mutex<ActiveState>,
104:     opts: StoreOptions,
121:     read_cache: ReadHandleCache,
122: }
124: impl PageStore {
```

### crates/snapstore-pagestore/src/ingest.rs:404-448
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
432:             .into_iter()
433:             .partition(|(_, _, loc)| loc.pack == active_pack_id);
436:         sealed_lookups.sort_unstable_by_key(|(_, _, loc)| (loc.pack.0, loc.offset));
```

### crates/snapstore-pagestore/src/ingest.rs:452-496
```text
452:         while group_start < sealed_lookups.len() {
453:             let pack = sealed_lookups[group_start].2.pack;
454:             let group_end = sealed_lookups[group_start..]
455:                 .iter()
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

### crates/snapstore-pagestore/src/ingest.rs:586-650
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

### crates/snapstore-pagestore/src/ingest.rs:675-710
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

### crates/snapstore-pagestore/src/ingest.rs:743-775
```text
743:     pub fn sealed_pack_ids(&self) -> Result<Vec<PackId>, StoreError> {
744:         let active_id = self.active_pack_id();
745:         let mut ids = discover_packs(&self.dir)?;
746:         ids.retain(|&id| id != active_id);
747:         Ok(ids)
748:     }
751:     pub fn active_pack_id(&self) -> PackId {
752:         self.active.lock().pack_id
753:     }
762:     pub fn rotate_active(&self) -> Result<PackId, StoreError> {
763:         let mut active = self.active.lock();
773:         if active.writer.record_count() == 0 && active.pack_id.0 + 1 == active.next_pack_id.0 {
774:             return Ok(active.pack_id);
775:         }
```

### crates/snapstore-pagestore/src/ingest.rs:816-839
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

### crates/snapstore-store/src/gc.rs:25-42
```text
28: #[derive(Debug, Clone, Copy, PartialEq, Eq)]
29: pub enum GcPoint {
30:     BeforeMark,
31:     BeforePackSweep(PackId),
32:     AfterCopy(PackId),
33:     BeforeFinalize(PackId),
34:     AfterRepoint(PackId),
41:     AfterUnlink(PackId),
42:     BeforeManifestSweep,
```

### crates/snapstore-store/src/gc.rs:61-105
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

### crates/snapstore-store/src/gc.rs:330-406
```text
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
346:             };
347:             if stragglers.is_empty() {
349:                 if hooks.is(Sabotage::UnlinkBeforeRepoint) {
351:                     self.pages().invalidate_pack_handle(p);
352:                     self.pages().delete_pack(p)?;
359:                     hooks.fire(GcPoint::AfterUnlink(p));
360:                 }
361:                 let mid = copied_all.len() / 2;
362:                 for (i, (h, new_loc)) in copied_all.iter().enumerate() {
363:                     if i == mid {
364:                         crate::fail_point!("gc-index-repoint");
365:                     }
366:                     self.pages().repoint_if_in_pack(h, p, *new_loc);
367:                 }
368:                 if !hooks.is(Sabotage::SkipIndexRemoveOfDead) {
369:                     for (h, _) in dead {
372:                         if !live.pages.contains(h) {
373:                             self.pages().remove_if_in_pack(h, p);
374:                         }
375:                     }
376:                 }
377:                 drop(gate);
378:                 break;
379:             }
380:             drop(gate);
384:             self.gc_mark(&stragglers, live, report)?;
385:             let already: HashSet<PageHash> = copied_all.iter().map(|(h, _)| *h).collect();
386:             let newly_live: Vec<(PageHash, PageLoc)> = dead
387:                 .iter()
388:                 .filter(|(h, _)| live.pages.contains(h) && !already.contains(h))
389:                 .cloned()
390:                 .collect();
391:             if !newly_live.is_empty() {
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

### crates/snapstore-server/tests/gc_properties.rs:118-169
```text
119: #[test]
120: fn prop_gc_safety_r1_completeness_and_read_r2() {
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

### crates/snapstore-server/tests/gc_properties.rs:236-286
```text
243: #[test]
244: fn negative_proof_unlink_before_repoint() {
245:     let mut ex = TapeExec::new().unwrap();
246:     ex.apply_op(&Op::CommitFull { pages: fresh(24) }).unwrap(); // rooted A, ~2 packs
247:     let reff = ex.model.nodes[0].reff;
248:     let expected = ex.model.expected_flat(&reff);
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
281:     check_safety_r1(&ex.store, &ex.model).unwrap();
282:     println!("NEGATIVE-PROOF UnlinkBeforeRepoint seed={NEG_SEED} detected={err}");
283: }
```

### crates/snapstore-server/tests/gc_model/mod.rs:520-553
```text
520:                     drop(gate);
521:                     match res {
522:                         Ok(_) => HookOutcome::NodeOk,
523:                         Err(e) => HookOutcome::NodeRejected(format!("create_node: {e}")),
524:                     }
525:                 }
528:                 Err(e) => HookOutcome::NodeRejected(format!("register: {e}")),
529:             }
530:         }
531:     }
532: }
536: pub fn put_with_retry(
537:     store: &SnapshotStore,
538:     container: &[u8],
539:     content: &HashMap<PageHash, u64>,
540: ) -> Result<SnapshotRef, String> {
541:     match store.put_snapshot(container) {
542:         Ok(r) => Ok(r),
543:         Err(PutError::MissingPages(missing)) => {
544:             let bufs: Vec<[u8; PAGE_SIZE]> = missing
545:                 .iter()
546:                 .map(|h| {
547:                     content
548:                         .get(h)
549:                         .map(|t| page(*t))
550:                         .ok_or_else(|| format!("missing page {h:?} has no model content"))
551:                 })
552:                 .collect::<Result<Vec<_>, _>>()?;
553:             let refs: Vec<&[u8; PAGE_SIZE]> = bufs.iter().collect();
```

### crates/snapstore-server/tests/gc_model/mod.rs:1266-1315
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

### crates/snapstore-meta/src/actor.rs:280-353
```text
280:     }
282:     fn execute_batch(&mut self, batch: Vec<ActorCmd>) {
284:         if let Err(_e) = self.conn.execute_batch("BEGIN IMMEDIATE") {
286:             for cmd in batch {
287:                 send_error(cmd, MetaError::Io("BEGIN IMMEDIATE failed".into()));
288:             }
289:             return;
290:         }
293:         let mut pending_sends: Vec<(ActorCmd, CmdResult)> = Vec::with_capacity(batch.len());
294:         let mut counter_dirty = false;
296:         for (i, cmd) in batch.into_iter().enumerate() {
297:             let sp_name = format!("sp{i}");
298:             if self
299:                 .conn
300:                 .execute_batch(&format!("SAVEPOINT \"{sp_name}\""))
301:                 .is_err()
302:             {
304:                 send_error(cmd, MetaError::Io("savepoint creation failed".into()));
305:                 continue;
306:             }
309:             let cmd_counter = self.counter;
310:             self.counter += 1;
311:             counter_dirty = true;
313:             let result = dispatch_cmd(&self.conn, &cmd, cmd_counter, &self.config);
314:             let succeeded = match &result {
315:                 CmdResult::NodeRow(r) => r.is_ok(),
316:                 CmdResult::U64(r) => r.is_ok(),
317:                 CmdResult::Bool(r) => r.is_ok(),
318:                 CmdResult::Unit(r) => r.is_ok(),
319:             };
321:             if succeeded {
322:                 let _ = self.conn.execute_batch(&format!("RELEASE \"{sp_name}\""));
323:             } else {
324:                 let _ = self
325:                     .conn
326:                     .execute_batch(&format!("ROLLBACK TO \"{sp_name}\""));
327:                 let _ = self.conn.execute_batch(&format!("RELEASE \"{sp_name}\""));
328:             }
330:             pending_sends.push((cmd, result));
331:         }
334:         if counter_dirty {
335:             let _ = self.conn.execute(
336:                 "UPDATE meta SET logical_counter=?1 WHERE id=1",
337:                 params![self.counter as i64],
338:             );
339:         }
342:         if let Err(_e) = self.conn.execute_batch("COMMIT") {
343:             let _ = self.conn.execute_batch("ROLLBACK");
344:         }
347:         for (cmd, result) in pending_sends {
348:             send_result(cmd, result);
349:         }
350:     }
351: }
```

### crates/snapstore-meta/src/actor.rs:539-581
```text
539: fn update_nodes_impl(
540:     conn: &Connection,
541:     experiment_id: &ExperimentId,
542:     updates: &[NodeUpdate],
543:     counter: u64,
544: ) -> Result<u64, MetaError> {
545:     if updates.is_empty() {
546:         return Ok(counter);
547:     }
550:     let mut missing = Vec::new();
551:     for u in updates {
552:         let exists: bool = conn
553:             .query_row(
554:                 "SELECT COUNT(*) FROM nodes WHERE experiment_id=?1 AND node_id=?2",
555:                 params![experiment_id.as_str(), node_id_to_sql(u.node_id)],
556:                 |row| row.get::<_, i64>(0),
557:             )
558:             .map(|n| n > 0)?;
559:         if !exists {
560:             missing.push(u.node_id);
561:         }
562:     }
564:     if !missing.is_empty() {
565:         return Err(MetaError::MissingNodes(missing));
566:     }
569:     let counter_i64 = counter as i64;
570:     for u in updates {
571:         let node_sql = node_id_to_sql(u.node_id);
572:         let exp_str = experiment_id.as_str();
575:         conn.execute(
576:             "UPDATE nodes SET updated_at=?1 WHERE experiment_id=?2 AND node_id=?3",
577:             params![counter_i64, exp_str, node_sql],
578:         )?;
580:         if let Some(status) = u.status {
581:             conn.execute(
```

### crates/snapstore-meta/src/lib.rs:198-220
```text
205:     pub fn update_nodes(
206:         &self,
207:         experiment_id: ExperimentId,
208:         updates: Vec<NodeUpdate>,
209:     ) -> Result<u64, MetaError> {
210:         let (tx, rx) = crossbeam_channel::bounded(1);
211:         self.0
212:             .sender
213:             .send(ActorCmd::UpdateNodes {
214:                 experiment_id,
215:                 updates,
216:                 reply: tx,
217:             })
218:             .map_err(|_| MetaError::ActorDead)?;
219:         rx.recv().map_err(|_| MetaError::ActorDead)?
220:     }
```

### crates/snapstore-meta/src/types.rs:5-25
```text
8: #[derive(Clone, Debug, PartialEq)]
9: pub struct NodeRow {
10:     pub experiment_id: ExperimentId,
11:     pub node_id: NodeId,
12:     pub parent_node_id: Option<NodeId>,
13:     pub depth: u32,
14:     pub snapshot_ref: SnapshotRef,
15:     pub input_log_id: Option<LogId>,
16:     pub status: NodeStatus,
17:     pub score: Option<f64>,
18:     pub visit_count: u64,
19:     pub icount: u64,
20:     pub virtual_ns: u64,
21:     pub created_at: u64,
22:     pub updated_at: u64,
23:     pub last_visited_at: u64,
24:     pub attrs: Option<Vec<u8>>,
25: }
```

### crates/snapstore-meta/src/types.rs:155-182
```text
155:     UpdatedAt,
156:     NodeId,
157: }
160: #[derive(Clone, Debug)]
161: pub struct QueryFilter {
163:     pub experiment_id: ExperimentId,
164:     pub status: Option<NodeStatus>,
165:     pub parent_node_id: Option<NodeId>,
166:     pub min_depth: Option<u32>,
167:     pub max_depth: Option<u32>,
168:     pub order: QueryOrder,
170:     pub created_after: Option<u64>,
172:     pub updated_after: Option<u64>,
174:     pub limit: Option<u32>,
175: }
177: impl QueryFilter {
178:     pub fn new(experiment_id: ExperimentId) -> Self {
179:         Self {
180:             experiment_id,
181:             status: None,
182:             parent_node_id: None,
```

### crates/snapstore-meta/src/schema.rs:24-37
```text
24:          PRAGMA mmap_size=268435456;",
25:     )?;
26:     Ok(conn)
27: }
29: fn apply_writer_pragmas(conn: &Connection) -> Result<(), MetaError> {
30:     conn.execute_batch(
31:         "PRAGMA journal_mode=WAL; \
32:          PRAGMA synchronous=FULL; \
33:          PRAGMA foreign_keys=ON; \
34:          PRAGMA wal_autocheckpoint=4000; \
35:          PRAGMA mmap_size=268435456; \
36:          PRAGMA busy_timeout=5000;",
37:     )?;
```

### .github/workflows/ci.yaml:26-80
```text
26:         working-directory: repo
27:         env:
28:           DD_TRACE_ENABLED: "false"
29:           DD_CIVISIBILITY_ENABLED: "false"
30:       - run: python3 scripts/m8_joint_fork_integrity_evidence_test.py
31:         working-directory: repo
32:         env:
33:           DD_TRACE_ENABLED: "false"
34:           DD_CIVISIBILITY_ENABLED: "false"
35:       - run: python3 scripts/m8_joint_fork_integrity_fake_harness_test.py
36:         working-directory: repo
37:         env:
38:           DD_TRACE_ENABLED: "false"
39:           DD_CIVISIBILITY_ENABLED: "false"
40:       - run: cargo fmt --all -- --check
41:         working-directory: repo
42:       - run: cargo clippy --workspace --all-targets -- -D warnings
43:         working-directory: repo
44:       - run: cargo build --workspace
45:         working-directory: repo
46:       - run: cargo test --workspace
47:         working-directory: repo
48:       # Failpoints feature must also stay lint-clean and green (M6 harness
49:       # builds with it; it is never enabled in release builds).
50:       - run: cargo clippy -p snapstore-crash -p snapstore-store -p snapstore-pagestore -p snapstore-meta --all-targets --features failpoints -- -D warnings
51:         working-directory: repo
52:       - run: cargo test -p snapstore-store -p snapstore-crash -p snapstore-meta --features failpoints
53:         working-directory: repo
54:       # M7 GC property suite (gate AC 1, 04-property-suite.md).  The
55:       # gc-test-hooks feature is separate from failpoints, so it needs its
56:       # own clippy pass; the gc_properties target has required-features and
57:       # is skipped by the plain --workspace run above.
58:       - run: cargo clippy -p snapstore-server --tests --features snapstore-server/gc-test-hooks -- -D warnings
59:         working-directory: repo
60:       - run: cargo test -p snapstore-server --test gc_properties --features snapstore-server/gc-test-hooks
61:         working-directory: repo
62:         env:
63:           GC_PROP_CASES: "500"
65:   # M6 PR smoke: randomized kill cycles + one full failpoint-matrix pass
66:   # (gate S5 PR profile). Required for merge.
67:   crash-smoke:
68:     runs-on: ubuntu-latest
69:     steps:
70:       - uses: actions/checkout@v4
71:         with:
72:           path: repo
73:       - uses: actions/checkout@v4
74:         with:
75:           repository: ${{ github.repository_owner }}/control-plane
76:           path: control-plane
77:           ref: ca9ee9048d7fca8eec5fe512011b011128e2b0c3
78:       - uses: dtolnay/rust-toolchain@stable
79:       - run: cargo run -p snapstore-crash --features failpoints -- run --cycles 25 --seed 42 --matrix-passes 1
80:         working-directory: repo
```

### .github/workflows/nightly.yaml:15-78
```text
15: jobs:
16:   # Gate S5 sign-off profile: 1,000 randomized kill cycles, zero invariant
17:   # violations; failpoint matrix (9 boundaries) × 50; SQLite batch-atomicity
18:   # loop × 200.
19:   crash-suite:
20:     runs-on: ubuntu-latest
21:     timeout-minutes: 120
22:     steps:
23:       - uses: actions/checkout@v4
24:         with:
25:           path: repo
26:       - uses: actions/checkout@v4
27:         with:
28:           repository: ${{ github.repository_owner }}/control-plane
29:           path: control-plane
30:           ref: ca9ee9048d7fca8eec5fe512011b011128e2b0c3
31:       - uses: dtolnay/rust-toolchain@stable
32:       - run: cargo run -p snapstore-crash --features failpoints -- run --cycles 1000 --seed ${{ github.run_id }} --matrix-passes 50
33:         working-directory: repo
34:       - run: cargo run -p snapstore-crash --features failpoints -- run --scenario sqlite-batch --cycles 200 --seed ${{ github.run_id }} --matrix-passes 0
35:         working-directory: repo
37:   # M7 GC property suite, deep profile (gate AC 1, 04-property-suite.md
38:   # §6): 10k cases total with explicit logged seeds (github.run_id + shard)
39:   # so the evidence run is reproducible.  Sharded 4 × 2500 per 04 §7 —
40:   # measured ~6.5 min / 500 cases on the reference box, so 10k in one slot
41:   # would blow the timeout; sharding keeps the count instead of lowering
42:   # it.  --nocapture keeps the GC_PROP_SEED=/GC_READ_RETRIES lines in the
43:   # job log for scraping; the R2 retry-counter assertion (> 0) is armed at
44:   # this case count.
45:   gc-properties-deep:
46:     runs-on: ubuntu-latest
47:     timeout-minutes: 90
48:     strategy:
49:       fail-fast: false
50:       matrix:
51:         shard: [0, 1, 2, 3]
52:     steps:
53:       - uses: actions/checkout@v4
54:         with:
55:           path: repo
56:       - uses: actions/checkout@v4
57:         with:
58:           repository: ${{ github.repository_owner }}/control-plane
59:           path: control-plane
60:           ref: ca9ee9048d7fca8eec5fe512011b011128e2b0c3
61:       - uses: dtolnay/rust-toolchain@stable
62:       - run: cargo test -p snapstore-server --test gc_properties --features snapstore-server/gc-test-hooks -- --nocapture
63:         working-directory: repo
64:         env:
65:           GC_PROP_CASES: "2500"
66:           GC_PROP_SEED: ${{ github.run_id }}${{ matrix.shard }}
68:   # 10-minute libFuzzer run on Manifest::decode (01 WI1 AC; the phase-1 M2
69:   # fuzz AC was never delivered — this is its home now).
70:   manifest-fuzz:
71:     runs-on: ubuntu-latest
72:     timeout-minutes: 30
73:     steps:
74:       - uses: actions/checkout@v4
75:         with:
76:           path: repo
77:       - uses: actions/checkout@v4
78:         with:
```

### Cargo.toml:1-19
```text
1: [workspace]
2: members = ["crates/*"]
3: resolver = "2"
5: [workspace.package]
6: edition = "2021"
7: version = "0.1.0"
8: license = "Apache-2.0"
10: [workspace.dependencies]
11: # Inert until the adopt-snapstore-proto-v1 request lands and the vendored
12: # proto swaps back to the published crate (phase-2 plan, risk 2).
13: determinism-proto = { path = "../control-plane/crates/determinism-proto", default-features = false }
15: # Async runtime + gRPC stack (phase-2 02 WI1). Versions pinned as a coherent
16: # set: tonic 0.12-era APIs are required for UDS connectors + rich status
17: # details (00-overview risk 5).
18: tokio = { version = "1", features = ["rt-multi-thread", "macros", "net", "sync", "time", "signal", "io-util", "fs"] }
19: tokio-stream = { version = "0.1", features = ["net"] }
```

### crates/snapstore-server/Cargo.toml:10-25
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

### crates/snapstore-store/Cargo.toml:6-20
```text
7: [features]
8: # Enable named failpoints at fsync/rename boundaries for crash-consistency
9: # testing.  Off by default; NEVER enabled in release builds.
10: # Usage: cargo test -p snapstore-store --features failpoints
11: failpoints = [
12:     "dep:fail",
13:     "fail/failpoints",
14:     "snapstore-pagestore/failpoints",
15: ]
16: # Test-only GC instrumentation: interleaving callbacks and deliberately
17: # broken (sabotaged) cycles for the M7 property suite's negative proofs.
18: # NEVER enabled in release builds.
19: gc-test-hooks = ["snapstore-pagestore/gc-test-hooks"]
```

### crates/snapstore-pagestore/Cargo.toml:6-25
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
17: [dependencies]
18: snapstore-types = { path = "../snapstore-types" }
19: blake3 = { version = "1", features = ["rayon"] }
20: rayon = "1"
21: parking_lot = "0.12"
22: crc32fast = "1"
23: bytes = "1"
24: thiserror = "2"
25: fail = { version = "0.5", optional = true }
```
