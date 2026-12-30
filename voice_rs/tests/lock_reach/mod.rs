//! Which packages of `Cargo.lock` the programs other than the canvas window can reach.
//!
//! The canvas window is the one program that was approved to bring a WebView. The lock file is one
//! list for the whole workspace, so its packages show up there too. The older checks ask whether
//! the voice program, the pill or the blocker gained a package, and this answers just that.

use std::collections::{BTreeMap, BTreeSet};

const CANVAS: &str = "leko-canvas";

/// Optional parts of packages the pill already had. Only the canvas window switches them on, but
/// the lock file lists them for everyone. `cargo tree -p leko-pill` shows neither one.
const SWITCHED_ON_BY_CANVAS: [&str; 2] = ["futures-macro 0.3.34", "objc2-exception-helper 0.1.1"];

struct Package {
    id: String,
    name: String,
    ours: bool,
    needs: Vec<String>,
}

fn quoted(line: &str) -> &str {
    line.split('"').nth(1).unwrap_or("")
}

fn packages(lock: &str) -> Vec<Package> {
    lock.split("[[package]]").skip(1).map(|part| {
        let field = |key: &str| part.lines().find(|l| l.starts_with(key)).map(quoted);
        let name = field("name = ").expect("a package has a name").to_string();
        let version = field("version = ").expect("a package has a version");
        let needs = part.lines().filter(|l| l.starts_with(" \"")).map(|l| quoted(l).to_string()).collect();
        Package { id: format!("{name} {version}"), name, ours: field("source = ").is_none(), needs }
    }).collect()
}

/// "name version" of every package our own programs reach, leaving out the canvas window.
fn reached(lock: &str) -> BTreeSet<String> {
    let all = packages(lock);
    let mut by_name: BTreeMap<&str, Vec<&Package>> = BTreeMap::new();
    for package in &all {
        by_name.entry(&package.name).or_default().push(package);
    }
    let mut waiting: Vec<&Package> = all.iter().filter(|p| p.ours && p.name != CANVAS).collect();
    assert!(!waiting.is_empty(), "the lock file lists none of our programs");
    let mut seen = BTreeSet::new();
    while let Some(package) = waiting.pop() {
        if !seen.insert(package.id.clone()) {
            continue;
        }
        for need in &package.needs {
            // A need is "name", or "name version" when the lock holds several versions.
            let mut words = need.split(' ');
            let (name, version) = (words.next().unwrap_or(""), words.next());
            let found = by_name.get(name).unwrap_or_else(|| panic!("{need} is not in the lock file"));
            waiting.extend(found.iter().filter(|p| version.is_none_or(|v| p.id == format!("{name} {v}"))));
        }
    }
    seen
}

/// The packages the programs other than the canvas window reach in `now` and did not in `before`.
pub fn gained(before: &str, now: &str) -> Vec<String> {
    let old = reached(before);
    reached(now).into_iter().filter(|id| !old.contains(id) && !SWITCHED_ON_BY_CANVAS.contains(&id.as_str())).collect()
}
