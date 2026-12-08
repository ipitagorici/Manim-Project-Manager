use crate::util::{find_root, is_link, run};
use anyhow::{bail, Context, Result};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const DEFAULT_TEMPLATE: &str = "https://github.com/ipitagorici/manimations-repo-template.git";

/// Files that make `uv run` use a repo-local environment instead of the shared one.
const SHADOW_FILES: [&str; 3] = ["pyproject.toml", "uv.lock", ".python-version"];
/// Top-level folders of ManimProjects that are not repos.
const RESERVED: [&str; 3] = ["assets", "custom-mobjects", ".venv"];
const ASSETS_LINE: &str = "assets_dir = ../assets";
const NEW_CFG: &str = "# Assets live in the shared ManimProjects/assets folder (one level above this repo).\n\
# In scenes use paths relative to it: ImageMobject(\"imgs/logo.png\")\n\
[CLI]\n\
assets_dir = ../assets\n";

// ---------------------------------------------------------------- new

pub fn new(name: &str, template: Option<&str>, github: Option<&str>, public: bool) -> Result<()> {
    let root = find_root()?;
    if name.is_empty()
        || name.contains(['/', '\\', ' '])
        || name.starts_with('.')
        || RESERVED.contains(&name)
    {
        bail!("invalid repo name `{name}`");
    }
    let dest = root.join(name);
    if dest.exists() {
        bail!("`{}` already exists", dest.display());
    }
    let template = match template {
        None => DEFAULT_TEMPLATE.to_string(),
        Some(t) if is_link(t) => t.to_string(),
        Some(t) if t.matches('/').count() == 1 => format!("https://github.com/{t}.git"),
        Some(t) => bail!("template must be a link or `creator/repo`, got `{t}`"),
    };

    run("git", &["clone", "--depth", "1", &template, name], &root)?;
    force_remove(&dest.join(".git"))?; // new history, not the template's

    // Template might be outdated: make sure it follows the standard.
    fix_dir(&root, &dest, false, true)?;

    run("git", &["init"], &dest)?;
    run("git", &["add", "-A"], &dest)?;
    if let Err(e) = run("git", &["commit", "-m", "Initial commit from template"], &dest) {
        eprintln!("warning: {e:#}\n(set git user.name / user.email and commit yourself)");
    }

    if let Some(owner) = github {
        let slug = format!("{owner}/{name}");
        let vis = if public { "--public" } else { "--private" };
        run(
            "gh",
            &["repo", "create", &slug, vis, "--source", ".", "--remote", "origin", "--push"],
            &dest,
        )?;
    }
    println!("\nCreated {}\n  cd {name}\n  uv run manimw.py -h", dest.display());
    Ok(())
}

// ---------------------------------------------------------------- fix

pub fn fix(repo: Option<&str>, dry_run: bool, force: bool) -> Result<()> {
    let root = find_root()?;
    let dir = resolve_repo(&root, repo)?;
    let dir = dir.canonicalize()?;
    if dir.parent().map(|p| p.canonicalize().ok()) != Some(root.canonicalize().ok()) {
        bail!("`{}` is not directly inside {}", dir.display(), root.display());
    }
    if dir.file_name().is_some_and(|n| RESERVED.iter().any(|r| n == *r)) {
        bail!("`{}` is not a repo", dir.display());
    }
    fix_dir(&root, &dir, dry_run, force)
}

/// Repo folder from a name (inside ManimProjects) or, if None, the repo containing cwd.
pub fn resolve_repo(root: &Path, repo: Option<&str>) -> Result<PathBuf> {
    match repo {
        Some(r) => {
            let p = root.join(r);
            if !p.is_dir() {
                bail!("`{}` is not a folder", p.display());
            }
            Ok(p)
        }
        None => {
            let cwd = std::env::current_dir()?;
            cwd.ancestors()
                .find(|a| a.parent() == Some(root))
                .map(Path::to_path_buf)
                .context("run this inside a repo, or pass its name with --repo <name>")
        }
    }
}

fn say(dry: bool, msg: &str) {
    println!("  {} {msg}", if dry { "[would]" } else { "[done] " });
}

