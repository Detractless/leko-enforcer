use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use leko_glide::scoring::Scorer;
use leko_glide::ChoiceRequest;
use leko_voice::workers::GlideWorker;

#[test]
fn ptt_start_prespawns_glide_and_idle_unloads_with_prewarm() {
    let tmp = tempfile::tempdir().unwrap();
    let mock_glide = tmp.path().join("mock-glide.sh");
    fs::write(
        &mock_glide,
        "#!/bin/sh\nwhile IFS= read -r line; do\n  echo '{\"predicted\":\"change_state\",\"probabilities\":{\"change_state\":0.9,\"inspect_state\":0.1},\"margin\":0.8,\"latency_ms\":1.0}'\ndone\n",
    )
    .unwrap();
    fs::set_permissions(&mock_glide, fs::Permissions::from_mode(0o755)).unwrap();

    let warm = tmp.path().join("model_fp16.onnx");
    fs::write(&warm, vec![3u8; 2 * 1024 * 1024]).unwrap();

    let worker = GlideWorker::new(mock_glide, "cpu".into(), Some(warm), Duration::from_millis(200));
    assert!(worker.warm_count() >= 1);
    assert!(!worker.is_running());

    worker.prespawn_on_ptt_start();
    std::thread::sleep(Duration::from_millis(120));
    assert!(worker.is_running());

    let res = worker
        .score_choice(&ChoiceRequest {
            state: "block youtube".into(),
            instructions: "Intent?".into(),
            options: vec![
                ("change_state".into(), "Change".into()),
                ("inspect_state".into(), "Inspect".into()),
            ],
        })
        .unwrap();
    assert_eq!(res.predicted, "change_state");

    worker.stop();
    assert!(!worker.is_running());
    assert!(worker.exit_count() >= 1);
    assert!(worker.warm_count() >= 2);
}
