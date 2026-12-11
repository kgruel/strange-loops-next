//! Identify the checkout used to build the CLI.

use std::{env, path::Path, process::Command};

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

fn watch(path: &Path) {
    println!("cargo:rerun-if-changed={}", path.display());
}

fn checkout_id() -> Option<String> {
    let commit = git(&["rev-parse", "--short=12", "HEAD"])?;
    let git_dir = git(&["rev-parse", "--git-dir"])?;
    let common_dir = git(&["rev-parse", "--git-common-dir"])?;
    let git_dir = Path::new(git_dir.trim_end());
    let common_dir = Path::new(common_dir.trim_end());

    // HEAD covers branch switches and detached commits. A branch tip can live
    // in a loose ref or packed-refs. The index covers staging and new paths.
    watch(&git_dir.join("HEAD"));
    watch(&git_dir.join("index"));
    if let Some(branch) = git(&["symbolic-ref", "--quiet", "HEAD"]) {
        watch(&common_dir.join(branch.trim_end()));
    }
    let packed = common_dir.join("packed-refs");
    if packed.exists() {
        watch(&packed);
    }

    // Watch tracked worktree files for unstaged edits. Cargo checks mtimes,
    // so edits that preserve timestamps can be missed. Untracked files do
    // not affect the id. Cargo directives cannot represent newline paths.
    let files = git(&["ls-files", "--full-name", "-z", "--", ":/"])?;
    for file in files.split_terminator('\0').filter(|p| !p.contains('\n')) {
        watch(&Path::new("../..").join(file));
    }
    let diff = Command::new("git")
        .args(["diff", "--quiet", "HEAD"])
        .output()
        .ok()?;
    match diff.status.code()? {
        0 => Some(commit.trim_end().to_owned()),
        1 => Some(format!("{} modified", commit.trim_end())),
        _ => None,
    }
}

fn main() {
    watch(Path::new("build.rs"));
    println!("cargo:rerun-if-env-changed=LOOPS_BUILD_COMMIT");
    if let Some(id) = env::var("LOOPS_BUILD_COMMIT")
        .ok()
        .filter(|id| !id.is_empty())
        .or_else(checkout_id)
    {
        println!("cargo:rustc-env=LOOPS_BUILD_COMMIT={id}");
    }
}
