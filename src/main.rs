mod commands;
mod doctor;
mod util;

use clap::{Parser, Subcommand};

/// ManimProjects manager. Thin wrapper over `uv`, `git` and `gh`.
#[derive(Parser)]
#[command(name = "manimpm", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create the ManimProjects folder (uv project + manim + shared assets)
    Init {
        /// Folder to create
        #[arg(default_value = "ManimProjects")]
        path: String,
        /// Python version for the venv
        #[arg(long, short, default_value = "3.13")]
        python: String,
    },
    /// Add uv package(s) to the shared venv
    Add {
        #[arg(required = true)]
        packages: Vec<String>,
        /// Add as dev dependency
        #[arg(long)]
        dev: bool,
    },
    /// Remove uv package(s) from the shared venv
    Remove {
        #[arg(required = true)]
        packages: Vec<String>,
    },
    /// Clone a repo inside ManimProjects: `<creator> <repo>` (gh) or `<link>` (git)
    Clone {
        /// Creator name, or full link (https://..., git@..., *.git)
        target: String,
        /// Repo name (omit when passing a link or `creator/repo`)
        repo: Option<String>,
    },
    /// Change Python version (pin, update requires-python, re-sync venv)
    Python {
        /// e.g. 3.12 or 3.13
        version: String,
    },
    /// Upgrade packages (all, or only the given ones)
    Upgrade { packages: Vec<String> },
    /// Sync venv with pyproject/lock
    Sync,
    /// Run any uv command inside ManimProjects, e.g. `manimpm uv pip list`
    #[command(trailing_var_arg = true, allow_hyphen_values = true)]
    Uv {
        #[arg(required = true)]
        args: Vec<String>,
    },
    /// List repos inside ManimProjects
    List,
    /// Check required tools (uv, git, gh, LaTeX); `--fix` installs LaTeX
    Doctor {
        /// Install missing LaTeX with the OS package manager
        #[arg(long)]
        fix: bool,
        /// Do not ask for confirmation
        #[arg(long, short)]
        yes: bool,
        /// Only print the install commands
        #[arg(long)]
        dry_run: bool,
    },
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}

fn run() -> anyhow::Result<()> {
    match Cli::parse().command {
        Command::Init { path, python } => commands::init(&path, &python),
        Command::Add { packages, dev } => commands::add(&packages, dev),
        Command::Remove { packages } => commands::remove(&packages),
        Command::Clone { target, repo } => commands::clone(&target, repo.as_deref()),
        Command::Python { version } => commands::python(&version),
        Command::Upgrade { packages } => commands::upgrade(&packages),
        Command::Sync => commands::sync(),
        Command::Uv { args } => commands::uv_passthrough(&args),
        Command::List => commands::list(),
        Command::Doctor { fix, yes, dry_run } => doctor::doctor(fix, yes, dry_run),
    }
}
