//! A torn last line in the queue is skipped and reported once, the rest of the queue is kept,
//! and the file is never rewritten.

use std::io::Write;

use leko_voice::teacher::flywheel::queue_file::{queue_path, read_lines, rows, torn_reports};
use leko_voice::teacher::flywheel::{enqueue, grader};
use leko_voice::teacher::live_state::counter_file::snapshot;

use crate::harness::{Lab, UNSUPPORTED};

pub fn torn_last_line_is_skipped_and_the_rest_of_the_queue_is_kept() {
    let lab = Lab::new();
    let path = queue_path(lab.dir());
    enqueue(lab.dir(), "failed", "timeout", UNSUPPORTED, 1, &[]);
    enqueue(lab.dir(), "failed", "timeout", "what is the capital of Spain", 2, &[]);
    let good = std::fs::read(&path).unwrap();
    // A crash left half a row with no newline.
    std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(b"{\"v\":1,\"kind\":\"failed\",\"utte").unwrap();
    let torn = std::fs::read(&path).unwrap();

    let before = torn_reports();
    assert_eq!(rows(&path).len(), 2, "the good rows read");
    assert_eq!(torn_reports(), before + 1, "the torn line is reported once");
    assert_eq!(rows(&path).len(), 2);
    assert_eq!(torn_reports(), before + 1, "and not again");
    assert_eq!(std::fs::read(&path).unwrap(), torn, "reading never rewrites the file");
    assert!(std::fs::read(&path).unwrap().starts_with(&good), "the earlier bytes are unchanged");

    // The next row is added on its own line, after the torn one.
    enqueue(lab.dir(), "failed", "timeout", "what is the capital of Italy", 3, &[]);
    let after = std::fs::read(&path).unwrap();
    assert!(after.starts_with(&torn), "the torn bytes stay where they were");
    assert_eq!(rows(&path).len(), 3, "the new row reads");
    let lines = read_lines(&path);
    assert_eq!(lines.len(), 4);
    assert!(lines[2].row.is_none() && lines[3].row.is_some());
    assert_eq!(torn_reports(), before + 1, "the same torn line is not reported again");

    // The grader works every good row and skips the torn one.
    lab.reply(&serde_json::json!({"kind": "answer", "text": "It's {local_time}.", "confidence": 0.9}));
    grader::drain(lab.dir());
    assert_eq!(lab.calls(), 3, "three good rows graded, the torn one skipped");
    assert_eq!(snapshot(lab.dir()).queue_done, 4, "the queue is worked to its end");
    assert_eq!(std::fs::read(&path).unwrap(), after, "the queue file was not rewritten");
}
