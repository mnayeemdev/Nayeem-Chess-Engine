//! Finds the network that is built into the engine.

use std::path::PathBuf;
use std::process::Command;
use std::{env, fs};

const NAME: &str = "nn-36f9fbc7c134.nnue";
const SIZE: u64 = 138_360_528;

fn main() {
    build_information();
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("set by cargo"));
    println!("cargo::rerun-if-env-changed=NAYEEM_NET");
    println!("cargo::rerun-if-changed=build.rs");
    let candidates = match env::var_os("NAYEEM_NET") {
        Some(path) => vec![PathBuf::from(path)],
        None => vec![root.join(NAME), root.join("../src").join(NAME)],
    };
    for path in &candidates {
        if fs::metadata(path).is_ok_and(|m| m.len() == SIZE) {
            println!("cargo::rerun-if-changed={}", path.display());
            println!("cargo::rustc-env=NAYEEM_NET={}", path.display());
            return;
        }
    }
    println!(
        "cargo::error=The network {NAME} was not found. Run ../scripts/net.sh in the folder \
         rust, or set NAYEEM_NET to the path of the file."
    );
}

/// Facts about the build that the engine can show.
fn build_information() {
    let output = |program: &str, arguments: &[&str]| {
        let output = Command::new(program).args(arguments).output().ok()?;
        let text = String::from_utf8(output.stdout).ok()?;
        output.status.success().then(|| text.trim().to_string())
    };
    let rustc = env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let rustc = output(&rustc, &["--version"]).unwrap_or_else(|| "rustc".into());
    println!("cargo::rustc-env=NAYEEM_RUSTC={rustc}");
    println!("cargo::rustc-env=NAYEEM_TARGET={}", env::var("TARGET").unwrap_or_default());

    // Packages without the history can set the commit
    println!("cargo::rerun-if-env-changed=NAYEEM_COMMIT");
    let commit = env::var("NAYEEM_COMMIT").ok();
    let commit = commit.or_else(|| {
        if let Some(log) = output("git", &["rev-parse", "--git-path", "logs/HEAD"]) {
            println!("cargo::rerun-if-changed={log}");
        }
        output("git", &["rev-parse", "--short=8", "HEAD"])
    });
    println!("cargo::rustc-env=NAYEEM_COMMIT={}", commit.unwrap_or_default());
}
