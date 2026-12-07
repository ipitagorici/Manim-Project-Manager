use anyhow::{anyhow, bail, Context, Result};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Marker file written by `manimpm init`; identifies the ManimProjects root.
pub const MARKER: &str = ".mpm";
/// Default folder name, also searched in cwd when not inside a root.
pub const DEFAULT_DIR: &str = "ManimProjects";

/// Run `program args...` in `cwd`, inherit stdio, fail on non-zero exit.
pub fn run(program: &str, args: &[&str], cwd: &Path) -> Result<()> {
    println!("$ {} {}", program, args.join(" "));
    let status = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .status()
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => anyhow!("`{program}` not found in PATH. {}", hint(program)),
            _ => anyhow!(e).context(format!("failed to start `{program}`")),
        })?;
    if !status.success() {
        bail!("`{program} {}` failed ({status})", args.join(" "));
    }
    Ok(())
}

fn hint(program: &str) -> &'static str {
    match program {
        "uv" => "Install: https://docs.astral.sh/uv/getting-started/installation/",
        "gh" => "Install: https://cli.github.com (then `gh auth login`), or pass a full link to use git.",
        "git" => "Install git: https://git-scm.com",
        _ => "",
    }
}

/// Find ManimProjects root: walk up from cwd looking for the marker,
/// then fall back to `./ManimProjects`.
pub fn find_root() -> Result<PathBuf> {
    let cwd = std::env::current_dir().context("cannot read current dir")?;
    for dir in cwd.ancestors() {
        if dir.join(MARKER).is_file() {
            return Ok(dir.to_path_buf());
        }
    }
    let child = cwd.join(DEFAULT_DIR);
    if child.join(MARKER).is_file() {
        return Ok(child);
    }
    bail!("not inside a ManimProjects folder. Run `manimpm init` first.")
}

/// True when the string looks like a git remote rather than a creator name.
pub fn is_link(s: &str) -> bool {
    s.contains("://") || s.starts_with("git@") || s.ends_with(".git")
}
