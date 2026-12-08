mod animations;
mod commands;
mod doctor;
mod repo;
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
    /// Create a new repo from the template inside ManimProjects
    New {
        /// Repo / folder name
        name: String,
        /// Template link or `creator/repo` (default: ipitagorici/manimations-repo-template)
        #[arg(long)]
        template: Option<String>,
        /// Also create the GitHub repo under this owner (needs gh) and push
        #[arg(long, value_name = "OWNER")]
        github: Option<String>,
        /// With --github: make the repo public (default private)
        #[arg(long)]
        public: bool,
    },
    /// Make an existing repo follow the standard (shared venv, assets, manim.cfg)
    Fix {
        /// Repo folder name (default: the repo you are in)
        repo: Option<String>,
        /// Only show what would change
        #[arg(long)]
        dry_run: bool,
        /// Apply even with uncommitted git changes
        #[arg(long)]
        force: bool,
    },
    /// Compile animations with the repo's manimw.py (no args = everything, i.e. `-a`)
    #[command(trailing_var_arg = true)]
    Render {
        /// Repo folder name (default: the repo you are in)
        #[arg(long)]
        repo: Option<String>,
        /// Passed to manimw.py, e.g. `src/First.py -q l`. Put `--` first for `-h`
        #[arg(allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// List rendered videos of a repo (exports/) and play them in one window
    Show {
        /// Only videos whose path contains this text
        filter: Option<String>,
        /// Repo folder name (default: the repo you are in)
        #[arg(long)]
        repo: Option<String>,
        /// Only list, do not open
        #[arg(long)]
        list: bool,
        /// One window per video instead of one playlist
        #[arg(long)]
        separate: bool,
        /// Player program to use, gets all videos as arguments (e.g. VLC path)
        #[arg(long, value_name = "PROGRAM")]
        player: Option<String>,
        /// With --separate: open many windows without asking
        #[arg(long, short)]
        yes: bool,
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
        Command::New { name, template, github, public } => {
            repo::new(&name, template.as_deref(), github.as_deref(), public)
        }
        Command::Fix { repo, dry_run, force } => repo::fix(repo.as_deref(), dry_run, force),
        Command::Render { repo, args } => animations::render(repo.as_deref(), &args),
        Command::Show { filter, repo, list, separate, player, yes } => animations::show(
            repo.as_deref(),
            filter.as_deref(),
            list,
            separate,
            player.as_deref(),
            yes,
        ),
        Command::List => commands::list(),
        Command::Doctor { fix, yes, dry_run } => doctor::doctor(fix, yes, dry_run),
    }
}
