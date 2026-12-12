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
