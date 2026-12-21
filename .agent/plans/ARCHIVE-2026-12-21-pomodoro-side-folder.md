# Plan records recovered from the Pomodoro restart seal and adapters side folder (2026-12-21)

Copied word for word from the unsaved notes in `leko-enforcer-f5`. History only.

### core/src/domain/seal_eval/restart.rs
**Purpose:** Restart Seal check: opens only after a real reboot that follows the stored unlock request.
**Split justification:** This file has its own single job, separate from the others: Restart Seal check: opens only after a real reboot that follows the stored unlock request.
**Feature:** pomodoro-restart-seal-and-adapters
**Existing code checked:** `rg -n RestartSeal core/src` finds nothing; countdown.rs owns countdown waits only.
**Failure paths:** An unknown boot on either side, no request, the same boot, or uptime over 24 hours stays sealed.
**Criterion:** AC-002: A restart seal allows a weakening only after a reboot that follows the request.

### core/tests/proof_checks/restart.rs
**Purpose:** Tests for the Restart Seal proof and the boot id.
**Split justification:** This file has its own single job, separate from the others: Tests for the Restart Seal proof and the boot id.
**Feature:** pomodoro-restart-seal-and-adapters
**Existing code checked:** `find core/tests/proof_checks` shows no restart tests; passes.rs merged into delays.rs to make room.
**Failure paths:** Hand built ProofNow values only; one read of the real boot id.
**Criterion:** AC-002: A restart seal allows a weakening only after a reboot that follows the request.

### core/tests/pomodoro_schedule.rs
**Purpose:** Tests for Pomodoro phases, midnight crossing and the enforcer decision.
**Split justification:** This file has its own single job, separate from the others: Tests for Pomodoro phases, midnight crossing and the enforcer decision.
**Feature:** pomodoro-restart-seal-and-adapters
**Existing code checked:** `rg -n Pomodoro core` finds only the vocabulary ban; native_behaviour_vectors.rs merged into native_schedule.rs to make room.
**Failure paths:** Injected moments only.
**Criterion:** AC-006: PomodoroSchedule alternates work and break for N work blocks, then is finished.

### cli/tests/proof_flows/restart_seal.rs
**Purpose:** CLI tests for saving, showing and unlocking a restart seal.
**Split justification:** This file has its own single job, separate from the others: CLI tests for saving, showing and unlocking a restart seal.
**Feature:** pomodoro-restart-seal-and-adapters
**Existing code checked:** `rg -n restart cli/tests` finds nothing.
**Failure paths:** Temp stores and scripted boots only.
**Criterion:** AC-001: A rule with a restart seal saves, loads and shows as Restart Seal.

### cli/tests/proof_flows/pomodoro.rs
**Purpose:** CLI tests for Pomodoro limits, start-pomodoro and the check-status phase line.
**Split justification:** This file has its own single job, separate from the others: CLI tests for Pomodoro limits, start-pomodoro and the check-status phase line.
**Feature:** pomodoro-restart-seal-and-adapters
**Existing code checked:** `rg -n pomodoro cli/tests` finds nothing.
**Failure paths:** Temp stores and fixed clocks only.
**Criterion:** AC-007: create-rule checks Pomodoro limits and old rules files still load.

### voice_rs/src/seal_gate/pomodoro_start.rs
**Purpose:** Maeve's "start pomodoro for RULE": starts a session or says it is already running.
**Split justification:** This file has its own single job, separate from the others: Maeve's "start pomodoro for RULE": starts a session or says it is already running.
**Feature:** pomodoro-restart-seal-and-adapters
**Existing code checked:** `rg -n pomodoro voice_rs` finds nothing.
**Failure paths:** A rule with no Pomodoro schedule or a running session changes nothing.
**Criterion:** AC-011: Maeve starts a Pomodoro and reports one already running.

### voice_rs/tests/pomodoro_restart_voice/main.rs
**Purpose:** Voice tests for the restart unlock and starting a Pomodoro.
**Split justification:** This file has its own single job, separate from the others: Voice tests for the restart unlock and starting a Pomodoro.
**Feature:** pomodoro-restart-seal-and-adapters
**Existing code checked:** `rg -n restart voice_rs/tests` finds nothing.
**Failure paths:** Temp rules files and fixed clocks only.
**Criterion:** AC-005: Maeve starts a restart unlock and turns off only after a new boot.

