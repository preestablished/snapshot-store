// ── snapstore-crash — crash-injection harness (M6) ──────────────────────────
//!
//! Subcommands:
//! - `child` — seeded workload process (spawned by the parent, killed with SIGKILL)
//! - `run`   — parent/test-runner: spawns children, kills them, recovers,
//!   runs fsck, and checks invariants
//! - `fsck`  — offline integrity check, prints JSON report

#![forbid(unsafe_code)]

mod child;
mod fsck;
mod fullstack;
mod gc_fixture;
mod harness;

// Re-export for integration tests.
pub use child::Scenario;
pub use fsck::{FsckReport, Violation};
pub use fullstack::find_server_binary;
pub use gc_fixture::{populate_gc_fixture, GcFixtureOpts, GcFixtureSummary};
pub use harness::{run_cycles, RunOptions, Summary};

use snapstore_types::PAGE_SIZE;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

// ── CLI ───────────────────────────────────────────────────────────────────────

#[derive(Parser)]
#[command(name = "snapstore-crash", about = "M6 crash-injection harness")]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Seeded child workload (spawned by `run`; not for direct use).
    Child {
        /// Scratch directory for the store + oracle journal.
        #[arg(long)]
        dir: PathBuf,
        /// PRNG seed for deterministic workload.
        #[arg(long)]
        seed: u64,
        /// Number of operations to run before exiting normally.
        #[arg(long, default_value_t = 128)]
        ops: u64,
        /// Workload scenario.
        #[arg(long, default_value = "default")]
        scenario: String,
        /// Force `gc` ops early and repeatedly (armed by the parent for the
        /// `--failpoint gc-*` matrix so the failpoint is reached within the
        /// op budget). `Default` scenario only.
        #[arg(long, default_value_t = false)]
        force_gc: bool,
        /// Continue SQLite batches until the parent kills this process.
        #[arg(long, default_value_t = false)]
        until_killed: bool,
        /// Expected supervising process (required in continuous mode).
        #[arg(long)]
        parent_pid: Option<u32>,
    },
    /// Parent: spawn + kill children, recover, check invariants.
    Run {
        /// Number of randomized kill cycles.
        #[arg(long, default_value_t = 5)]
        cycles: u64,
        /// Master PRNG seed.
        #[arg(long, default_value_t = 42)]
        seed: u64,
        /// Failpoint matrix passes (0 = skip; requires --features failpoints).
        #[arg(long, default_value_t = 1)]
        matrix_passes: u64,
        /// Operations per child cycle.
        #[arg(long, default_value_t = 64)]
        ops_per_cycle: u64,
        /// Workload scenario.
        #[arg(long, default_value = "default")]
        scenario: String,
        /// Arm one named failpoint for every randomized cycle (matrix-failure
        /// repro; requires --features failpoints).
        #[arg(long)]
        failpoint: Option<String>,
    },
    /// Offline integrity check — prints a JSON report and exits nonzero on violations.
    Fsck {
        /// Store root directory.
        #[arg(long)]
        store_root: PathBuf,
        /// Path to the SQLite meta database.
        #[arg(long)]
        meta_db: PathBuf,
        /// Re-hash every page payload and sealed pack body.
        #[arg(long, default_value_t = false)]
        deep: bool,
    },
    /// Populate a store with a seeded fork-tree fixture, prune subtrees, pin
    /// a sample of survivors, and write the expected surviving-ref set — the
    /// joint restore-after-GC verification artifact (06 §3). Does NOT run
    /// GC itself; the bridge side triggers it via a scratch server.
    PopulateGcFixture {
        /// Output directory: receives the populated store + fixture files.
        #[arg(long)]
        dir: PathBuf,
        /// PRNG seed for deterministic generation.
        #[arg(long)]
        seed: u64,
        /// Minimum number of nodes (snapshots) to generate.
        #[arg(long, default_value_t = 1000)]
        nodes: u64,
        /// Minimum number of non-root subtrees to prune.
        #[arg(long, default_value_t = 100)]
        pruned_subtrees: u64,
    },
}

// ── main ──────────────────────────────────────────────────────────────────────

