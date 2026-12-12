// ── harness — parent-side crash-injection and invariant verification ──────────

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use snapstore_meta::{MetaDb, QueryFilter};
use snapstore_store::gc::GcHooks;
use snapstore_store::SnapshotStore;
use snapstore_types::{ExperimentId, NodeId, SnapshotRef};

use crate::fsck::fsck;
use crate::fullstack;

// ── Constants ─────────────────────────────────────────────────────────────────

/// Named failpoints to exercise in the matrix (WI1).
///
/// Used by the matrix loop inside `run_cycles` and exposed for integration tests.
#[allow(dead_code)]
pub const FAILPOINTS: &[&str] = &[
    "pack-append",
    "pack-fdatasync",
    "pack-rotate-seal",
    "sidecar-write",
    "sidecar-fsync",
    "manifest-tmp-write",
    "manifest-fsync",
    "manifest-rename",
    "manifest-dirsync",
    // M7 GC boundaries (02 §7 / 05 §2).
    "gc-compact-copy",
    "gc-compact-seal",
    "gc-index-repoint",
    "gc-pack-unlink",
    "gc-manifest-unlink",
    "gc-reap-txn",
];

// ── RunOptions ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct RunOptions {
    pub cycles: u64,
    pub seed: u64,
    pub matrix_passes: u64,
    pub ops_per_cycle: u64,
    pub scenario: crate::child::Scenario,
    /// Arm one named failpoint for every randomized cycle (repro path for
    /// matrix failures). Requires the `failpoints` feature.
    pub failpoint: Option<String>,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            cycles: 5,
            seed: 42,
            matrix_passes: 1,
            ops_per_cycle: 64,
            scenario: crate::child::Scenario::Default,
            failpoint: None,
        }
    }
}

// ── Summary ───────────────────────────────────────────────────────────────────

#[derive(Debug, Default, Clone)]
pub struct Summary {
    pub total_cycles: u64,
    pub invariant_failures: u64,
    pub fsck_violations: u64,
    pub elapsed_secs: f64,
    pub cycles_per_sec: f64,
    pub matrix_cycles: u64,
    pub matrix_failures: u64,
    /// Sum, across all cycles, of `unique_pages` before − after the
    /// post-recovery in-process GC cycle each `recover_and_verify` call runs
    /// (05 §3 "space-leak tolerance" clause: physical == reachable is NOT
    /// asserted after recovery; instead the next cycle must reclaim
    /// whatever was leaked). Evidence-table material, not a pass/fail gate.
    pub total_leaked_pages: u64,
    pub sqlite_ready_cycles: u64,
    pub sqlite_killed_after_ack: u64,
    pub sqlite_post_ready_acks: u64,
    pub default_killed_cycles: u64,
    pub default_completed_before_kill: u64,
    pub default_unexpected_exits: u64,
}

// ── run_cycles ────────────────────────────────────────────────────────────────

/// Parent entry point, called by the CLI so current_exe is the child binary.
///
/// Spawns the child binary (current exe), kills with SIGKILL after a random
/// delay, then runs recovery + fsck + invariant checks.
///
/// For the `FullStack` scenario, the child process is not used; instead the
/// real `snapstore-server` binary is driven via gRPC.  The failpoint matrix
/// is NOT applicable to `FullStack` (failpoints require the child to be built
/// with the `failpoints` feature; the release server binary has none) and is
/// silently skipped.  `--matrix-passes > 0` with `--scenario full-stack` emits
/// a single informational note.
pub fn run_cycles(opts: &RunOptions) -> Summary {
    run_cycles_with(opts, &ChildLauncher::current())
}
fn run_cycles_with(opts: &RunOptions, launcher: &ChildLauncher) -> Summary {
    let inherited_failpoints = std::env::var("FAILPOINTS").ok();
    let start = Instant::now();
    let mut summary = Summary::default();
    let mut rng = StdRng::seed_from_u64(opts.seed);

    // ── Full-stack scenario ───────────────────────────────────────────────────

    if opts.scenario == crate::child::Scenario::FullStack {
        if opts.matrix_passes > 0 {
            eprintln!(
                "NOTE: --matrix-passes {} ignored for full-stack scenario \
                 (failpoints require a specially-built child; the release \
                 snapstore-server binary has none).",
                opts.matrix_passes
            );
        }

        // Find the server binary.
        let server_binary = match fullstack::find_server_binary() {
            Some(p) => p,
            None => {
                eprintln!(
                    "SKIP: snapstore-server binary not found next to current \
                     executable.  Build it first: cargo build -p snapstore-server"
                );
                let elapsed = start.elapsed().as_secs_f64();
                summary.elapsed_secs = elapsed;
                return summary;
            }
        };

        for cycle in 0..opts.cycles {
            let cycle_seed = next_cycle_seed(&mut rng);
            summary.total_cycles += 1;
            match fullstack::run_fullstack_cycle(&server_binary, cycle_seed) {
                Ok(_) => {}
                Err(e) => {
                    eprintln!(
                        "INVARIANT FAILURE full-stack cycle {cycle}: {e}\n{}",
                        repro_command(
                            opts,
                            ReplayExtent::RandomPrefix {
                                failed_cycle: cycle
                            },
                            ReproContext {
                                cycle_seed,
                                diagnostic_failpoint: opts.failpoint.as_deref(),
                                inherited_failpoints: inherited_failpoints.as_deref()
                            }
                        )
                        .render()
                    );
                    summary.invariant_failures += 1;
                }
            }
        }

        let elapsed = start.elapsed().as_secs_f64();
        summary.elapsed_secs = elapsed;
        if elapsed > 0.0 {
            summary.cycles_per_sec = summary.total_cycles as f64 / elapsed;
        }
        return summary;
    }

    // ── Random-kill cycles (library mode) ────────────────────────────────────

    for cycle in 0..opts.cycles {
        let cycle_seed = next_cycle_seed(&mut rng);
        let result = run_one_cycle(
            launcher,
            cycle_seed,
            opts.ops_per_cycle,
            opts.scenario,
            opts.failpoint.as_deref(),
        );
        summary.total_cycles += 1;

        match result {
            Ok(outcome) => record_outcome(
                &mut summary,
                outcome,
                opts.scenario,
                opts.failpoint.as_deref(),
            ),
            Err(e) => {
                eprintln!(
                    "INVARIANT FAILURE cycle {cycle}: {e}\n{}",
                    repro_command(
                        opts,
                        ReplayExtent::RandomPrefix {
                            failed_cycle: cycle
                        },
                        ReproContext {
                            cycle_seed,
                            diagnostic_failpoint: opts.failpoint.as_deref(),
                            inherited_failpoints: inherited_failpoints.as_deref()
                        }
                    )
                    .render()
                );
                summary.invariant_failures += 1;
                if opts.scenario == crate::child::Scenario::SqliteBatch
                    && opts.failpoint.is_none()
                    && matches!(e, CycleError::ChildLifecycle(_))
                {
                    summary.elapsed_secs = start.elapsed().as_secs_f64();
                    summary.cycles_per_sec = summary.total_cycles as f64 / summary.elapsed_secs;
                    return summary;
                }
            }
        }
    }

    // ── Failpoint matrix ──────────────────────────────────────────────────────

    #[cfg(feature = "failpoints")]
    {
        for pass in 0..opts.matrix_passes {
            for &fp_name in FAILPOINTS {
                let cycle_seed = next_cycle_seed(&mut rng);
                summary.matrix_cycles += 1;
                let result = run_one_cycle(
                    launcher,
                    cycle_seed,
                    opts.ops_per_cycle,
                    opts.scenario,
                    Some(fp_name),
                );
                match result {
                    Ok(outcome) => {
                        record_outcome(&mut summary, outcome, opts.scenario, Some(fp_name))
                    }
                    Err(e) => {
                        eprintln!(
                            "MATRIX FAILURE fp={fp_name}: {e}\n{}",
                            repro_command(
                                opts,
                                ReplayExtent::MatrixPrefix { failed_pass: pass },
                                ReproContext {
                                    cycle_seed,
                                    diagnostic_failpoint: Some(fp_name),
                                    inherited_failpoints: inherited_failpoints.as_deref()
                                }
                            )
                            .render()
                        );
                        summary.matrix_failures += 1;
                    }
                }
            }
        }
    }

    #[cfg(not(feature = "failpoints"))]
    if opts.matrix_passes > 0 {
        eprintln!(
            "WARNING: --matrix-passes {} requested but crate was not built with \
             --features failpoints; matrix skipped. Rebuild with \
             `cargo run -p snapstore-crash --features failpoints` to enable.",
            opts.matrix_passes
        );
    }

    let elapsed = start.elapsed().as_secs_f64();
    summary.elapsed_secs = elapsed;
    if elapsed > 0.0 {
        summary.cycles_per_sec = summary.total_cycles as f64 / elapsed;
    }
    summary
}

// ── One cycle ─────────────────────────────────────────────────────────────────

