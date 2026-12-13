//! flywheel-catalog-and-wording: overlapping saves of `app-catalog.json` never collide.

use std::sync::{Arc, Barrier};

use leko_voice::app_catalog::scan_cache::{self, CacheFile, Loaded, FILE_NAME, VERSION};

use crate::fixtures::{bundle, catalog, root};

/// AC-003: "eight overlapping saves all land with no error and no temp file left"
#[test]
fn eight_overlapping_saves_all_land_with_no_error_and_no_temp_file_left() {
    let dir = tempfile::tempdir().unwrap();
    let apps = dir.path().join("Applications");
    std::fs::create_dir_all(&apps).unwrap();
    bundle(&apps, "Alpha", "t.alpha", None);
    let cache_path = dir.path().join("support").join(FILE_NAME);
    let barrier = Arc::new(Barrier::new(8));
    let workers: Vec<_> = (0..8)
        .map(|_| {
            let (path, barrier) = (cache_path.clone(), Arc::clone(&barrier));
            std::thread::spawn(move || {
                barrier.wait();
                let file = CacheFile { version: VERSION, apps: Vec::new(), folders: scan_cache::stamps(&[path.clone()]) };
                (0..20).map(|_| scan_cache::save(&path, &file)).filter(|r| r.is_err()).count()
            })
        })
        .collect();
    let failed: usize = workers.into_iter().map(|w| w.join().unwrap()).sum();
    assert_eq!(failed, 0, "every save must succeed");
    // The same race through the catalog's own refresh.
    let found = catalog(vec![root(&apps, 3)], vec![], Some(cache_path.clone()));
    let refreshers: Vec<_> = (0..8)
        .map(|_| {
            let found = found.clone();
            std::thread::spawn(move || found.refresh())
        })
        .collect();
    refreshers.into_iter().for_each(|r| r.join().unwrap());
    assert!(matches!(scan_cache::load(&cache_path), Loaded::Current(_)), "the saved file reads back whole");
    let left: Vec<_> = std::fs::read_dir(cache_path.parent().unwrap())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    assert!(left.is_empty(), "temp files left: {left:?}");
    println!("eight overlapping saves all land with no error and no temp file left: ok");
}