fn main() {
    let cli = Cli::parse();

    match cli.command {
        // ── child ────────────────────────────────────────────────────────────
        Cmd::Child {
            dir,
            seed,
            ops,
            scenario,
            force_gc,
            until_killed,
            parent_pid,
        } => {
            let sc: child::Scenario = scenario.parse().unwrap_or_else(|e| {
                eprintln!("bad scenario: {e}");
                std::process::exit(1);
            });
            child::run_child(&dir, seed, ops, sc, force_gc, until_killed, parent_pid);
        }

        // ── run ──────────────────────────────────────────────────────────────
        Cmd::Run {
            cycles,
            seed,
            matrix_passes,
            ops_per_cycle,
            scenario,
            failpoint,
        } => {
            let sc: child::Scenario = scenario.parse().unwrap_or_else(|e| {
                eprintln!("bad scenario: {e}");
                std::process::exit(1);
            });

            let opts = RunOptions {
                cycles,
                seed,
                matrix_passes,
                ops_per_cycle,
                scenario: sc,
                failpoint,
            };

            println!(
                "snapstore-crash: {} cycles, seed={}, matrix_passes={}, ops_per_cycle={}",
                cycles, seed, matrix_passes, ops_per_cycle
            );

            let summary = run_cycles(&opts);

            println!(
                "DONE  cycles={} inv_failures={} fsck_violations={} \
                 matrix_cycles={} matrix_failures={} \
                 elapsed={:.2}s cycles/s={:.1} total_leaked_pages={} \
                 sqlite_ready_cycles={} sqlite_killed_after_ack={} sqlite_post_ready_acks={} \
                 default_killed_cycles={} default_completed_before_kill={} default_unexpected_exits={}",
                summary.total_cycles,
                summary.invariant_failures,
                summary.fsck_violations,
                summary.matrix_cycles,
                summary.matrix_failures,
                summary.elapsed_secs,
                summary.cycles_per_sec,
                summary.total_leaked_pages,
                summary.sqlite_ready_cycles,
                summary.sqlite_killed_after_ack,
                summary.sqlite_post_ready_acks,
                summary.default_killed_cycles,
                summary.default_completed_before_kill,
                summary.default_unexpected_exits,
            );

            let failed =
                summary.invariant_failures + summary.fsck_violations + summary.matrix_failures;
            if failed > 0 {
                std::process::exit(1);
            }
        }

        // ── fsck ─────────────────────────────────────────────────────────────
        Cmd::Fsck {
            store_root,
            meta_db,
            deep,
        } => {
            let report = fsck::fsck(&store_root, &meta_db, deep);
            let json = serde_json::to_string_pretty(&report)
                .unwrap_or_else(|e| format!(r#"{{"error":"{e}"}}"#));
            println!("{json}");
            if !report.ok() {
                std::process::exit(1);
            }
        }

        // ── populate-gc-fixture ──────────────────────────────────────────────
        Cmd::PopulateGcFixture {
            dir,
            seed,
            nodes,
            pruned_subtrees,
        } => {
            let opts = gc_fixture::GcFixtureOpts {
                dir,
                seed,
                nodes,
                pruned_subtrees,
            };
            match gc_fixture::populate_gc_fixture(&opts) {
                Ok(summary) => {
                    println!(
                        "populate-gc-fixture: nodes={} pruned_subtrees={} pinned={} \
                         surviving_refs={} dir={}",
                        summary.nodes_created,
                        summary.subtrees_pruned,
                        summary.refs_pinned,
                        summary.surviving_refs,
                        opts.dir.display(),
                    );
                }
                Err(e) => {
                    eprintln!("populate-gc-fixture failed: {e}");
                    std::process::exit(1);
                }
            }
        }
    }
}

#[cfg(test)]
mod repro_tests {
    use super::*;
    use crate::harness::{repro_command, ReplayExtent, ReproArg, ReproContext};

    #[test]
    fn repro_commands_parse_with_actual_cli() {
        for scenario in [
            child::Scenario::Default,
            child::Scenario::SqliteBatch,
            child::Scenario::FullStack,
        ] {
            for fp in [None, Some("pack-append".to_owned())] {
                let opts = harness::RunOptions {
                    cycles: 3,
                    seed: 77777,
                    ops_per_cycle: 17,
                    scenario,
                    failpoint: fp.clone(),
                    ..harness::RunOptions::default()
                };
                let mut extents = vec![(
                    ReplayExtent::RandomPrefix { failed_cycle: 2 },
                    3,
                    0,
                    None,
                    2,
                    9337540581964477867u64,
                )];
                #[cfg(feature = "failpoints")]
                extents.push((
                    ReplayExtent::MatrixPrefix { failed_pass: 0 },
                    3,
                    1,
                    Some("gc-reap-txn"),
                    3 + harness::FAILPOINTS.len() - 1,
                    8776415451867717860u64,
                ));
                for (extent, expected_cycles, expected_passes, diagnostic, draw, expected_seed) in
                    extents.drain(..)
                {
                    let command = repro_command(
                        &opts,
                        extent,
                        ReproContext {
                            cycle_seed: expected_seed,
                            diagnostic_failpoint: diagnostic.or(fp.as_deref()),
                            inherited_failpoints: None,
                        },
                    );
                    let cli = Cli::try_parse_from(
                        std::iter::once("snapstore-crash".to_owned()).chain(command.run_args),
                    )
                    .unwrap();
                    let Cmd::Run {
                        cycles,
                        seed,
                        matrix_passes,
                        ops_per_cycle,
                        scenario: actual_scenario,
                        failpoint,
                    } = cli.command
                    else {
                        panic!("expected run");
                    };
                    assert_eq!(
                        (cycles, seed, matrix_passes, ops_per_cycle),
                        (expected_cycles, 77777, expected_passes, 17)
                    );
                    assert_eq!(actual_scenario, scenario.as_str());
                    assert_eq!(failpoint, fp);
                    use rand::{Rng, SeedableRng};
                    let mut replay = rand::rngs::StdRng::seed_from_u64(seed);
                    let reached = (0..=draw).map(|_| replay.gen::<u64>()).last().unwrap();
                    assert_eq!(reached, expected_seed);
                    if let Some(args) = command.workload_args {
                        let dir = tempfile::TempDir::new().unwrap();
                        let argv = std::iter::once("snapstore-crash".to_owned()).chain(
                            args.into_iter().map(|a| match a {
                                ReproArg::Literal(s) => s,
                                ReproArg::TempDir => dir.path().to_str().unwrap().to_owned(),
                            }),
                        );
                        let cli = Cli::try_parse_from(argv).unwrap();
                        let Cmd::Child {
                            dir: actual_dir,
                            seed,
                            ops,
                            scenario: actual_scenario,
                            force_gc,
                            until_killed,
                            parent_pid,
                        } = cli.command
                        else {
                            panic!("expected child");
                        };
                        assert_eq!(actual_dir, dir.path());
                        assert_eq!(seed, expected_seed);
                        assert_eq!(ops, 17);
                        assert_eq!(actual_scenario, scenario.as_str());
                        assert_eq!(force_gc, diagnostic.is_some_and(|v| v.starts_with("gc-")));
                        assert!(!until_killed);
                        assert_eq!(parent_pid, None);
                    } else {
                        assert_eq!(scenario, child::Scenario::FullStack);
                    }
                }
            }
        }
    }
}