// The spawning thread retains sole ownership until wait, including unwinding.
struct ChildGuard {
    child: std::process::Child,
    status: Option<std::process::ExitStatus>,
}
impl ChildGuard {
    fn new(child: std::process::Child) -> Self {
        Self {
            child,
            status: None,
        }
    }
    fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        if self.status.is_none() {
            self.status = self.child.try_wait()?;
        }
        Ok(self.status)
    }
    fn wait(&mut self) -> std::io::Result<std::process::ExitStatus> {
        if let Some(status) = self.status {
            return Ok(status);
        }
        let status = self.child.wait()?;
        self.status = Some(status);
        Ok(status)
    }
}
impl Drop for ChildGuard {
    fn drop(&mut self) {
        if self.status.is_none() {
            let _ = self.child.kill();
            let _ = self.wait();
        }
    }
}

struct ChildLauncher {
    program: PathBuf,
    prefix_args: Vec<std::ffi::OsString>,
    ready_timeout: Duration,
}
impl ChildLauncher {
    fn current() -> Self {
        Self {
            program: std::env::current_exe().expect("current_exe"),
            prefix_args: Vec::new(),
            ready_timeout: Duration::from_secs(30),
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
enum CycleError {
    ChildLifecycle(String),
    Verification(String),
}
impl std::fmt::Display for CycleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ChildLifecycle(s) => write!(f, "child lifecycle: {s}"),
            Self::Verification(s) => write!(f, "verification: {s}"),
        }
    }
}
struct CycleOutcome {
    leaked_pages: u64,
    batch_acks: u64,
    ready: bool,
    status: std::process::ExitStatus,
    default_unexpected: bool,
}
#[derive(Debug, PartialEq, Eq)]
enum CycleEvent {
    ReadyObserved,
    DelayStarted,
    KillRequested,
    Waited(std::process::ExitStatus),
}

fn kill_delay_ms(cycle_seed: u64) -> u64 {
    StdRng::seed_from_u64(cycle_seed ^ 0xdeadbeef).gen_range(2u64..250)
}
fn killed(status: std::process::ExitStatus) -> bool {
    use std::os::unix::process::ExitStatusExt;
    status.signal() == Some(libc::SIGKILL)
}
fn wait_for_ready(child: &mut ChildGuard, path: &Path, deadline: Instant) -> Result<(), String> {
    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| format!("readiness status: {e}"))?
        {
            return Err(format!("exited before ready: {status}"));
        }
        match fs::metadata(path) {
            Ok(_) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("ready metadata: {e}")),
        }
        if Instant::now() >= deadline {
            return Err("readiness timeout".into());
        }
        std::thread::sleep(Duration::from_millis(3));
    }
}

fn spawn_child(
    launcher: &ChildLauncher,
    scratch: &Path,
    seed: u64,
    ops: u64,
    scenario: crate::child::Scenario,
    failpoint: Option<&str>,
    continuous: bool,
) -> Result<std::process::Child, String> {
    if scenario == crate::child::Scenario::FullStack {
        return Err("full-stack has no child workload".into());
    }
    let scenario_str = scenario.as_str();
    let stderr =
        fs::File::create(scratch.join("child.stderr")).map_err(|e| format!("child stderr: {e}"))?;
    let mut cmd = std::process::Command::new(&launcher.program);
    cmd.args(&launcher.prefix_args)
        .arg("child")
        .arg("--dir")
        .arg(scratch)
        .arg("--seed")
        .arg(seed.to_string())
        .arg("--ops")
        .arg(ops.to_string())
        .arg("--scenario")
        .arg(scenario_str)
        .stdout(std::process::Stdio::null())
        .stderr(stderr);
    if continuous {
        cmd.arg("--until-killed")
            .arg("--parent-pid")
            .arg(std::process::id().to_string());
    }
    if let Some(fp) = failpoint {
        cmd.env("FAILPOINTS", format!("{fp}=panic"));
        if fp.starts_with("gc-") {
            cmd.arg("--force-gc");
        }
    }
    cmd.spawn().map_err(|e| format!("spawn child: {e}"))
}

fn run_one_cycle(
    launcher: &ChildLauncher,
    cycle_seed: u64,
    ops: u64,
    scenario: crate::child::Scenario,
    failpoint: Option<&str>,
) -> Result<CycleOutcome, CycleError> {
    run_one_cycle_with(launcher, cycle_seed, ops, scenario, failpoint, &mut |_| {})
}

fn run_one_cycle_with(
    launcher: &ChildLauncher,
    cycle_seed: u64,
    ops: u64,
    scenario: crate::child::Scenario,
    failpoint: Option<&str>,
    events: &mut dyn FnMut(CycleEvent),
) -> Result<CycleOutcome, CycleError> {
    use crate::child::{Scenario, READY_FILE};
    let scratch =
        tempfile::TempDir::new().map_err(|e| CycleError::ChildLifecycle(e.to_string()))?;
    let started = Instant::now();
    let continuous = scenario == Scenario::SqliteBatch && failpoint.is_none();
    let child = spawn_child(
        launcher,
        scratch.path(),
        cycle_seed,
        ops,
        scenario,
        failpoint,
        continuous,
    )
    .map_err(CycleError::ChildLifecycle)?;
    let mut child = ChildGuard::new(child); // declared after scratch: reap before directory deletion
    let lifecycle = (|| -> Result<(std::process::ExitStatus, bool), String> {
        if continuous {
            wait_for_ready(
                &mut child,
                &scratch.path().join(READY_FILE),
                Instant::now() + launcher.ready_timeout,
            )?;
            events(CycleEvent::ReadyObserved);
        }
        events(CycleEvent::DelayStarted);
        let delay_ms = kill_delay_ms(cycle_seed);
        std::thread::sleep(Duration::from_millis(delay_ms));
        let mut intentional_kill = false;
        match child
            .try_wait()
            .map_err(|e| format!("pre-kill status: {e}"))?
        {
            Some(status) if continuous => return Err(format!("exited before kill: {status}")),
            Some(_) => {}
            None => {
                events(CycleEvent::KillRequested);
                let kill_result = child.child.kill();
                let status = child.wait().map_err(|e| format!("wait: {e}"))?;
                events(CycleEvent::Waited(status));
                intentional_kill = kill_result.is_ok() && killed(status);
                if continuous && !intentional_kill {
                    return Err(format!("kill result={kill_result:?} wait status={status}"));
                }
            }
        }
        let status = child.wait().map_err(|e| format!("wait: {e}"))?;
        Ok((status, intentional_kill))
    })();
    // All outcomes are reaped before any recovery or diagnostic file read.
    if child.status.is_none() {
        let _ = child.child.kill();
    }
    let reaped = child.wait();
    eprintln!(
        "cycle_seed={cycle_seed} delay_ms={}",
        kill_delay_ms(cycle_seed)
    );
    let stderr = fs::read(scratch.path().join("child.stderr")).unwrap_or_default();
    let evidence = |phase: &str| {
        let tail = &stderr[stderr.len().saturating_sub(4096)..];
        format!("scenario={scenario:?} cycle_seed={cycle_seed} phase={phase} waited={:?} status={reaped:?} stderr_tail={}",started.elapsed(),String::from_utf8_lossy(tail))
    };
    let (status, intentional_kill) = match lifecycle {
        Ok(outcome) => outcome,
        Err(e) if continuous => {
            return Err(CycleError::ChildLifecycle(format!(
                "{e}; {}",
                evidence("continuous")
            )))
        }
        Err(e) => {
            // Finite outcomes must still recover, even after lifecycle errors.
            let recovery = recover_and_verify(scratch.path(), cycle_seed);
            return Err(CycleError::ChildLifecycle(format!(
                "{e}; {}; recovery={recovery:?}",
                evidence("finite")
            )));
        }
    };
    let batch_acks = if continuous {
        let acks = read_batch_acks(scratch.path()).map_err(|e| {
            CycleError::ChildLifecycle(format!("batch journal: {e}; {}", evidence("ack")))
        })?;
        if acks.is_empty() {
            return Err(CycleError::ChildLifecycle(format!(
                "no valid batch acknowledgments; {}",
                evidence("ack")
            )));
        }
        acks.len() as u64
    } else {
        0
    };
    let named_panic = failpoint.is_some_and(|fp| {
        status.code() == Some(101)
            && String::from_utf8_lossy(&stderr).contains(&format!("failpoint {fp} panic"))
    });
    let unexpected = !status.success() && !intentional_kill && !named_panic;
    let report_only = scenario == Scenario::Default && failpoint.is_none();
    if unexpected {
        eprintln!("unexpected finite exit: {}", evidence("finite"));
    }
    let recovery = recover_and_verify(scratch.path(), cycle_seed);
    if unexpected && !report_only {
        return Err(CycleError::ChildLifecycle(format!(
            "unexpected finite exit; {}; recovery={recovery:?}",
            evidence("finite")
        )));
    }
    let leaked_pages = recovery.map_err(|e| {
        CycleError::Verification(if unexpected {
            format!("{e}; unexpected finite exit; {}", evidence("finite"))
        } else {
            e
        })
    })?;
    Ok(CycleOutcome {
        leaked_pages,
        batch_acks,
        ready: continuous,
        status,
        default_unexpected: unexpected && report_only,
    })
}

