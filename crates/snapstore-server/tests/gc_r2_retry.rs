//! Isolated counter control: exactly one test, with no concurrent reader.
#[allow(dead_code)]
mod gc_model;

#[test]
fn r2_retry_hook_disabled_has_zero_retries() {
    let disabled = gc_model::exercise_r2_retry(false).expect("disabled R2 fixture failed");
    assert_eq!(disabled.gc_cycles, 1);
    assert!(disabled.old_packs >= 1);
    assert_eq!(disabled.relevant_hooks, 2 * disabled.old_packs as u64);
    assert_eq!(disabled.ordinary_reads, disabled.old_packs as u64 + 1);
    assert_eq!(disabled.local_probes, 0);
    assert_eq!(disabled.retry_delta, 0);
    eprintln!("disabled_retry_delta={}", disabled.retry_delta);

    let enabled = gc_model::exercise_r2_retry(true).expect("enabled R2 fixture failed");
    assert_eq!(enabled.gc_cycles, 1);
    assert_eq!(enabled.relevant_hooks, 2 * enabled.old_packs as u64);
    assert_eq!(enabled.ordinary_reads, enabled.old_packs as u64 + 1);
    assert_eq!(enabled.local_probes, enabled.old_packs as u64);
    assert!(enabled.local_probes >= 1);
    assert_eq!(enabled.retry_delta, enabled.local_probes);
    eprintln!(
        "enabled_retry_delta={} local_probes={}",
        enabled.retry_delta, enabled.local_probes
    );
}
