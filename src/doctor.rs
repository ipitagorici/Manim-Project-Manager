use crate::util::run;
use anyhow::{bail, Result};
use std::io::{self, IsTerminal, Write};
use std::process::{Command, Stdio};

const MANIM_INSTALL_DOCS: &str = "https://docs.manim.community/en/stable/installation.html";

/// True when `cmd` can be started (found in PATH).
pub fn have(cmd: &str) -> bool {
    Command::new(cmd)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

/// manim needs `latex` (tex -> dvi) and `dvisvgm` (dvi -> svg) for Tex/MathTex.
pub fn latex_ok() -> bool {
    have("latex") && have("dvisvgm")
}

/// `manimpm doctor`: report tools, optionally install LaTeX.
pub fn doctor(fix: bool, yes: bool, dry_run: bool) -> Result<()> {
    // (name, ok, needed for)
    let checks = [
        ("uv", have("uv"), "everything"),
        ("git", have("git"), "manimpm clone <link>"),
        ("gh", have("gh"), "manimpm clone <creator> <repo>"),
        ("latex", have("latex"), "Tex / MathTex in manim"),
        ("dvisvgm", have("dvisvgm"), "Tex / MathTex in manim"),
    ];
    for (name, ok, why) in checks {
        println!("{:<8} {:<8} ({why})", name, if ok { "ok" } else { "MISSING" });
    }
    if latex_ok() {
        return Ok(());
    }
    if !fix {
        println!("\nLaTeX missing. Run `manimpm doctor --fix` to install it.");
        return Ok(());
    }
    install_latex(yes, dry_run)
}

/// Called at the end of `manimpm init`: never fails, only suggests/offers.
pub fn offer_latex() {
    if latex_ok() {
        return;
    }
    println!("\nLaTeX (latex + dvisvgm) not found. manim needs it for Tex/MathTex.");
    if io::stdin().is_terminal() {
        if confirm("Install it now?") {
            if let Err(e) = install_latex(true, false) {
                eprintln!("warning: {e:#}");
            }
        } else {
            println!("Skipped. Later: `manimpm doctor --fix`");
        }
    } else {
        println!("Install with: `manimpm doctor --fix`");
    }
}

/// One install step: program + args.
type Step = Vec<String>;

struct Plan {
    manager: &'static str,
    note: &'static str,
    steps: Vec<Step>,
}

fn s(v: &[&str]) -> Step {
    v.iter().map(|x| x.to_string()).collect()
}

/// Pick an install plan for this OS from the package managers present.
fn plan() -> Option<Plan> {
    if cfg!(target_os = "windows") {
        if have("winget") {
            return Some(Plan {
                manager: "winget",
                note: "MiKTeX (includes dvisvgm)",
                steps: vec![s(&[
                    "winget", "install", "-e", "--id", "MiKTeX.MiKTeX",
                    "--accept-package-agreements", "--accept-source-agreements",
                ])],
            });
        }
        if have("choco") {
            return Some(Plan {
                manager: "choco",
                note: "MiKTeX (includes dvisvgm)",
                steps: vec![s(&["choco", "install", "miktex", "-y"])],
            });
        }
        if have("scoop") {
            return Some(Plan {
                manager: "scoop",
                note: "MiKTeX (includes dvisvgm)",
                steps: vec![s(&["scoop", "install", "latex"])],
            });
        }
    } else if cfg!(target_os = "macos") {
        if have("brew") {
            return Some(Plan {
                manager: "brew",
                note: "MacTeX without GUI (~4 GB download)",
                steps: vec![s(&["brew", "install", "--cask", "mactex-no-gui"])],
            });
        }
    } else {
        // Linux and other unix
        if have("apt-get") {
            return Some(Plan {
                manager: "apt",
                note: "TeX Live (texlive + texlive-latex-extra)",
                steps: vec![
                    sudo(&["apt-get", "update"]),
                    sudo(&["apt-get", "install", "-y", "texlive", "texlive-latex-extra"]),
                ],
            });
        }
        if have("dnf") {
            return Some(Plan {
                manager: "dnf",
                note: "TeX Live (medium scheme + dvisvgm)",
                steps: vec![sudo(&[
                    "dnf", "install", "-y", "texlive-scheme-medium", "texlive-dvisvgm",
                ])],
            });
        }
        if have("pacman") {
            return Some(Plan {
                manager: "pacman",
                note: "TeX Live (texlive-most)",
                steps: vec![sudo(&["pacman", "-S", "--needed", "--noconfirm", "texlive-most"])],
            });
        }
    }
    None
}

/// Prefix with `sudo` unless already root or sudo is unavailable.
fn sudo(cmd: &[&str]) -> Step {
    let is_root = Command::new("id")
        .arg("-u")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "0")
        .unwrap_or(false);
    let mut v = if !is_root && have("sudo") { vec!["sudo".to_string()] } else { vec![] };
    v.extend(cmd.iter().map(|x| x.to_string()));
    v
}

pub fn install_latex(yes: bool, dry_run: bool) -> Result<()> {
    let Some(plan) = plan() else {
        bail!(
            "no supported package manager found. Install LaTeX manually:\n  {MANIM_INSTALL_DOCS}"
        );
    };
    println!("\nWill install via {}: {}", plan.manager, plan.note);
    for step in &plan.steps {
        println!("  $ {}", step.join(" "));
    }
    if dry_run {
        return Ok(());
    }
    if !yes && !confirm("Run these commands?") {
        println!("Aborted.");
        return Ok(());
    }
    for step in &plan.steps {
        let args: Vec<&str> = step[1..].iter().map(String::as_str).collect();
        run(&step[0], &args, std::path::Path::new("."))?;
    }

    // MiKTeX asks a popup for every missing package by default; make it install silently.
    if cfg!(target_os = "windows") {
        let _ = Command::new("initexmf")
            .arg("--set-config-value=[MPM]AutoInstall=1")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    if latex_ok() {
        println!("\nLaTeX installed.");
    } else {
        println!(
            "\nInstalled, but `latex`/`dvisvgm` not visible yet. \
             Close this terminal, open a new one (PATH refresh), then run `manimpm doctor`."
        );
    }
    Ok(())
}

pub fn confirm(q: &str) -> bool {
    print!("{q} [y/N] ");
    let _ = io::stdout().flush();
    let mut line = String::new();
    io::stdin().read_line(&mut line).is_ok() && matches!(line.trim(), "y" | "Y" | "yes")
}