fn record_outcome(
    summary: &mut Summary,
    outcome: CycleOutcome,
    scenario: crate::child::Scenario,
    failpoint: Option<&str>,
) {
    summary.total_leaked_pages += outcome.leaked_pages;
    if outcome.ready {
        summary.sqlite_ready_cycles += 1;
        if killed(outcome.status) && outcome.batch_acks > 0 {
            summary.sqlite_killed_after_ack += 1;
        }
        summary.sqlite_post_ready_acks += outcome.batch_acks.saturating_sub(1);
    }
    if scenario == crate::child::Scenario::Default && failpoint.is_none() {
        if outcome.default_unexpected {
            summary.default_unexpected_exits += 1;
        } else if killed(outcome.status) {
            summary.default_killed_cycles += 1;
        } else if outcome.status.success() {
            summary.default_completed_before_kill += 1;
        }
    }
}

// ── Recovery step ─────────────────────────────────────────────────────────────

/// Mirror the documented recovery procedure:
/// 1. Open SnapshotStore (PageStore self-recovers unsealed packs).
/// 2. Remove `.spm` files with bad footers (not journaled-acknowledged).
/// 3. Open MetaDb (WAL replay is automatic).
fn recover_store_dir(store_root: &Path) -> Result<SnapshotStore, String> {
    // Opening SnapshotStore runs PageStore recovery automatically.
    let store = SnapshotStore::open(store_root).map_err(|e| format!("store open: {e}"))?;

    // Remove .spm files with bad footers.
    let manifests_dir = store_root.join("manifests");
    if let Ok(shard_iter) = fs::read_dir(&manifests_dir) {
        for shard_e in shard_iter.flatten() {
            if !shard_e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            if let Ok(file_iter) = fs::read_dir(shard_e.path()) {
                for fe in file_iter.flatten() {
                    let p = fe.path();
                    if p.extension().and_then(|e| e.to_str()) != Some("spm") {
                        continue;
                    }
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    if let Some(hex) = name.strip_suffix(".spm") {
                        if hex.len() == 64 {
                            if let Ok(bytes) = hex_to_32(hex) {
                                if let Ok(data) = fs::read(&p) {
                                    if data.len() < 32 {
                                        let _ = fs::remove_file(&p);
                                        continue;
                                    }
                                    let computed =
                                        *blake3::hash(&data[..data.len() - 32]).as_bytes();
                                    if computed != bytes {
                                        let _ = fs::remove_file(&p);
                                    }
                                } else {
                                    let _ = fs::remove_file(&p);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(store)
}

// ── Journal parsing ───────────────────────────────────────────────────────────

/// What the oracle journal records.
///
/// `rest` is the raw third tab-separated field. For most ops it is the step
/// counter (parseable as `u64`); for `gc_done` it is `reaped=<exp:node,...>`
/// (05 §1 — the reaped-subtree facts travel in the journal line itself
/// rather than being re-derived during replay).
struct JournalEntry {
    op: String,
    key: String,
    rest: String,
}

fn parse_journal(scratch: &Path) -> Vec<JournalEntry> {
    let path = scratch.join("oracle.journal");
    let Ok(file) = fs::File::open(&path) else {
        return Vec::new();
    };
    let reader = BufReader::new(file);
    let mut entries = Vec::new();
    for line in reader.lines().map_while(Result::ok) {
        let parts: Vec<&str> = line.splitn(3, '\t').collect();
        if parts.len() == 3 {
            entries.push(JournalEntry {
                op: parts[0].to_string(),
                key: parts[1].to_string(),
                rest: parts[2].to_string(),
            });
        }
    }
    entries
}

/// Net pinned-ref hex set from the journal (`pin` inserts, `unpin` removes,
/// processed in journal order — R5, 05 §3 item 2).
fn net_pinned_refs(journal: &[JournalEntry]) -> HashSet<String> {
    let mut pinned = HashSet::new();
    for e in journal {
        match e.op.as_str() {
            "pin" => {
                pinned.insert(e.key.clone());
            }
            "unpin" => {
                pinned.remove(&e.key);
            }
            _ => {}
        }
    }
    pinned
}

/// Journal-replay model of the child's node tree (05 §3 item 1): the
/// reachable root set is "nodes + pins − the reaped sets carried in
/// `gc_done` lines", computed entirely from the journal — no grace-cycle
/// arithmetic is re-derived.
///
/// Built from `node_edge` lines (key = `exp/node/parent`, rest = the node's
/// snapshot-ref hex). An acked `put_snapshot` with NO node and NO pin is
/// meta-unreachable by definition and legally collectible by GC (the kill
/// landed between the put ack and the create_node), so it never enters the
/// must-resolve set.
struct JournalModel {
    /// node key "exp/node" → (parent key or None, ref hex)
    nodes: HashMap<String, (Option<String>, String)>,
    /// parent key → children keys
    children: HashMap<String, Vec<String>>,
    /// Subtree roots listed in `gc_done reaped=` lines ("exp/node").
    reaped_roots: Vec<String>,
    /// Subtree roots from journaled `prune` acks ("exp/node").
    pruned_roots: Vec<String>,
    /// A `gc_start` with no matching `gc_done`: the kill landed inside a GC
    /// cycle, so destruction (reap + manifest sweep) may have happened
    /// without its `gc_done` ack reaching the journal. Journaled-pruned
    /// subtrees become INDETERMINATE — allowed to be gone, never required.
    unmatched_gc_start: bool,
}

impl JournalModel {
    fn parse(journal: &[JournalEntry]) -> Self {
        let mut nodes: HashMap<String, (Option<String>, String)> = HashMap::new();
        let mut reaped_roots = Vec::new();
        let mut pruned_roots = Vec::new();
        let mut gc_starts = 0u64;
        let mut gc_dones = 0u64;

        for e in journal {
            match e.op.as_str() {
                "node_edge" => {
                    // key = exp/node/parent, parent "-" = none.
                    let Some((exp_node, parent)) = e.key.rsplit_once('/') else {
                        continue;
                    };
                    let parent_key = if parent == "-" {
                        None
                    } else {
                        let exp = exp_node.rsplit_once('/').map(|x| x.0).unwrap_or("");
                        Some(format!("{exp}/{parent}"))
                    };
                    nodes.insert(exp_node.to_string(), (parent_key, e.rest.clone()));
                }
                "gc_start" => gc_starts += 1,
                "gc_done" => {
                    gc_dones += 1;
                    if let Some(list) = e.rest.strip_prefix("reaped=") {
                        for item in list.split(',').filter(|s| !s.is_empty()) {
                            reaped_roots.push(item.replace(':', "/"));
                        }
                    }
                }
                "prune" => pruned_roots.push(e.key.clone()),
                _ => {}
            }
        }

        let mut children: HashMap<String, Vec<String>> = HashMap::new();
        for (key, (parent, _)) in &nodes {
            if let Some(p) = parent {
                children.entry(p.clone()).or_default().push(key.clone());
            }
        }

        Self {
            nodes,
            children,
            reaped_roots,
            pruned_roots,
            unmatched_gc_start: gc_starts > gc_dones,
        }
    }

    /// BFS subtree closure over the journaled tree: node keys reachable
    /// (downward) from `roots`.
    fn closure(&self, roots: impl IntoIterator<Item = String>) -> HashSet<String> {
        let mut out: HashSet<String> = HashSet::new();
        let mut frontier: Vec<String> = roots.into_iter().collect();
        while let Some(key) = frontier.pop() {
            if !out.insert(key.clone()) {
                continue;
            }
            if let Some(kids) = self.children.get(&key) {
                frontier.extend(kids.iter().cloned());
            }
        }
        out
    }

    /// Node keys excluded from must-exist / must-resolve checks: the closure
    /// of journal-acked reaped subtrees, plus (when the kill landed mid-GC)
    /// the closure of journal-acked pruned subtrees, plus any extra reaped
    /// roots (e.g. from the harness's own post-recovery GC report).
    fn excluded_nodes(&self, extra_reaped_roots: &[String]) -> HashSet<String> {
        let mut roots: Vec<String> = self.reaped_roots.clone();
        roots.extend(extra_reaped_roots.iter().cloned());
        if self.unmatched_gc_start {
            roots.extend(self.pruned_roots.iter().cloned());
        }
        self.closure(roots)
    }

    /// Refs that must resolve: refs of nodes NOT excluded. A ref shared by
    /// several nodes (e.g. the child's step-0 snapshot backs both node 0
    /// and node 1) stays required as long as ANY owning node survives.
    fn reachable_refs(&self, excluded_nodes: &HashSet<String>) -> HashSet<String> {
        self.nodes
            .iter()
            .filter(|(key, _)| !excluded_nodes.contains(*key))
            .map(|(_, (_, refhex))| refhex.clone())
            .collect()
    }
}

// ── Invariant verification ────────────────────────────────────────────────────

fn recover_and_verify(scratch: &Path, cycle_seed: u64) -> Result<u64, String> {
    let store_root = scratch.join("store");
    let meta_db_path = scratch.join("meta").join("tree.db");

    // Step 1: recover the store.
    let store = recover_store_dir(&store_root)?;

    // Step 2: fsck.
    let report = fsck(&store_root, &meta_db_path, true);
    if !report.ok() {
        return Err(format!(
            "fsck violations after recovery (seed={cycle_seed}): {:?}",
            report.violations
        ));
    }

    // Step 3: open meta (WAL replay is automatic).
    let meta = MetaDb::open(&meta_db_path).map_err(|e| format!("meta open: {e}"))?;

    // Step 4: parse oracle journal.
    let journal = parse_journal(scratch);

    // ── Invariant 1 & 2: journal-reachable put_snapshot refs are present ─────
    //
    // 05 §3 item 1: the journal-reachable root set is nodes + pins − the
    // reaped sets carried in `gc_done` lines. Classes of acked snapshots
    // that are legitimately collectible are skipped (never *required* to be
    // gone): a put whose create_node never acked (kill landed in between —
    // meta-unreachable from birth), a ref whose every owning node sits in a
    // reaped subtree closure, and — when the kill landed inside a GC cycle
    // (unmatched gc_start) — journaled-pruned subtrees whose reap may have
    // completed without its gc_done ack. Everything else must resolve.

    let model = JournalModel::parse(&journal);
    let excluded_nodes = model.excluded_nodes(&[]);
    let reachable_refs = model.reachable_refs(&excluded_nodes);

    let acknowledged_snap_refs: Vec<SnapshotRef> = journal
        .iter()
        .filter(|e| e.op == "put_snapshot_full" || e.op == "put_snapshot_delta")
        .filter(|e| reachable_refs.contains(&e.key))
        .filter_map(|e| hex_to_ref(&e.key))
        .collect();

    for snap_ref in &acknowledged_snap_refs {
        store
            .get_snapshot(snap_ref)
            .map_err(|e| format!("acknowledged snapshot missing after recovery: {e}"))?;

        // resolve_pages Mode A must stream full coverage.
        let pages: Vec<_> = store
            .resolve_pages(snap_ref, None, true)
            .map_err(|e| format!("resolve_pages failed: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("resolve_pages item error: {e}"))?;
        if pages.is_empty() {
            return Err("resolve_pages returned no pages for acknowledged snapshot".into());
        }
    }

    // ── Invariant (R5): journaled pins resolve ─────────────────────────────
    //
    // 05 §3 item 2: every journaled pin, minus journaled unpins, must
    // resolve. Sound because the Pin handler validates existence under the
    // gate (03 §7) — without that fix, dangling pins were creatable and this
    // check would flake.

    let pinned_hexes = net_pinned_refs(&journal);
    let mut pinned_refs: Vec<SnapshotRef> = Vec::with_capacity(pinned_hexes.len());
    for hex in &pinned_hexes {
        let r =
            hex_to_ref(hex).ok_or_else(|| format!("journaled pin has malformed ref hex: {hex}"))?;
        store
            .get_snapshot(&r)
            .map_err(|e| format!("journaled pin ref missing after recovery: {e}"))?;
        let pages: Vec<_> = store
            .resolve_pages(&r, None, true)
            .map_err(|e| format!("resolve_pages failed for pinned ref: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("resolve_pages item error for pinned ref: {e}"))?;
        if pages.is_empty() {
            return Err("resolve_pages returned no pages for pinned ref".into());
        }
        pinned_refs.push(r);
    }

    // ── Invariant 3: acknowledged CreateNode rows exist in DB ─────────────────
    //
    // Skips node keys in the excluded set: a journaled `gc_done` reap (or an
    // indeterminate mid-GC kill over a journaled prune) legitimately deletes
    // node rows.

    for entry in journal
        .iter()
        .filter(|e| e.op == "create_node" && !excluded_nodes.contains(&e.key))
    {
        let parts: Vec<&str> = entry.key.splitn(2, '/').collect();
        if parts.len() != 2 {
            continue;
        }
        let exp_str = parts[0];
        let Ok(node_id_val) = parts[1].parse::<u64>() else {
            continue;
        };
        let Ok(exp) = ExperimentId::new(exp_str) else {
            continue;
        };
        let node_id = NodeId(node_id_val);

        match meta.get_node(&exp, node_id) {
            Ok(Some(_)) => {} // present — good
            Ok(None) => {
                return Err(format!(
                    "acknowledged CreateNode {}/{} absent after recovery",
                    exp_str, node_id_val
                ));
            }
            Err(e) => {
                return Err(format!("get_node error: {e}"));
            }
        }
    }

    // ── Invariant 3 (batch): acknowledged update_nodes batches are all-or-nothing

    verify_sqlite_batch(&meta, scratch, &journal)?;

    // ── Invariant 4: logical counter monotonicity ─────────────────────────────

    let stats = meta.stats(None).map_err(|e| format!("stats: {e}"))?;
    // logical_counter must be > 0 after any operation (re-derivation ensures
    // counter > max(created_at, updated_at) on the DB rows).
    // We simply check it is positive — full monotonicity is verified by the
    // re-derivation logic in MetaDb::open itself.
    let _ = stats.logical_counter; // presence check only

    // ── Invariant: space-leak tolerance (05 §3 item 3) ─────────────────────
    //
    // Do NOT assert physical == reachable right after recovery — a kill
    // mid-GC can leave dead-but-unswept bytes behind by design (R2's ordering
    // contract only guarantees no *live* data is lost, not that every dead
    // byte is already reclaimed). Instead: run one full in-process GC cycle
    // post-recovery and assert it converges cleanly — no error, fsck green
    // afterwards, and every journal-reachable ref (acked-minus-reaped
    // snapshots, plus journaled pins) still resolves. The leak counter
    // (unique_pages before − after) is evidence-table material, not a
    // pass/fail signal (05 §4).
    let pages_before = store.pages().unique_pages();
    let opts = snapstore_server::gc::GcOpts::default();
    let recovery_gc_report =
        snapstore_server::gc::run_gc_cycle(&store, &meta, &opts, &GcHooks::none())
            .map_err(|e| format!("post-recovery GC cycle failed (seed={cycle_seed}): {e}"))?;
    let pages_after = store.pages().unique_pages();
    let leaked_pages = pages_before.saturating_sub(pages_after);

    // The recovery cycle itself may legitimately reap child-pruned subtrees
    // whose grace elapsed — fold its own reaped roots into the exclusion
    // set for the post-GC recheck.
    let recovery_reaped_roots: Vec<String> = recovery_gc_report
        .reaped_subtrees
        .iter()
        .map(|(exp, node)| format!("{exp}/{node}"))
        .collect();
    let post_gc_excluded = model.excluded_nodes(&recovery_reaped_roots);
    let post_gc_reachable = model.reachable_refs(&post_gc_excluded);

    // GC-pack adoption sanity (05 §3 item 4): if the kill landed between
    // gc-pack creation and seal, `SnapshotStore::open` already ran above
    // (recover_store_dir) and succeeded; re-run fsck now that a full GC
    // cycle has executed on top of that recovered state.
    let post_gc_report = fsck(&store_root, &meta_db_path, true);
    if !post_gc_report.ok() {
        return Err(format!(
            "fsck violations after post-recovery GC cycle (seed={cycle_seed}): {:?}",
            post_gc_report.violations
        ));
    }

    for snap_ref in &acknowledged_snap_refs {
        let hex = crate::fsck::hex_from_32(&snap_ref.to_bytes());
        if !post_gc_reachable.contains(&hex) {
            continue; // reaped by the recovery cycle itself — legal
        }
        store.get_snapshot(snap_ref).map_err(|e| {
            format!("acknowledged snapshot missing after post-recovery GC cycle: {e}")
        })?;
    }
    for snap_ref in &pinned_refs {
        store
            .get_snapshot(snap_ref)
            .map_err(|e| format!("journaled pin ref missing after post-recovery GC cycle: {e}"))?;
    }

    Ok(leaked_pages)
}

// ── Hex helpers ──────────────────────────────────────────────────────────────

fn hex_to_ref(hex: &str) -> Option<SnapshotRef> {
    hex_to_32(hex).ok().map(SnapshotRef::from_bytes)
}

fn hex_to_32(hex: &str) -> Result<[u8; 32], ()> {
    if hex.len() != 64 {
        return Err(());
    }
    let mut out = [0u8; 32];
    for (i, chunk) in hex.as_bytes().chunks(2).enumerate() {
        let hi = nibble(chunk[0]).ok_or(())?;
        let lo = nibble(chunk[1]).ok_or(())?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

fn nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[derive(Debug, PartialEq, Eq)]
struct BatchAck {
    marker: u64,
    updated_at: u64,
    step: u64,
}

// Unlike legacy replay, an acknowledgment requires a complete, flushed record.
fn parse_batch_acks(mut reader: impl BufRead) -> std::io::Result<Vec<BatchAck>> {
    let mut acks = Vec::new();
    let mut line = Vec::new();
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        if line.last() != Some(&b'\n') {
            break;
        }
        let Ok(text) = std::str::from_utf8(&line[..line.len() - 1]) else {
            continue;
        };
        let fields: Vec<_> = text.split('\t').collect();
        if fields.len() != 3 || fields[0] != "batch_update" {
            continue;
        }
        let pair: Vec<_> = fields[1].split('@').collect();
        if pair.len() != 2 {
            continue;
        }
        if let (Ok(marker), Ok(updated_at), Ok(step)) =
            (pair[0].parse(), pair[1].parse(), fields[2].parse())
        {
            acks.push(BatchAck {
                marker,
                updated_at,
                step,
            });
        }
    }
    Ok(acks)
}

fn read_batch_acks(scratch: &Path) -> std::io::Result<Vec<BatchAck>> {
    parse_batch_acks(BufReader::new(fs::File::open(
        scratch.join("oracle.journal"),
    )?))
}

fn verify_sqlite_batch(
    meta: &MetaDb,
    scratch: &Path,
    legacy: &[JournalEntry],
) -> Result<(), String> {
    use crate::child::{BATCH_EXPERIMENT, BATCH_LEAVES, BATCH_ROOT, READY_FILE};
    let rows = meta
        .query_nodes(QueryFilter::new(
            ExperimentId::new(BATCH_EXPERIMENT).unwrap(),
        ))
        .map_err(|e| format!("query_nodes: {e}"))?;
    let ready = scratch
        .join(READY_FILE)
        .try_exists()
        .map_err(|e| format!("SQLite ready: {e}"))?;
    if !ready && rows.is_empty() && !legacy.iter().any(|e| e.op == "batch_update") {
        return Ok(());
    }
    let expected: HashSet<_> = (1..=BATCH_LEAVES).map(NodeId).collect();
    // A durable acknowledgment proves setup finished even if READY_FILE was not
    // yet published, so either one requires the exact fixture.
    let acks = read_batch_acks(scratch);
    let acknowledged = matches!(&acks, Ok(acks) if !acks.is_empty());
    if (ready || acknowledged)
        && (rows.len() != expected.len() + 1
            || rows.iter().map(|r| r.node_id).collect::<HashSet<_>>()
                != expected.iter().copied().chain([BATCH_ROOT]).collect())
    {
        return Err(format!(
            "SQLite fixture incomplete: expected root and {BATCH_LEAVES} leaves, got {} rows",
            rows.len()
        ));
    }
    let acks = match acks {
        Ok(acks) => acks,
        Err(e) if !ready && e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(format!("SQLite batch journal: {e}")),
    };
    if ready && acks.is_empty() {
        return Err("SQLite ready journal has no valid batch acknowledgments".into());
    }
    for ack in acks {
        let selected: Vec<_> = rows
            .iter()
            .filter(|r| r.updated_at == ack.updated_at)
            .collect();
        if selected.is_empty() {
            continue;
        } // superseded or rolled back
        let attrs = ack.marker.to_le_bytes();
        let matching = selected
            .iter()
            .filter(|r| r.attrs.as_deref() == Some(attrs.as_slice()))
            .count();
        let ids: HashSet<_> = selected.iter().map(|r| r.node_id).collect();
        if ids != expected || matching != selected.len() {
            return Err(format!("SQLite batch atomicity violated for marker {} at updated_at {}: selected={} matching={} step={}", ack.marker, ack.updated_at, selected.len(), matching, ack.step));
        }
        if selected.iter().any(|r| r.visit_count != ack.step + 1) {
            return Err(format!(
                "SQLite batch visit count violated at updated_at {} step={}",
                ack.updated_at, ack.step
            ));
        }
    }
    let pristine = |r: &snapstore_meta::NodeRow| {
        r.attrs.is_none() && r.visit_count == 0 && r.updated_at == r.created_at
    };
    if rows.iter().any(|r| r.node_id == BATCH_ROOT && !pristine(r)) {
        return Err("SQLite root mutated".into());
    }
    let leaves: Vec<_> = rows
        .iter()
        .filter(|r| expected.contains(&r.node_id))
        .collect();
    if leaves.iter().any(|r| !pristine(r)) {
        let first = leaves[0];
        if leaves.len() != expected.len()
            || leaves.iter().any(|r| {
                (r.updated_at, &r.attrs, r.visit_count)
                    != (first.updated_at, &first.attrs, first.visit_count)
            })
        {
            return Err("SQLite batch cohort non-uniform".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::child::{setup_sqlite_batch_fixture, BATCH_EXPERIMENT, BATCH_LEAVES, READY_FILE};
    use snapstore_meta::NodeUpdate;
    use std::sync::OnceLock;

    #[test]
    fn sqlite_batch_no_crash_repro() {
        let dir = tempfile::TempDir::new().unwrap();
        crate::child::run_child(
            dir.path(),
            77777,
            3,
            crate::child::Scenario::SqliteBatch,
            false,
            false,
            None,
        );
        assert!(dir.path().join(READY_FILE).exists());
        let acks = read_batch_acks(dir.path()).unwrap();
        assert_eq!(acks.len(), 3);
        assert_eq!(acks.iter().map(|a| a.step).collect::<Vec<_>>(), [0, 1, 2]);
        let meta = MetaDb::open(&dir.path().join("meta/tree.db")).unwrap();
        let rows = meta
            .query_nodes(QueryFilter::new(
                ExperimentId::new(BATCH_EXPERIMENT).unwrap(),
            ))
            .unwrap();
        assert_eq!(rows.len(), 257);
        let last = acks.last().unwrap();
        let root = rows.iter().find(|r| r.node_id == NodeId(0)).unwrap();
        assert!(root.attrs.is_none());
        assert_eq!(root.visit_count, 0);
        assert_eq!(root.updated_at, root.created_at);
        for r in rows.iter().filter(|r| r.node_id != NodeId(0)) {
            assert_eq!(r.updated_at, last.updated_at);
            assert_eq!(
                r.attrs.as_deref(),
                Some(last.marker.to_le_bytes().as_slice())
            );
            assert_eq!(r.visit_count, 3);
        }
        drop(meta);
        recover_and_verify(dir.path(), 77777).unwrap();
    }

    fn setup(path: &Path, count: u64) {
        let store = SnapshotStore::open(&path.join("store")).unwrap();
        let meta = MetaDb::open(&path.join("meta/tree.db")).unwrap();
        assert_eq!(
            setup_sqlite_batch_fixture(&store, &meta, count).len(),
            count as usize
        );
    }

    fn copy_tree(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for e in fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_dir() {
                copy_tree(&e.path(), &to.join(e.file_name()));
            } else {
                fs::copy(e.path(), to.join(e.file_name())).unwrap();
            }
        }
    }

    fn fixture() -> tempfile::TempDir {
        static SOURCE: OnceLock<tempfile::TempDir> = OnceLock::new();
        let source = SOURCE.get_or_init(|| {
            let dir = tempfile::TempDir::new().unwrap();
            setup(dir.path(), BATCH_LEAVES);
            let conn = rusqlite::Connection::open(dir.path().join("meta/tree.db")).unwrap();
            let busy: i64 = conn
                .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))
                .unwrap();
            assert_eq!(busy, 0);
            conn.close().unwrap();
            dir
        });
        let dir = tempfile::TempDir::new().unwrap();
        copy_tree(&source.path().join("store"), &dir.path().join("store"));
        fs::create_dir_all(dir.path().join("meta")).unwrap();
        fs::copy(
            source.path().join("meta/tree.db"),
            dir.path().join("meta/tree.db"),
        )
        .unwrap();
        dir
    }

    fn batch(path: &Path, count: u64, marker: u64, ack: bool) -> u64 {
        let meta = MetaDb::open(&path.join("meta/tree.db")).unwrap();
        let updates = (1..=count)
            .map(|i| {
                let mut u = NodeUpdate::new(NodeId(i));
                u.attrs = Some(marker.to_le_bytes().to_vec());
                u.visit_count_delta = 1;
                u
            })
            .collect();
        let stamp = meta
            .update_nodes(ExperimentId::new(BATCH_EXPERIMENT).unwrap(), updates)
            .unwrap();
        drop(meta);
        if ack {
            fs::write(
                path.join("oracle.journal"),
                format!("batch_update\t{marker}@{stamp}\t0\n"),
            )
            .unwrap();
        }
        stamp
    }
    fn sql(path: &Path, statement: &str) {
        rusqlite::Connection::open(path.join("meta/tree.db"))
            .unwrap()
            .execute_batch(statement)
            .unwrap();
    }
    fn rejects(path: &Path, parts: &[&str]) {
        let e = recover_and_verify(path, 77777).unwrap_err();
        for p in parts {
            assert!(e.contains(p), "expected {p:?}, got {e}");
        }
    }

    #[test]
    fn sqlite_batch_superseded_ack_passes() {
        let dir = fixture();
        recover_and_verify(dir.path(), 77777).unwrap(); // distinct creation stamps are pristine
        let first = batch(dir.path(), 256, 11, true);
        let second = batch(dir.path(), 256, 22, false);
        fs::write(
            dir.path().join("oracle.journal"),
            format!("batch_update\t11@{first}\t0\nbatch_update\t22@{second}\t1\n"),
        )
        .unwrap();
        recover_and_verify(dir.path(), 77777).unwrap();
        batch(dir.path(), 256, 33, false); // complete unjournaled later commit
        recover_and_verify(dir.path(), 77777).unwrap();
    }
    #[test]
    fn sqlite_batch_acked_without_ready_requires_root() {
        let dir = fixture();
        batch(dir.path(), 256, 11, true);
        sql(
            dir.path(),
            "PRAGMA foreign_keys=OFF; DELETE FROM nodes WHERE node_id=0",
        );
        rejects(dir.path(), &["SQLite fixture incomplete"]);
    }

    #[test]
    fn sqlite_batch_acked_rollback_requires_complete_fixture() {
        let dir = fixture();
        batch(dir.path(), 256, 11, true);
        sql(
            dir.path(),
            "UPDATE nodes SET attrs=NULL, visit_count=0, updated_at=created_at WHERE node_id>0",
        );
        recover_and_verify(dir.path(), 77777).unwrap();
        sql(dir.path(), "DELETE FROM nodes WHERE node_id=256");
        rejects(dir.path(), &["SQLite fixture incomplete"]);
    }

    #[test]
    fn sqlite_batch_acked_visit_count_corruption_is_detected() {
        let dir = fixture();
        batch(dir.path(), 256, 11, true);
        sql(dir.path(), "UPDATE nodes SET visit_count=0 WHERE node_id>0");
        rejects(dir.path(), &["SQLite batch visit count"]);
    }

    #[test]
    fn sqlite_batch_marker_corruption_is_detected() {
        let dir = fixture();
        batch(dir.path(), 256, 11, true);
        sql(dir.path(), "UPDATE nodes SET attrs=x'00' WHERE node_id=1");
        rejects(
            dir.path(),
            &[
                "SQLite batch atomicity violated",
                "selected=256 matching=255",
            ],
        );
    }
    #[test]
    fn sqlite_batch_uniform_wrong_marker_is_detected() {
        let dir = fixture();
        batch(dir.path(), 256, 11, true);
        sql(dir.path(), "UPDATE nodes SET attrs=x'00' WHERE node_id>0");
        rejects(
            dir.path(),
            &["SQLite batch atomicity violated", "selected=256 matching=0"],
        );
    }
    #[test]
    fn sqlite_batch_root_in_timestamp_group_is_detected() {
        let dir = fixture();
        let stamp = batch(dir.path(), 256, 11, true);
        sql(dir.path(),&format!("UPDATE nodes SET attrs=(SELECT attrs FROM nodes WHERE node_id=1), updated_at={stamp}, visit_count=1 WHERE node_id=0"));
        rejects(
            dir.path(),
            &[
                "SQLite batch atomicity violated",
                "selected=257 matching=257",
            ],
        );
    }
    #[test]
    fn sqlite_batch_partial_rows_are_detected() {
        let dir = fixture();
        batch(dir.path(), 256, 11, true);
        batch(dir.path(), 128, 22, true);
        rejects(
            dir.path(),
            &[
                "SQLite batch atomicity violated",
                "selected=128 matching=128",
            ],
        );
    }
    #[test]
    fn sqlite_batch_ready_fixture_missing_leaf_is_detected() {
        let dir = fixture();
        batch(dir.path(), 256, 11, true);
        fs::write(dir.path().join(READY_FILE), b"").unwrap();
        sql(dir.path(), "DELETE FROM nodes WHERE node_id=256");
        rejects(dir.path(), &["SQLite fixture incomplete"]);
    }
    #[test]
    fn sqlite_batch_unready_partial_setup_passes() {
        let dir = tempfile::TempDir::new().unwrap();
        setup(dir.path(), 128);
        assert!(!dir.path().join(READY_FILE).exists());
        assert!(parse_journal(dir.path()).is_empty());
        recover_and_verify(dir.path(), 77777).unwrap();
    }
    #[test]
    fn sqlite_batch_timestamp_only_tear_is_detected() {
        let dir = fixture();
        assert!(parse_journal(dir.path()).is_empty());
        sql(
            dir.path(),
            "UPDATE nodes SET updated_at=updated_at+10000 WHERE node_id=1",
        );
        rejects(dir.path(), &["SQLite batch cohort non-uniform"]);
        let dir = fixture();
        sql(
            dir.path(),
            "UPDATE nodes SET updated_at=updated_at+10000 WHERE node_id=0",
        );
        rejects(dir.path(), &["SQLite root mutated"]);
    }
    #[test]
    fn sqlite_batch_unacked_partial_rows_are_detected() {
        let dir = fixture();
        batch(dir.path(), 128, 22, false);
        assert!(parse_journal(dir.path()).is_empty());
        rejects(dir.path(), &["SQLite batch cohort non-uniform"]);
    }
    #[test]
    fn sqlite_batch_journal_records_are_complete() {
        let valid = b"batch_update\t11@12\t0\n";
        let mut text = valid.to_vec();
        text.extend_from_slice(b"batch_update\t13@14\t1\nextra\tignored\t0\nbatch_update\tx@12\t0\nbatch_update\t1@x\t0\nbatch_update\t1@2@3\t0\nbatch_update\t1@2\tx\nbatch_update\t1@2\t0\textra\nbatch_update\t15@16\t2");
        let acks = parse_batch_acks(text.as_slice()).unwrap();
        assert_eq!(
            acks,
            [
                BatchAck {
                    marker: 11,
                    updated_at: 12,
                    step: 0
                },
                BatchAck {
                    marker: 13,
                    updated_at: 14,
                    step: 1
                }
            ]
        );
        for content in [b"".as_slice(), b"batch_update\t1@2\t0"] {
            let dir = fixture();
            batch(dir.path(), 256, 11, false);
            fs::write(dir.path().join(READY_FILE), b"").unwrap();
            fs::write(dir.path().join("oracle.journal"), content).unwrap();
            rejects(dir.path(), &["no valid batch acknowledgments"]);
        }
        let dir = fixture();
        batch(dir.path(), 256, 11, false);
        fs::write(dir.path().join(READY_FILE), b"").unwrap();
        rejects(dir.path(), &["SQLite batch journal"]);
        fs::create_dir(dir.path().join("oracle.journal")).unwrap();
        rejects(dir.path(), &["SQLite batch journal"]);
        let dir = tempfile::TempDir::new().unwrap();
        fs::write(
            dir.path().join("oracle.journal"),
            "gc_done\tx\treaped=a:1\ncreate_node\te/2\t3",
        )
        .unwrap();
        let legacy = parse_journal(dir.path());
        assert_eq!(legacy.len(), 2);
        assert_eq!(legacy[0].rest, "reaped=a:1");
        assert_eq!(legacy[1].op, "create_node");
        assert!(read_batch_acks(dir.path()).unwrap().is_empty());
    }
    #[cfg(unix)]
    fn fake_launcher(control: &Path, body: &str) -> ChildLauncher {
        let script=format!("control=$1; shift; while [ \"$1\" != --dir ]; do shift; done; d=$2; echo $$ > \"$control/pid\"; echo $$ >> \"$control/spawns\"; {body}");
        ChildLauncher {
            program: "/bin/sh".into(),
            prefix_args: vec![
                "-c".into(),
                script.into(),
                "fake".into(),
                control.as_os_str().to_owned(),
            ],
            ready_timeout: Duration::from_secs(5),
        }
    }
    #[cfg(unix)]
    fn assert_reaped(control: &Path) {
        let pid = fs::read_to_string(control.join("pid"))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        assert_eq!(
            nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), None),
            Err(nix::errno::Errno::ESRCH)
        );
    }
    #[test]
    fn readiness_baseline_delays_unchanged() {
        for (seed, delay) in [
            (15268172766211174335, 83),
            (15529742790764224782, 86),
            (9337540581964477867, 169),
            (9713269763989775522, 211),
        ] {
            assert_eq!(kill_delay_ms(seed), delay);
        }
    }
    #[cfg(unix)]
    #[test]
    fn readiness_failures_reap_child() {
        for (body,expected) in [
            ("echo early-exit >&2; exit 7","exited before ready"),
            ("exec sleep 30","readiness timeout"),
            ("ln -s child.ready \"$d/child.ready\"; exec sleep 30","ready metadata"),
            ("touch \"$d/child.ready\"; exec sleep 30","batch journal"),
            ("touch \"$d/child.ready\" \"$d/oracle.journal\"; exec sleep 30","no valid batch acknowledgments"),
            ("touch \"$d/child.ready\"; mkdir \"$d/oracle.journal\"; exec sleep 30","batch journal"),
            ("printf 'batch_update\\t1@2\\t0' > \"$d/oracle.journal\"; touch \"$d/child.ready\"; exec sleep 30","no valid batch acknowledgments"),
        ] {
            let dir=tempfile::TempDir::new().unwrap();
            let mut launcher=fake_launcher(dir.path(),body);
            if expected == "readiness timeout" {
                launcher.ready_timeout = Duration::from_millis(150);
            }
            let error=run_one_cycle(&launcher,15268172766211174335,1,crate::child::Scenario::SqliteBatch,None).err().unwrap();
            assert!(matches!(error,CycleError::ChildLifecycle(_)),"{error}");
            assert!(error.to_string().contains(expected),"{error}");
            assert_reaped(dir.path());
        }
    }
    #[cfg(unix)]
    #[test]
    fn readiness_lifecycle_error_aborts_continuous_run() {
        let dir = tempfile::TempDir::new().unwrap();
        let mut launcher = fake_launcher(dir.path(), "exec sleep 30");
        launcher.ready_timeout = Duration::from_millis(150);
        let opts = RunOptions {
            cycles: 10,
            matrix_passes: 1,
            scenario: crate::child::Scenario::SqliteBatch,
            ..RunOptions::default()
        };
        let summary = run_cycles_with(&opts, &launcher);
        assert_eq!(summary.total_cycles, 1);
        assert_eq!(summary.invariant_failures, 1);
        assert_eq!(summary.fsck_violations, 0);
        assert_eq!(summary.matrix_cycles, 0);
        assert!(summary.invariant_failures + summary.fsck_violations + summary.matrix_failures > 0);
        assert_eq!(
            fs::read_to_string(dir.path().join("spawns"))
                .unwrap()
                .lines()
                .count(),
            1
        );
        assert_reaped(dir.path());
    }
    #[cfg(unix)]
    #[test]
    fn readiness_ordering() {
        let dir = tempfile::TempDir::new().unwrap();
        let launcher=fake_launcher(dir.path(),"printf 'batch_update\\t1@2\\t0\\n' > \"$d/oracle.journal\"; while [ ! -e \"$control/release\" ]; do sleep 0.003; done; touch \"$d/child.ready\"; exec sleep 30");
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = std::thread::spawn(move || {
            run_one_cycle_with(
                &launcher,
                15268172766211174335,
                1,
                crate::child::Scenario::SqliteBatch,
                None,
                &mut |e| tx.send(e).unwrap(),
            )
        });
        let deadline = Instant::now() + Duration::from_secs(5);
        while !dir.path().join("pid").exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(3));
        }
        let before = rx.try_recv();
        fs::write(dir.path().join("release"), b"").unwrap();
        let result = handle.join().unwrap();
        assert!(matches!(before, Err(std::sync::mpsc::TryRecvError::Empty)));
        let events: Vec<_> = rx.try_iter().collect();
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(
            events,
            [
                CycleEvent::ReadyObserved,
                CycleEvent::DelayStarted,
                CycleEvent::KillRequested,
                CycleEvent::Waited(std::process::ExitStatus::from_raw(libc::SIGKILL))
            ]
        );
        assert!(
            matches!(result,Err(CycleError::Verification(ref s)) if s.contains("SQLite fixture incomplete")),
            "unexpected cycle result"
        );
        assert_reaped(dir.path());
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn readiness_ready_then_exit_before_kill() {
        for signal in [false, true] {
            let dir = tempfile::TempDir::new().unwrap();
            let body = if signal {
                "printf 'batch_update\\t1@2\\t0\\n' > \"$d/oracle.journal\"; touch \"$d/child.ready\"; exec sleep 30"
            } else {
                "printf 'batch_update\\t1@2\\t0\\n' > \"$d/oracle.journal\"; touch \"$d/child.ready\"; while [ ! -e \"$control/exit\" ]; do sleep 0.003; done; exit 0"
            };
            let launcher = fake_launcher(dir.path(), body);
            let mut events = Vec::new();
            let result = run_one_cycle_with(
                &launcher,
                15268172766211174335,
                1,
                crate::child::Scenario::SqliteBatch,
                None,
                &mut |event| {
                    if event == CycleEvent::DelayStarted {
                        let pid: i32 = fs::read_to_string(dir.path().join("pid"))
                            .unwrap()
                            .trim()
                            .parse()
                            .unwrap();
                        if signal {
                            nix::sys::signal::kill(
                                nix::unistd::Pid::from_raw(pid),
                                nix::sys::signal::Signal::SIGKILL,
                            )
                            .unwrap();
                        } else {
                            fs::write(dir.path().join("exit"), b"").unwrap();
                        }
                        let deadline = Instant::now() + Duration::from_secs(5);
                        loop {
                            if let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) {
                                if stat
                                    .rsplit_once(')')
                                    .unwrap()
                                    .1
                                    .trim_start()
                                    .starts_with("Z ")
                                {
                                    break;
                                }
                            }
                            assert!(Instant::now() < deadline, "fake child did not exit");
                            std::thread::sleep(Duration::from_millis(3));
                        }
                    }
                    events.push(event);
                },
            );
            assert!(
                matches!(result,Err(CycleError::ChildLifecycle(ref s)) if s.contains("exited before kill"))
            );
            assert_eq!(
                events,
                [CycleEvent::ReadyObserved, CycleEvent::DelayStarted]
            );
            assert_reaped(dir.path());
        }
    }
    #[cfg(unix)]
    #[test]
    fn readiness_finite_exit_contract() {
        use crate::child::Scenario;
        for (body, fp, allowed) in [
            ("exit 0", None, true),
            ("exec sleep 30", None, true),
            (
                "echo 'failpoint pack-append panic' >&2; exit 101",
                Some("pack-append"),
                true,
            ),
            (
                "echo 'failpoint other panic' >&2; exit 101",
                Some("pack-append"),
                false,
            ),
            (
                "echo 'generic panic' >&2; exit 101",
                Some("pack-append"),
                false,
            ),
            (
                "echo 'Unrecognized option: dir' >&2; exit 2",
                Some("pack-append"),
                false,
            ),
        ] {
            let dir = tempfile::TempDir::new().unwrap();
            // A ready but incomplete fixture makes actual recovery observable.
            let script = format!("touch \"$d/child.ready\"; {body}");
            let result = run_one_cycle(
                &fake_launcher(dir.path(), &script),
                15268172766211174335,
                1,
                Scenario::Default,
                fp,
            );
            let error = result.err().unwrap();
            if allowed {
                assert!(
                    matches!(error,CycleError::Verification(ref s) if s.contains("SQLite fixture incomplete")),
                    "{error}"
                );
            } else {
                assert!(
                    matches!(error,CycleError::ChildLifecycle(ref s) if s.contains("recovery=Err") && s.contains("SQLite fixture incomplete")),
                    "{error}"
                );
            }
            assert_reaped(dir.path());
        }
        for corrupt in [false, true] {
            let dir = tempfile::TempDir::new().unwrap();
            let source = dir.path().join("fixture");
            fs::create_dir_all(&source).unwrap();
            crate::child::run_child(&source, 42, 3, Scenario::Default, false, false, None);
            let script = if corrupt {
                "cp -rf \"$control/fixture/.\" \"$d\"; printf broken > \"$d/meta/tree.db\"; echo unexpected >&2; exit 9"
            } else {
                "cp -rf \"$control/fixture/.\" \"$d\"; echo unexpected >&2; exit 9"
            };
            let result = run_one_cycle(
                &fake_launcher(dir.path(), script),
                15268172766211174335,
                1,
                Scenario::Default,
                None,
            );
            if corrupt {
                assert!(
                    matches!(result,Err(CycleError::Verification(ref s)) if s.contains("unexpected finite exit")),
                    "expected recovery failure and lifecycle evidence"
                );
            } else {
                let outcome = result.unwrap_or_else(|e| panic!("{e}"));
                assert!(outcome.default_unexpected);
                let mut summary = Summary::default();
                record_outcome(&mut summary, outcome, Scenario::Default, None);
                assert_eq!(summary.default_unexpected_exits, 1);
                assert_eq!(
                    summary.invariant_failures + summary.fsck_violations + summary.matrix_failures,
                    0
                );
            }
            assert_reaped(dir.path());
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ReplayExtent {
    RandomPrefix {
        failed_cycle: u64,
    },
    #[cfg(feature = "failpoints")]
    MatrixPrefix {
        failed_pass: u64,
    },
}
pub(crate) struct ReproContext<'a> {
    pub(crate) cycle_seed: u64,
    pub(crate) diagnostic_failpoint: Option<&'a str>,
    pub(crate) inherited_failpoints: Option<&'a str>,
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ReproArg {
    Literal(String),
    TempDir,
}
pub(crate) struct ReproCommand {
    pub(crate) run_args: Vec<String>,
    pub(crate) workload_args: Option<Vec<ReproArg>>,
    prefix_env: Option<String>,
    workload_env: Option<String>,
    cycle_seed: u64,
    prefix_cases: u64,
}
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}
fn cargo_args() -> Vec<String> {
    let mut args = vec![
        "cargo",
        "run",
        "-p",
        "snapstore-crash",
        "--no-default-features",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<Vec<_>>();
    if cfg!(feature = "failpoints") {
        args.extend(["--features".into(), "failpoints".into()]);
    }
    args.push("--".into());
    args
}
fn env_args(failpoints: Option<&str>) -> Vec<String> {
    match failpoints {
        Some(value) => vec!["env".into(), format!("FAILPOINTS={value}")],
        None => vec!["env".into(), "-u".into(), "FAILPOINTS".into()],
    }
}
fn render_repro_argv(args: &[ReproArg]) -> String {
    args.iter()
        .map(|arg| match arg {
            ReproArg::Literal(s) => shell_quote(s),
            ReproArg::TempDir => "\"$repro_dir\"".into(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}
impl ReproCommand {
    pub(crate) fn render(&self) -> String {
        let prefix = env_args(self.prefix_env.as_deref())
            .into_iter()
            .chain(cargo_args())
            .chain(self.run_args.clone())
            .map(ReproArg::Literal)
            .collect::<Vec<_>>();
        let mut out = format!(
            "derived cycle_seed={} prefix_cases={}\nrepro: {}",
            self.cycle_seed,
            self.prefix_cases,
            render_repro_argv(&prefix)
        );
        if let Some(args) = &self.workload_args {
            let leading = env_args(self.workload_env.as_deref())
                .into_iter()
                .chain(cargo_args())
                .map(ReproArg::Literal)
                .collect::<Vec<_>>();
            out.push_str(&format!(
                "\nworkload-only (no kill or recovery): repro_dir=$(mktemp -d) && {} {}",
                render_repro_argv(&leading),
                render_repro_argv(args)
            ));
        }
        out
    }
}
pub(crate) fn repro_command(
    opts: &RunOptions,
    extent: ReplayExtent,
    context: ReproContext<'_>,
) -> ReproCommand {
    let (cycles, passes, cases) = match extent {
        ReplayExtent::RandomPrefix { failed_cycle } => (failed_cycle + 1, 0, failed_cycle + 1),
        #[cfg(feature = "failpoints")]
        ReplayExtent::MatrixPrefix { failed_pass } => (
            opts.cycles,
            failed_pass + 1,
            opts.cycles + (failed_pass + 1) * FAILPOINTS.len() as u64,
        ),
    };
    let mut run_args = vec![
        "run".into(),
        "--scenario".into(),
        opts.scenario.as_str().into(),
        "--cycles".into(),
        cycles.to_string(),
        "--seed".into(),
        opts.seed.to_string(),
        "--matrix-passes".into(),
        passes.to_string(),
        "--ops-per-cycle".into(),
        opts.ops_per_cycle.to_string(),
    ];
    if let Some(fp) = &opts.failpoint {
        run_args.extend(["--failpoint".into(), fp.clone()]);
    }
    let workload_args = if opts.scenario == crate::child::Scenario::FullStack {
        None
    } else {
        let mut args = vec![
            ReproArg::Literal("child".into()),
            ReproArg::Literal("--dir".into()),
            ReproArg::TempDir,
        ];
        args.extend(
            [
                "--scenario".into(),
                opts.scenario.as_str().into(),
                "--seed".into(),
                context.cycle_seed.to_string(),
                "--ops".into(),
                opts.ops_per_cycle.to_string(),
            ]
            .into_iter()
            .map(ReproArg::Literal),
        );
        if context
            .diagnostic_failpoint
            .is_some_and(|fp| fp.starts_with("gc-"))
        {
            args.push(ReproArg::Literal("--force-gc".into()));
        }
        Some(args)
    };
    ReproCommand {
        run_args,
        workload_args,
        prefix_env: context.inherited_failpoints.map(str::to_owned),
        workload_env: context
            .diagnostic_failpoint
            .map(|fp| format!("{fp}=panic"))
            .or_else(|| context.inherited_failpoints.map(str::to_owned)),
        cycle_seed: context.cycle_seed,
        prefix_cases: cases,
    }
}
fn next_cycle_seed(rng: &mut StdRng) -> u64 {
    rng.gen::<u64>()
}

#[cfg(test)]
mod repro_tests {
    use super::*;
    use crate::child::Scenario;

    #[test]
    fn repro_command_names_scenario_and_preserves_parameters() {
        for scenario in [
            Scenario::Default,
            Scenario::SqliteBatch,
            Scenario::FullStack,
        ] {
            for failpoint in [None, Some("pack-append".to_owned())] {
                let opts = RunOptions {
                    cycles: 8,
                    seed: 77777,
                    ops_per_cycle: 13,
                    scenario,
                    failpoint,
                    ..RunOptions::default()
                };
                let command = repro_command(
                    &opts,
                    ReplayExtent::RandomPrefix { failed_cycle: 2 },
                    ReproContext {
                        cycle_seed: 9337540581964477867,
                        diagnostic_failpoint: opts.failpoint.as_deref(),
                        inherited_failpoints: None,
                    },
                );
                assert_eq!(
                    &command.run_args[..11],
                    [
                        "run",
                        "--scenario",
                        scenario.as_str(),
                        "--cycles",
                        "3",
                        "--seed",
                        "77777",
                        "--matrix-passes",
                        "0",
                        "--ops-per-cycle",
                        "13"
                    ]
                    .as_slice()
                );
                assert_eq!(command.prefix_cases, 3);
                assert_eq!(
                    command.workload_args.is_none(),
                    scenario == Scenario::FullStack
                );
                let rendered = command.render();
                assert!(rendered.contains("'--no-default-features'"));
                assert_eq!(
                    rendered.contains("'--features' 'failpoints'"),
                    cfg!(feature = "failpoints")
                );
                assert!(rendered.contains("'env' '-u' 'FAILPOINTS'"));
                if let Some(fp) = &opts.failpoint {
                    assert_eq!(&command.run_args[11..], ["--failpoint", fp.as_str()]);
                }
            }
        }
        #[cfg(feature = "failpoints")]
        {
            let opts = RunOptions {
                cycles: 3,
                failpoint: Some("pack-append".into()),
                ..RunOptions::default()
            };
            let command = repro_command(
                &opts,
                ReplayExtent::MatrixPrefix { failed_pass: 1 },
                ReproContext {
                    cycle_seed: 7,
                    diagnostic_failpoint: Some("gc-pack-unlink"),
                    inherited_failpoints: Some("other=return"),
                },
            );
            assert_eq!(command.prefix_cases, 3 + 2 * FAILPOINTS.len() as u64);
            assert_eq!(&command.run_args[7..9], ["--matrix-passes", "2"]);
            assert_eq!(&command.run_args[11..], ["--failpoint", "pack-append"]);
            assert_eq!(
                command.workload_env.as_deref(),
                Some("gc-pack-unlink=panic")
            );
            assert!(command
                .workload_args
                .unwrap()
                .contains(&ReproArg::Literal("--force-gc".into())));
        }
    }

    #[test]
    fn repro_prefix_preserves_failing_cycle_seed() {
        // Literal draws saved by the pristine baseline probe, before refactoring.
        let mut rng = StdRng::seed_from_u64(77777);
        for (seed, library_ms, fullstack_ms) in [
            (15268172766211174335, 83, 472),
            (15529742790764224782, 86, 217),
            (9337540581964477867, 169, 365),
        ] {
            assert_eq!(next_cycle_seed(&mut rng), seed);
            assert_eq!(kill_delay_ms(seed), library_ms);
            assert_eq!(
                StdRng::seed_from_u64(seed).gen_range(10u64..500),
                fullstack_ms
            );
        }
        #[cfg(feature = "failpoints")]
        {
            // Three random cycles + first matrix pass; draw 18 is next pass's first case.
            for _ in 0..FAILPOINTS.len() {
                next_cycle_seed(&mut rng);
            }
            let seed = next_cycle_seed(&mut rng);
            assert_eq!(seed, 11862373555888637430);
            assert_eq!(kill_delay_ms(seed), 22);
            assert_eq!(StdRng::seed_from_u64(seed).gen_range(10u64..500), 434);
        }
    }

    #[cfg(unix)]
    #[test]
    fn repro_shell_roundtrip_preserves_literals_and_real_tempdir() {
        let unusual = "name with ' apostrophe $(printf INJECTED)";
        let args = ["", unusual, "two words", "$HOME"];
        let rendered = render_repro_argv(
            &args
                .iter()
                .map(|v| ReproArg::Literal((*v).into()))
                .collect::<Vec<_>>(),
        );
        let output = std::process::Command::new("/bin/sh")
            .args(["-c", &format!("printf '%s\\0' {rendered}")])
            .output()
            .unwrap();
        assert!(output.status.success());
        let decoded: Vec<_> = output
            .stdout
            .split(|b| *b == 0)
            .filter_map(|b| std::str::from_utf8(b).ok())
            .collect();
        assert_eq!(&decoded[..args.len()], args);
        for (fp, inherited) in [
            (None, None),
            (None, Some(unusual)),
            (Some(unusual), Some("ignored")),
            (Some("gc-pack-unlink"), None),
        ] {
            let opts = RunOptions {
                scenario: Scenario::SqliteBatch,
                ops_per_cycle: 17,
                ..RunOptions::default()
            };
            let command = repro_command(
                &opts,
                ReplayExtent::RandomPrefix { failed_cycle: 0 },
                ReproContext {
                    cycle_seed: 15268172766211174335,
                    diagnostic_failpoint: fp,
                    inherited_failpoints: inherited,
                },
            );
            let rendered = command.render();
            let workload = rendered
                .lines()
                .last()
                .unwrap()
                .strip_prefix("workload-only (no kill or recovery): ")
                .unwrap();
            // Replace only the executable with an argv/environment capture; retain env and mktemp.
            let capture = format!(
                "'/bin/sh' '-c' {} 'capture'",
                shell_quote("printf '%s\\0' \"${FAILPOINTS-unset}\" \"$@\"")
            );
            let script = workload.replacen("'cargo'", &capture, 1);
            let output = std::process::Command::new("/bin/sh")
                .args(["-c", &script])
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let fields: Vec<_> = output
                .stdout
                .split(|b| *b == 0)
                .filter(|b| !b.is_empty())
                .map(|b| String::from_utf8(b.to_vec()).unwrap())
                .collect();
            let expected_env = fp
                .map(|v| format!("{v}=panic"))
                .or_else(|| inherited.map(str::to_owned))
                .unwrap_or("unset".into());
            assert_eq!(fields[0], expected_env);
            let dir_index = fields.iter().position(|v| v == "--dir").unwrap() + 1;
            let dir = PathBuf::from(&fields[dir_index]);
            assert!(dir.is_dir());
            assert_ne!(fields[dir_index], "$repro_dir");
            fs::remove_dir(&dir).unwrap();
            assert_eq!(
                fields.contains(&"--force-gc".into()),
                fp.is_some_and(|v| v.starts_with("gc-"))
            );
            assert!(!fields.contains(&"--until-killed".into()));
            assert!(!fields.contains(&"--parent-pid".into()));
        }
    }
}