### daemon/src/site_routes/mod.rs
**Purpose:** Pure Rust route reader for YouTube, Reddit and X URLs.
**Split justification:** This file has its own single job, separate from the others: Pure Rust route reader for YouTube, Reddit and X URLs.
**Feature:** pomodoro-restart-seal-and-adapters
**Existing code checked:** `rg -n youtube daemon/src` finds nothing; site logic lives only in the extension.
**Failure paths:** An unparsable URL or another site gives no route.
**Criterion:** AC-012: A pure Rust route reader names the route of a URL.

### daemon/src/site_routes/section_match.rs
**Purpose:** Matches site entries with a path against a page route, across hosts of one site.
**Split justification:** This file has its own single job, separate from the others: Matches site entries with a path against a page route, across hosts of one site.
**Feature:** pomodoro-restart-seal-and-adapters
**Existing code checked:** `rg -n display_site daemon/src` shows paths are cut to the domain today.
**Failure paths:** A path entry for an unknown site matches by host and path prefix only.
**Criterion:** AC-013: A site entry with a path blocks only that section.

### daemon/tests/site_sections/main.rs
**Purpose:** Test harness for site routes, section blocks, Pomodoro policy and Facts Blob goldens.
**Split justification:** This file has its own single job, separate from the others: Test harness for site routes, section blocks, Pomodoro policy and Facts Blob goldens.
**Feature:** pomodoro-restart-seal-and-adapters
**Existing code checked:** `find daemon/tests` shows no site tests.
**Failure paths:** Temp rules files and a mock GLiDE only.
**Criterion:** AC-012: A pure Rust route reader names the route of a URL.

### daemon/tests/site_sections/routes.rs
**Purpose:** Route reader tests.
**Split justification:** This file has its own single job, separate from the others: Route reader tests.
**Feature:** pomodoro-restart-seal-and-adapters
**Existing code checked:** `rg -n site_routes daemon/tests` finds nothing.
**Failure paths:** Pure function checks only.
**Criterion:** AC-012: A pure Rust route reader names the route of a URL.

### daemon/tests/site_sections/sections.rs
**Purpose:** Section block tests through policy and evaluate.
**Split justification:** This file has its own single job, separate from the others: Section block tests through policy and evaluate.
**Feature:** pomodoro-restart-seal-and-adapters
**Existing code checked:** `rg -n shorts daemon/tests` finds nothing.
**Failure paths:** Temp rules files and a mock GLiDE only.
**Criterion:** AC-013: A site entry with a path blocks only that section.

### daemon/tests/site_sections/pomodoro_policy.rs
**Purpose:** Daemon policy and cache key tests across Pomodoro work and break.
**Split justification:** This file has its own single job, separate from the others: Daemon policy and cache key tests across Pomodoro work and break.
**Feature:** pomodoro-restart-seal-and-adapters
**Existing code checked:** `rg -n Pomodoro daemon` finds nothing.
**Failure paths:** Temp rules files only.
**Criterion:** AC-010: The daemon follows the Pomodoro phases.

### daemon/tests/site_sections/facts_golden.rs
**Purpose:** Facts Blob and GLiDE input byte-identity against goldens recorded from main.
**Split justification:** This file has its own single job, separate from the others: Facts Blob and GLiDE input byte-identity against goldens recorded from main.
**Feature:** pomodoro-restart-seal-and-adapters
**Existing code checked:** daemon/tests/wave2/page_facts.rs checks node goldens, not site fixtures.
**Failure paths:** Golden data file only.
**Criterion:** AC-014: The Facts Blob line and the GLiDE input stay byte-identical.

## Feature index entries

```json
{
  "pomodoro-restart-seal-and-adapters": [
    "core/src/domain/seal_eval/restart.rs",
    "core/tests/proof_checks/restart.rs",
    "core/tests/pomodoro_schedule.rs",
    "cli/tests/proof_flows/restart_seal.rs",
    "cli/tests/proof_flows/pomodoro.rs",
    "voice_rs/src/seal_gate/pomodoro_start.rs",
    "voice_rs/tests/pomodoro_restart_voice/main.rs",
    "daemon/src/site_routes/mod.rs",
    "daemon/src/site_routes/section_match.rs",
    "daemon/tests/site_sections/main.rs",
    "daemon/tests/site_sections/routes.rs",
    "daemon/tests/site_sections/sections.rs",
    "daemon/tests/site_sections/pomodoro_policy.rs",
    "daemon/tests/site_sections/facts_golden.rs"
  ]
}
```
