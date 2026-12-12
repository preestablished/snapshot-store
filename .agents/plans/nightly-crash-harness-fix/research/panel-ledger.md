# Panel completion ledger

All calls used the planning-local skill helper research/panel.py with --timeout 1800 from the start. Long calls yielded a background session and were polled; no host timeout cut off the model timeout/auth checks. Each session was fresh. Successful response text was read end to end; transport success alone was insufficient. Source remained ad82117; source hashes rechecked. Input bytes and hashes are preserved in each invocation directory.

| Phase | Seat | Requested model | Returned model metadata | Contract result | Seconds |
|---|---|---|---|---|---:|
| proposal | opus | opus | claude-opus-5-5 | usable | 370.64 |
| proposal | sol | gpt-6.1-sol | not reported | usable | 169.75 |
| proposal | grok | grok-4.7 | grok-4.7 | UNUSABLE; corrected retry below | 652.04 |
| proposal retry | grok | grok-4.7 | grok-4.7 | usable | 743.88 |
| refinement | opus | opus | claude-opus-5-5 | usable | 161.67 |
| refinement | sol | gpt-6.1-sol | not reported | usable | 124.35 |
| refinement | grok | grok-4.7 | grok-4.7 | usable | 782.07 |
| focused follow-up | opus | opus | claude-opus-5-5 | usable | 122.42 |
| focused follow-up | sol | gpt-6.1-sol | not reported | usable | 59.97 |
| focused follow-up | grok | grok-4.7 | grok-4.7 | usable | 833.69 |

## Routing and recovery

Doctor initially found Opus/Sol ready and the old Cursor flags incompatible with this host's Grok CLI. The operator explicitly requested Grok via grok. The local helper adaptation uses grok/whoami and its current headless flags, while keeping process-group cleanup, explicit models, authentication checks and timeout behavior. Original helper hash: panel-original.sha256. No installed skill, login, API route or configuration was changed.

Requested Grok model changed from the helper's unavailable grok-4.7-high slug to the catalog-verified same-family grok-4.7. Models reported cursor.com subscription login. Opus auth was claude.ai and Codex auth ChatGPT. API-key/provider overrides were removed from child environments. These verify login routes, not billing guarantees. Sol's CLI did not report a serving-model identity; requested slug alone is not independent identity verification. Opus reported claude-opus-5-5; Grok reported grok-4.7.

Grok's initial proposal tried to execute the lead's workflow and created an external plan instead of returning a design. It is rejected as unusable, despite exit 0. Its stray external plan was removed. One corrected proposal retry in a new directory added seat-only instructions, no-plan and deny-all permissions; it returned a complete proposal without tool events. See proposals/contract-retry.md. Cursor-managed inference warned that its own system instructions take precedence; we did not change endpoints, logins or billing to alter that. All usable Grok outputs were inspected for contract compliance. No native replacement or quota exhaustion occurred.

Packet sizes: proposal 70024 bytes; initial refinement 96032; focused follow-up 93211. All fit the 96 KiB helper limit. No packet split was needed. One proposal retry, no refinement/follow-up retries, one bounded focused follow-up. Models shared exactly the same packet per phase; corrected source cost facts did not alter criteria or policy. Convergence and actual design differences are in decision.md.

## Findings and final snapshot

All findings have evidence-backed dispositions in refinement/dispositions.md. Initial reviews led to the one focused follow-up, whose SHA-256 is b395aca121cb1b4b76cf545ce80bb5ae8d690296d9cc6243e0e9cf9e0b6e1e6d. Sol reported no remaining material findings. Opus's three execution details and Grok's failure-sum concern were resolved locally with exact interfaces/tests/gates, not another panel loop. Final numbered-file hashes and local differences from that reviewed packet are in refinement/final-snapshot.json. The final text is not falsely claimed to have been resubmitted after these local dispositions.

No implementation or modified-code test is claimed. Actual baseline experiments are in experiments.md; the required private red test remains package 01's first execution gate. Fable/Astra reviews and fold, then implementation/review-gauntlet, remain subsequent sessions.


## Independent-review fold confirmation (subsequent session)

The Fable/Astra fold is complete: 24 source-verified dispositions, unchanged original reviews. Six fresh CLI responses completed in two bounded slices, timeout1800, background execution and polling. Opus/Sol raw verdicts Ready; Grok raw verdicts Blocked preserved, with confirmed findings source-verified and resolved locally. No retries, exhaustion, native replacements or tool events. Final plan Ready; plan-reviews/confirmation.md and local confirmation-final-snapshot.json record reviewed packet hashes, final hashes and post-review differences. This supersedes the historical future-work note; no implementation was performed.