fn fix_dir(root: &Path, repo: &Path, dry: bool, force: bool) -> Result<()> {
    println!("Checking {}", repo.display());

    // Safety: changes delete files. Require a clean git tree unless --force.
    if !dry && !force && repo.join(".git").exists() {
        if let Ok(out) = Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(repo)
            .output()
        {
            if out.status.success() && !out.stdout.is_empty() {
                bail!("uncommitted changes in {}. Commit/stash first, or use --force.", repo.display());
            }
        }
    }

    let mut changes = 0u32;

    // 1. repo-local uv files -> move deps to shared env, then delete
    let pyproject = repo.join("pyproject.toml");
    if pyproject.is_file() {
        let deps: Vec<String> = parse_dependencies(&fs::read_to_string(&pyproject)?)
            .into_iter()
            .filter(|d| !matches!(norm_name(d).as_str(), "manim" | "custom-mobjects"))
            .collect();
        if !deps.is_empty() {
            say(dry, &format!("add dependencies to shared env: {}", deps.join(", ")));
            if !dry {
                let mut args = vec!["add"];
                args.extend(deps.iter().map(String::as_str));
                // fails before anything is deleted if deps conflict
                run("uv", &args, root)?;
            }
            changes += 1;
        }
    }
    let local_py = repo.join(".python-version");
    if let (Ok(a), Ok(b)) = (fs::read_to_string(&local_py), fs::read_to_string(root.join(".python-version"))) {
        if a.trim() != b.trim() {
            eprintln!(
                "  warning: repo used Python {}, shared env uses {} (change with `manimpm python <ver>`)",
                a.trim(),
                b.trim()
            );
        }
    }
    for f in SHADOW_FILES {
        if repo.join(f).exists() {
            say(dry, &format!("remove {f}"));
            if !dry {
                fs::remove_file(repo.join(f))?;
            }
            changes += 1;
        }
    }
    if repo.join(".venv").exists() {
        say(dry, "remove .venv");
        if !dry {
            force_remove(&repo.join(".venv"))?;
        }
        changes += 1;
    }

    // 2. repo-local assets -> shared assets
    let local_assets = repo.join("assets");
    if local_assets.is_dir() {
        say(dry, "move assets/ into shared ManimProjects/assets/");
        let all_moved = merge_dir(&local_assets, &root.join("assets"), dry)?;
        if all_moved {
            if !dry {
                force_remove(&local_assets)?;
            }
        } else {
            eprintln!("  warning: some assets differ from shared ones; repo assets/ kept, resolve by hand");
        }
        changes += 1;
    }

    // 3. manim.cfg points to shared assets
    let cfg = repo.join("manim.cfg");
    if !cfg.exists() {
        say(dry, "create manim.cfg (assets_dir = ../assets)");
        if !dry {
            fs::write(&cfg, NEW_CFG)?;
        }
        changes += 1;
    } else {
        let text = fs::read_to_string(&cfg)?;
        match text.lines().find(|l| l.trim_start().starts_with("assets_dir")) {
            Some(l) if l.replace(' ', "") == "assets_dir=../assets" => {}
            Some(l) => eprintln!("  warning: manim.cfg has `{}`, expected `{ASSETS_LINE}`", l.trim()),
            None => {
                say(dry, "add assets_dir to manim.cfg");
                if !dry {
                    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
                    let new = if text.lines().any(|l| l.trim() == "[CLI]") {
                        text.lines()
                            .map(|l| {
                                if l.trim() == "[CLI]" {
                                    format!("[CLI]{eol}{ASSETS_LINE}")
                                } else {
                                    l.to_string()
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(eol)
                            + eol
                    } else {
                        format!("{text}{eol}[CLI]{eol}{ASSETS_LINE}{eol}")
                    };
                    fs::write(&cfg, new)?;
                }
                changes += 1;
            }
        }
    }

    // 4. code: "assets/imgs/x.png" -> "imgs/x.png"
    let mut files = Vec::new();
    collect_py(repo, &mut files)?;
    for f in files {
        let text = fs::read_to_string(&f).unwrap_or_default();
        let mut new = text.clone();
        for q in ['"', '\''] {
            new = new.replace(&format!("{q}assets/"), &q.to_string());
            new = new.replace(&format!("{q}./assets/"), &q.to_string());
        }
        if new != text {
            say(dry, &format!("fix asset paths in {}", f.strip_prefix(repo).unwrap_or(&f).display()));
            if !dry {
                fs::write(&f, new)?;
            }
            changes += 1;
        }
    }

    // 5. things we cannot merge safely
    if repo.join("custom-mobjects").exists() {
        eprintln!(
            "  warning: repo has its own custom-mobjects/. Merge it into ManimProjects/custom-mobjects \
             by hand, then delete it from the repo."
        );
    }

    match (changes, dry) {
        (0, _) => println!("Already follows the standard."),
        (n, true) => println!("{n} change(s) needed. Run without --dry-run to apply."),
        (n, false) => println!("Done, {n} change(s) applied."),
    }
    Ok(())
}

/// Copy files from `src` to `dst`, skipping identical ones. Returns false if
/// a different file already exists at the destination (left untouched).
fn merge_dir(src: &Path, dst: &Path, dry: bool) -> Result<bool> {
    let mut all_moved = true;
    if !dry {
        fs::create_dir_all(dst)?;
    }
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            all_moved &= merge_dir(&from, &to, dry)?;
        } else if entry.file_name() == ".gitkeep" {
            continue;
        } else if to.exists() {
            if fs::read(&from)? != fs::read(&to)? {
                eprintln!("  warning: {} differs from shared copy, kept both", to.display());
                all_moved = false;
            }
        } else if !dry {
            fs::copy(&from, &to)?;
        }
    }
    Ok(all_moved)
}

fn collect_py(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let p = entry?.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if p.is_dir() {
            if ![".git", ".venv", "exports", "media", "__pycache__", "node_modules"].contains(&name) {
                collect_py(&p, out)?;
            }
        } else if p.extension().is_some_and(|e| e == "py") {
            out.push(p);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- helpers

/// `[project] dependencies = [...]` entries (handles multi-line arrays and extras like "x[y]").
fn parse_dependencies(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_array = false;
    for line in text.lines() {
        let t = line.trim();
        let rest = if in_array {
            t
        } else if t.starts_with("dependencies") && t.contains('=') {
            match t.find('[') {
                Some(i) => {
                    in_array = true;
                    &t[i + 1..]
                }
                None => continue,
            }
        } else {
            continue;
        };
        if scan_strings(rest, &mut out) {
            in_array = false;
        }
    }
    out
}

/// Collect double-quoted strings; true when the closing `]` was reached.
fn scan_strings(s: &str, out: &mut Vec<String>) -> bool {
    let (mut in_str, mut cur) = (false, String::new());
    for c in s.chars() {
        match (in_str, c) {
            (false, '"') => in_str = true,
            (true, '"') => {
                out.push(std::mem::take(&mut cur));
                in_str = false;
            }
            (true, c) => cur.push(c),
            (false, ']') => return true,
            (false, '#') => break,
            _ => {}
        }
    }
    false
}

/// "Custom_Mobjects>=1" -> "custom-mobjects"
fn norm_name(dep: &str) -> String {
    dep.chars()
        .take_while(|c| !"<>=!~[;@ ".contains(*c))
        .collect::<String>()
        .to_lowercase()
        .replace('_', "-")
}

/// remove_dir_all that also works on Windows read-only files (.git objects).
pub fn force_remove(p: &Path) -> Result<()> {
    if !p.exists() || fs::remove_dir_all(p).is_ok() {
        return Ok(());
    }
    clear_readonly(p)?;
    fs::remove_dir_all(p).with_context(|| format!("cannot remove {}", p.display()))
}

#[allow(clippy::permissions_set_readonly_false)]
fn clear_readonly(p: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(p)?;
    if meta.is_dir() {
        for e in fs::read_dir(p)? {
            clear_readonly(&e?.path())?;
        }
    }
    let mut perm = meta.permissions();
    if perm.readonly() {
        perm.set_readonly(false);
        fs::set_permissions(p, perm)?;
    }
    Ok(())
}
