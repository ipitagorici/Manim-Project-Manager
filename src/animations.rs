use crate::doctor::confirm;
use crate::repo::resolve_repo;
use crate::util::{find_root, run};
use anyhow::{bail, Context, Result};
use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const VIDEO_EXT: [&str; 5] = ["mp4", "mov", "webm", "mkv", "gif"];
/// Ask before opening more videos than this (each one is a player window).
const OPEN_LIMIT: usize = 5;

/// `manimpm render`: run the repo's manimw.py through the shared uv env.
/// No args = compile everything (`-a`).
pub fn render(repo: Option<&str>, args: &[String]) -> Result<()> {
    let root = find_root()?;
    let dir = resolve_repo(&root, repo)?;
    if !dir.join("manimw.py").is_file() {
        bail!(
            "no manimw.py in {}. Not a template repo? Try `manimpm fix`.",
            dir.display()
        );
    }
    let mut cmd = vec!["run", "manimw.py"];
    if args.is_empty() {
        cmd.push("-a");
    } else {
        cmd.extend(args.iter().map(String::as_str));
    }
    run("uv", &cmd, &dir)?;
    println!("\nWatch results: manimpm show");
    Ok(())
}

/// `manimpm show`: list rendered videos in exports/ and play them in ONE player window
/// (playlist), or with `separate` open each in its own window.
pub fn show(
    repo: Option<&str>,
    filter: Option<&str>,
    list_only: bool,
    separate: bool,
    player: Option<&str>,
    yes: bool,
) -> Result<()> {
    let root = find_root()?;
    let dir = resolve_repo(&root, repo)?;
    let exports = dir.join("exports");
    if !exports.is_dir() {
        bail!("no exports/ in {}. Render first: `manimpm render`", dir.display());
    }

    let mut files = Vec::new();
    collect_videos(&exports, &mut files)?;
    files.sort();
    if let Some(f) = filter {
        let f = f.to_lowercase();
        files.retain(|p| rel(&exports, p).to_lowercase().contains(&f));
    }
    if files.is_empty() {
        println!("No rendered videos in {}.", exports.display());
        println!("Stills (.png) are not shown. Render videos with `manimpm render`.");
        return Ok(());
    }

    for (i, f) in files.iter().enumerate() {
        println!("{:>3}. {}", i + 1, rel(&exports, f));
    }
    if list_only {
        return Ok(());
    }

    // 1. explicit player: all files as args (VLC, mpv, ... queue them in one window)
    if let Some(p) = player {
        Command::new(p)
            .args(&files)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .with_context(|| format!("cannot start player `{p}`"))?;
        return Ok(());
    }

    // 2. one window per video (old behaviour)
    if separate {
        if files.len() > OPEN_LIMIT && !yes {
            if !io::stdin().is_terminal() {
                bail!("{} videos: pass --yes to open them all, or a filter", files.len());
            }
            if !confirm(&format!("Open {} separate windows?", files.len())) {
                println!("Aborted. Narrow down with a filter: `manimpm show <text>`");
                return Ok(());
            }
        }
        for f in &files {
            open_default(f)?;
        }
        return Ok(());
    }

    // 3. default: one playlist, opened once by the default player
    let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("repo");
    let playlist = std::env::temp_dir().join(format!("manimpm-{name}.m3u"));
    let eol = if cfg!(target_os = "windows") { "\r\n" } else { "\n" };
    let mut text = format!("#EXTM3U{eol}");
    for f in &files {
        text.push_str(&f.to_string_lossy());
        text.push_str(eol);
    }
    std::fs::write(&playlist, text)
        .with_context(|| format!("cannot write {}", playlist.display()))?;
    println!("Playlist: {}", playlist.display());
    open_default(&playlist)
}

/// Path relative to exports/, always with `/`.
fn rel(base: &Path, p: &Path) -> String {
    p.strip_prefix(base)
        .unwrap_or(p)
        .to_string_lossy()
        .replace('\\', "/")
}

fn collect_videos(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let p = entry?.path();
        if p.is_dir() {
            collect_videos(&p, out)?;
        } else if p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| VIDEO_EXT.contains(&e.to_lowercase().as_str()))
        {
            out.push(p);
        }
    }
    Ok(())
}

/// Open a file with the OS default app.
fn open_default(path: &Path) -> Result<()> {
    let mut cmd = if cfg!(target_os = "windows") {
        let mut c = Command::new("cmd");
        c.args(["/C", "start", ""]).arg(path);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg(path);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(path);
        c
    };
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    cmd.spawn()
        .with_context(|| format!("cannot open {} (no default opener found)", path.display()))?;
    Ok(())
}
