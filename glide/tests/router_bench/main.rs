//! The tracked router benchmark: case files in `cases/`, the baseline measured on the unchanged
//! router, and the limits the final router must meet on the real q8 model.

mod bench_runner;
mod case_file;
mod model_run;
mod outcome_shape;
#[path = "../standalone_v3/layout.rs"]
mod layout;

fn name(text: &str) {
    println!("{text}");
}

#[test]
fn the_case_files_hold_at_least_120_well_formed_cases_in_eight_slices() {
    name("the case files hold at least 120 well formed cases in eight slices");
    case_file::check_cases();
}

#[test]
fn the_baseline_was_measured_on_the_unchanged_router() {
    name("the baseline was measured on the unchanged router");
    case_file::check_baseline();
}

#[test]
fn no_router_test_reads_case_data_from_outside_the_repo() {
    name("no router test reads case data from outside the repo");
    case_file::check_no_outside_data();
}

#[test]
fn no_speed_limit_is_set_and_the_layout_rules_hold() {
    name("no speed limit is set and the layout rules hold");
    case_file::check_no_speed_limit();
    layout::check_branch();
}

#[test]
fn the_bench_runs_on_the_real_q8_model_whenever_one_is_found() {
    name("the bench runs on the real q8 model whenever one is found");
    model_run::check_model_found();
}

#[test]
fn the_router_meets_the_overall_slice_and_holdout_limits_on_real_q8() {
    name("the router meets the overall slice and holdout limits on real q8");
    model_run::check_limits();
}

#[test]
fn no_false_positive_guard_case_ends_as_a_change() {
    name("no false positive guard case ends as a change");
    model_run::check_guards();
}

#[test]
fn the_twelve_anchor_phrases_route_with_healthy_margins() {
    name("the twelve anchor phrases route with healthy margins");
    model_run::check_anchors();
}

#[test]
fn the_tier_2_sub_label_is_kept_in_the_route_outcome() {
    name("the tier 2 sub label is kept in the route outcome");
    outcome_shape::check_sub_label();
}

/// Not a check: measures the unchanged router and writes `baseline.json`. Runs only with
/// `LEKO_ROUTER_BENCH_WRITE_BASELINE=1`.
#[test]
fn write_the_baseline_when_asked() {
    model_run::write_baseline_when_asked();
}
