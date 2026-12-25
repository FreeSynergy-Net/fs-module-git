//! The deployment-words floor: no item name or code of this crate speaks of deployment reviews, environments or approval gates.
//!
//! Intended mutants: a public item `ApproveDeployment` or a code `...pending-deployments...` is added and this test stays green.

use std::fs;
use std::path::Path;

/// Words that must not be part of any identifier or code string of the crate source (doc prose is not read: only lines that are not
/// comments).
const FORBIDDEN: [&str; 5] = [
    "pending_deployments",
    "deployment",
    "environments",
    "approve",
    "gate",
];

fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).expect("read the source dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_item_or_code_names_a_deployment_review_or_a_gate() {
    let mut files = Vec::new();
    rust_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(files.len() > 3, "the source files were found");
    for file in files {
        let text = fs::read_to_string(&file).expect("read");
        for (n, line) in text.lines().enumerate() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            let lower = code.to_ascii_lowercase();
            for word in FORBIDDEN {
                assert!(
                    !lower.contains(word),
                    "{}:{}: `{word}` in code: {line}",
                    file.display(),
                    n + 1
                );
            }
        }
    }
}
