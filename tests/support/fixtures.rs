use std::fs;
use std::path::{Path, PathBuf};

/// Luau source from one fixture file.
pub(crate) struct Fixture {
    pub(crate) name: String,
    pub(crate) source: Vec<u8>,
}

/// Embeds the source of one fixture file.
macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/",
            $name,
            ".luau"
        ))
        .as_slice()
    };
}

pub(crate) use fixture;

/// Reads every fixture below a directory, sorted by name.
///
/// # Panics
/// Panics if there are none.
pub(crate) fn fixtures(directory: &str) -> Vec<Fixture> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut pending = vec![root.join(directory)];
    let mut paths: Vec<PathBuf> = Vec::new();

    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).expect("fixture directory") {
            let path = entry.expect("fixture entry").path();

            if path.is_dir() {
                pending.push(path);
            } else {
                paths.push(path);
            }
        }
    }

    assert!(!paths.is_empty(), "no fixtures in {directory}");
    paths.sort();

    paths
        .into_iter()
        .map(|path| Fixture {
            source: fs::read(&path).expect("readable fixture"),
            name: path
                .strip_prefix(&root)
                .expect("path below the fixture root")
                .display()
                .to_string(),
        })
        .collect()
}
