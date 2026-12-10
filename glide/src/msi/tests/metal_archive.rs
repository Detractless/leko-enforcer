//! The Metal shader archive (`metal/context.rs`): its name follows the shader source and a bad
//! file is rebuilt (contract AC-004).

use crate::msi::metal::context::{archive_path_for, fnv1a64, keyed_archive_path, shader_hash, ArchiveState, MetalContext};

/// Contract AC-004 with DATA-1 to DATA-3: the archive name follows the shader source, and a
/// missing, empty, corrupt or truncated archive is rebuilt through a temp file and then loads.
#[test]
fn archive_is_keyed_by_shader_and_survives_corrupt_file() {
    assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
    let dir = tempfile::tempdir().expect("temp dir");
    let weights = dir.path().join("glide-test.glidem");
    let path = archive_path_for(&weights);
    let name = path.file_name().and_then(|n| n.to_str()).expect("archive name");
    assert_eq!(name, format!("glide-test.{:016x}.metallib_archive", shader_hash()));
    let changed = keyed_archive_path(&weights, fnv1a64(b"a changed shader"));
    assert_ne!(path, changed, "a changed shader must get a new archive name");
    let open = || match MetalContext::new(&path) {
        Ok(ctx) => Some(ctx.archive_state),
        Err(e) if e.to_string().contains("no Metal GPU device") => {
            eprintln!("archive: SKIP, Metal unavailable: {e}");
            None
        }
        Err(e) => panic!("Metal context failed: {e}"),
    };
    let Some(first) = open() else { return };
    assert_eq!(first, ArchiveState::Built, "a missing archive is compiled and written");
    assert_eq!(open(), Some(ArchiveState::Loaded), "the next start loads it");
    let good = std::fs::read(&path).expect("archive bytes");
    let bad: [(&str, &[u8]); 3] = [("empty", b""), ("corrupt", b"not a metal archive"), ("truncated", &good[..good.len() / 2])];
    for (what, bytes) in bad {
        std::fs::write(&path, bytes).expect("write bad archive");
        assert_eq!(open(), Some(ArchiveState::Built), "{what} archive: start-up continues and rebuilds it");
        assert_eq!(open(), Some(ArchiveState::Loaded), "{what} archive: the rebuilt one loads");
    }
    let left: Vec<_> = std::fs::read_dir(dir.path()).expect("dir").map(|e| e.expect("entry").file_name()).collect();
    assert_eq!(left.len(), 1, "only the archive is left, no temp files: {left:?}");
}
