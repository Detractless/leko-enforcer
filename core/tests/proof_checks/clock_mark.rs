use leko_core::domain::seal_eval::{advance_clock_mark, clock_ok, countdown_ready, start_unseal, StartOutcome};
use leko_core::io::clock_mark::system_proof_now;
use leko_core::models::Seal;
use leko_core::store::proof_state::ProofState;

use crate::{proof_now, sealed};

#[test]
fn a_wall_clock_jump_forward_or_back_never_shortens_a_wait() {
    let rule = sealed(Seal::CountdownSeal { wait_seconds: 3_600, unseal_requested_at: None });
    let mut state = ProofState::default();
    let start = proof_now("2026-03-02T10:00:00Z", 100, "boot-a");
    assert_eq!(start_unseal(&mut state, &rule.id, &rule.seal, &start), StartOutcome::Started);

    let jumped_ahead = proof_now("2026-03-03T10:00:00Z", 160, "boot-a");
    assert!(!countdown_ready(&rule.id, &rule.seal, &state, &jumped_ahead), "a day ahead on the wall clock is one minute of uptime");
    let real_due = proof_now("2026-03-02T11:00:00Z", 3_700, "boot-a");
    assert!(countdown_ready(&rule.id, &rule.seal, &state, &real_due));

    advance_clock_mark(&mut state, &jumped_ahead);
    let set_back = proof_now("2026-03-02T11:00:00Z", 3_700, "boot-a");
    assert!(!clock_ok(&state, &set_back), "the wall clock is far behind the mark");
    assert!(!countdown_ready(&rule.id, &rule.seal, &state, &set_back), "a clock behind the mark refuses every unlock");
    assert_eq!(start_unseal(&mut state, "rule-2", &rule.seal, &set_back), StartOutcome::ClockBehind);

    let mut fresh = ProofState::default();
    advance_clock_mark(&mut fresh, &start);
    assert!(clock_ok(&fresh, &proof_now("2026-03-02T09:58:01Z", 200, "boot-a")), "under 2 minutes of drift is fine");
    assert!(!clock_ok(&fresh, &proof_now("2026-03-02T09:57:59Z", 200, "boot-a")));
    advance_clock_mark(&mut fresh, &proof_now("2026-03-02T09:00:00Z", 200, "boot-a"));
    assert_eq!(fresh.clock_mark.as_deref(), Some("2026-03-02T10:00:00+00:00"), "the mark never moves back");

    let mut rebooted = ProofState::default();
    start_unseal(&mut rebooted, &rule.id, &rule.seal, &start);
    let early_after_reboot = proof_now("2026-03-02T10:30:00Z", 30, "boot-b");
    assert!(!countdown_ready(&rule.id, &rule.seal, &rebooted, &early_after_reboot));
    let due_after_reboot = proof_now("2026-03-02T11:00:01Z", 40, "boot-b");
    assert!(countdown_ready(&rule.id, &rule.seal, &rebooted, &due_after_reboot), "after a reboot the wall clock counts");

    let real = system_proof_now();
    assert!(real.uptime_ms > 0, "the uptime clock reads");
    assert!(!real.boot.is_empty());
}
