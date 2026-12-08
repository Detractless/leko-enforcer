//! Contract glide-speed-wave1a: the saved measurement reports of wave 1a, numbers only. The Mac
//! report holds the same-Mac A/B runs (AC-011); the x86 report holds one green GitHub run (AC-010).

use std::path::Path;

use serde_json::Value;

use crate::website_speed::{WebsiteMode, DEFAULT_WEBSITE_MODE};

/// The text and JSON of a report in glide/tests/data; it must hold no private path or token.
fn saved_report(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("saved report {name}: {e}"));
    for private in ["/Users/", "/home/", "C:\\", "@", "hf_", "ghp_", ".glidem", ".safetensors"] {
        assert!(!text.contains(private), "{name} holds {private}");
    }
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name} is not JSON: {e}"))
}

/// A finite number at or above 0.
fn num(v: &Value, what: &str) -> f64 {
    let x = v.as_f64().unwrap_or_else(|| panic!("{what} is not a number: {v}"));
    assert!(x.is_finite() && x >= 0.0, "{what} is {x}");
    x
}

/// 12 of 12 pages, the 0.001 limit, a largest difference within it, and a pass.
fn assert_pages_match(p: &Value, what: &str) {
    assert_eq!(p["pages"], 12, "{what} pages");
    assert_eq!(p["verdicts_matched"], 12, "{what} verdicts");
    assert_eq!(p["limit"].as_f64(), Some(0.001), "{what} limit");
    let diff = num(&p["max_abs_diff"], "max_abs_diff");
    assert!(diff <= 0.001, "{what} differs from the Mac M4 reference by {diff}");
    assert_eq!(p["pass"], true, "{what} pass");
}

/// AC-011: on one Mac with 8 alternating rounds each, the portable CPU attention on 1x264 takes at
/// most 0.60 of the scalar ops time, the 12 pages match the M4 reference within 0.001, and batched
/// website_mode is the default only when it took at most 0.97 of sequential on Metal and on CPU.
#[test]
fn recorded_mac_wave1a_run_meets_speed_and_parity_targets() {
    let r = saved_report("speed_wave1a_mac_report.json");
    assert_eq!(r["contract"], "glide-speed-wave1a");

    let ops = &r["cpu_attention_ops"];
    assert_eq!(ops["rounds"], 8, "attention rounds");
    assert_eq!(ops["shape"], "long", "the 1x264 shape");
    assert_eq!(ops["portable"]["ops"], "portable", "the fast run used the portable ops");
    assert_eq!(ops["scalar"]["ops"], "scalar", "the base run used LEKO_GLIDE_OPS=scalar");
    let fast = num(&ops["portable"]["attention_median_ms"], "portable attention");
    let slow = num(&ops["scalar"]["attention_median_ms"], "scalar attention");
    assert!(fast > 0.0 && slow > 0.0, "attention medians must be measured");
    assert!(fast / slow <= 0.60, "portable attention {fast} ms is not at most 0.60 of scalar {slow} ms");
    assert!((num(&ops["ratio"], "attention ratio") - fast / slow).abs() < 1e-3, "recorded ratio");

    let parity = &r["cpu_parity"];
    assert_eq!(parity["ops"], "portable", "parity ran on the portable ops");
    assert_pages_match(parity, "Mac cpu parity");

    let web = &r["website_mode"];
    assert_eq!(web["rounds"], 8, "website_mode rounds");
    assert_eq!(web["pages"], 12, "website_mode pages");
    let mut batched_wins = true;
    for ep in ["metal", "cpu"] {
        let m = &web[ep];
        let sequential = num(&m["sequential_median_ms"], "sequential median");
        let batched = num(&m["batched_median_ms"], "batched median");
        assert!(sequential > 0.0 && batched > 0.0, "{ep} website_mode medians must be measured");
        assert_eq!(m["verdicts_matched"], 12, "{ep} batched and sequential verdicts");
        assert!((num(&m["ratio"], "website ratio") - batched / sequential).abs() < 1e-3, "{ep} recorded ratio");
        batched_wins &= batched / sequential <= 0.97;
    }
    let measured = if batched_wins { WebsiteMode::Batched } else { WebsiteMode::Sequential };
    assert_eq!(web["default"], measured.name(), "the recorded default does not follow the 0.97 rule");
    assert_eq!(DEFAULT_WEBSITE_MODE, measured, "the code default differs from the measured choice");
}

/// AC-010: one green GitHub run, saved next to Pass 1 run 47988037698, shows on Linux and Windows
/// the avx2_fma ops, 12 of 12 pages within 0.001 with the SIMD and the scalar ops, pages12
/// attention and total ratios within 0.40 and 0.85 of the same job's scalar-ops bench, and the
/// gemm, attention and other split for every shape in both modes.
#[test]
fn recorded_x86_wave1a_run_meets_parity_and_ratio_targets() {
    let r = saved_report("x86_speed_wave1a_ci_report.json");
    assert_eq!(r["contract"], "glide-speed-wave1a");
    assert_eq!(r["conclusion"], "success", "the saved run must be green");
    let sha = r["head_sha"].as_str().expect("head_sha");
    assert!(sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit()), "head_sha {sha}");
    assert_eq!(r["pass1_run_id"], 47988037698_u64, "saved next to the Pass 1 run");
    assert!(r["run_id"].as_u64().is_some_and(|id| id > 47988037698), "a run after Pass 1");

    for os in ["linux", "windows"] {
        let sys = &r[os];
        assert_eq!(sys["job_conclusion"], "success", "{os} job");
        assert_eq!(sys["ops_test_line_found"], true, "{os} ran the AVX2 + FMA ops unit test");
        for (part, ops) in [("parity_simd_ops", "avx2_fma"), ("parity_scalar_ops", "scalar")] {
            let p = &sys[part];
            assert_eq!(p["cpu"]["ops"], ops, "{os} {part} ops");
            assert_eq!(p["cpu"]["os"], os, "{os} {part} system");
            assert_pages_match(p, &format!("{os} {part}"));
        }
        let (simd, scalar) = (&sys["bench_simd_ops"], &sys["bench_scalar_ops"]);
        assert_eq!(simd["cpu"]["ops"], "avx2_fma", "{os} SIMD bench ops");
        assert_eq!(scalar["cpu"]["ops"], "scalar", "{os} scalar bench ops");
        assert_eq!(simd["threads"], scalar["threads"], "{os} both benches at the same threads");
        assert_eq!(simd["runs"], scalar["runs"], "{os} both benches at the same runs");
        for b in [simd, scalar] {
            for shape in ["short", "long", "batch8", "pages12"] {
                for stage in ["median_ms", "gemm_median_ms", "attention_median_ms", "other_median_ms"] {
                    assert!(num(&b["shapes"][shape][stage], stage) > 0.0, "{os} {shape} {stage}");
                }
            }
        }
        for (stage, key, max) in [("attention", "attention_median_ms", 0.40), ("total", "median_ms", 0.85)] {
            let (new, base) = (num(&simd["shapes"]["pages12"][key], key), num(&scalar["shapes"]["pages12"][key], key));
            assert!(new / base <= max, "{os} pages12 {stage} ratio {} is over {max}", new / base);
            let line = sys["compare"].as_array().and_then(|c| c.iter().find(|l| l["stage"] == stage)).expect("compare line");
            assert_eq!((line["shape"].as_str(), line["pass"].as_bool()), (Some("pages12"), Some(true)), "{os} {stage}");
            assert_eq!(line["max_ratio"].as_f64(), Some(max), "{os} {stage} limit");
        }
    }
}
