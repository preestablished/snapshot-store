# Outcome traceability

This checklist records acceptance, not task tracking; no beans mutation is authorized.

| Request | Required work location | Observable acceptance |
|---|---|---|
| A: no-crash regression | 01-batch-oracle.md | New private test fails with 256/257 on unchanged baseline verifier, then passes after the fix |
| A: timestamp scope | 01-batch-oracle.md | Superseded/empty timestamp groups pass; nonempty groups match marker and fixed membership |
| A: root decision | 01-batch-oracle.md | Explicit immutable root plus exactly 256 mutable leaves; existing 257-row store remains fsck-clean |
| A: negative torn control | 01-batch-oracle.md | Marker-only, timestamp-only and whole-row subset corruption all fail the same recovery verifier |
| B: every hint | 03-reproduction-commands.md | Ordinary, matrix, explicit-failpoint and full-stack command unit tests contain the correct scenario and invocation parameters |
| C: timer start | 02-child-lifecycle.md | SQLite readiness after checked setup; bounded parent wait and seeded delay unchanged |
| C: scenario policy | 02-child-lifecycle.md | Default/failpoint/full-stack policies explicit; intentional pre-ready failpoint exits remain usable |
| C: real crash coverage | 02-child-lifecycle.md | Real executable, newline-valid acknowledgments, ordered events, SIGKILL status, direct >=2-ack progress, parent-death and timeout/exit controls |
| C: cost | 05-execution-handoff.md | Warm PR and small nightly timings recorded; estimates scale real 15-case matrix to 750 nightly cases |
| D: deterministic retry | 04-deterministic-gc-retry.md | GcHooks-driven stale location gives real ENOENT retry plus exact expected bytes and local probe evidence |
| D: retained asserts | 04-deterministic-gc-retry.md | Both existing positive assertions retain their messages with helper_delta>=local_probes>=1; actual 1000-case branch must execute once |
| D: negative proof | 04-deterministic-gc-retry.md | Hook-disabled exact test sees zero; existing UnlinkBeforeRepoint sabotage still detects failure |
| No production behavior | All packages | Only new pagestore test seam feature-gated; no meta/store/server production behavior change, no schema migration |
| Exact gates | 05-execution-handoff.md | CI workspace/failpoints/gc-test-hooks commands and small nightly commands pass with external target |
| Handoff and review | 00-overview.md, 05-execution-handoff.md | Panel ledger, selected design, risks, rollback; completed Fable/Astra fold and focused confirmation, future implementation/gauntlet, exact publication boundary and 13-file allowlist |
