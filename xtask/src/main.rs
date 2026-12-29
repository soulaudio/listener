// Desktop/tooling crate — unwrap/expect/panic + arithmetic/indexing panics are
// acceptable here (not embedded, no no-panic requirement; the firmware keeps the
// strict restriction lints).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::type_complexity
)]
// TODO: Add rustdoc to all public items (tracked as tech debt)
#![allow(missing_docs)]

// TODO(scan-library replacement): Phase 1d removed xtask's old `scan-library`
// subcommand (it baked v1's own library format). The replacement lives in the
// sibling repo `../soul-audio-core/crates/soul-audio-import`, which exposes
// `pub fn export(root: &Path, out_dir: &Path) -> std::io::Result<()>` — scan
// `root` and write `out_dir/.soulidx/{index.sidx,art.blob}`. That part is a
// trivial one-call wire-up for a `bake-index <dir> <out>` subcommand here.
// NOT wired in yet because `soul-audio-import` transitively depends on
// `soul-audio-tags`, which declares `edition = "2024"` (needs rustc >= 1.85).
// This workspace's declared MSRV is 1.75 (`rust-version` in the root
// Cargo.toml), enforced by the `msrv` CI job pinned to that exact toolchain
// (.github/workflows/ci.yml) — adding the dependency today would silently
// break that job. Wire this in once the MSRV policy is revisited (bump
// `rust-version`, or drop the `msrv` job if the dap/ pivot has made it moot —
// dap/ already needs stable/1.88+ for Embassy 0.6's let-chains).

mod bench;
mod commit_msg;
mod doctor;
mod gallery;
mod gate;
mod gen_logo;
mod hardware;
mod memory;
mod preview;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "xtask")]
#[command(about = "Soul Audio Listener development tasks", long_about = None)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Hardware design tools (Atopile): check, build, sync, bom
    /// Alias: `cargo hw <subcommand>`
    Hardware {
        #[command(subcommand)]
        command: hardware::HwCommand,
    },
    /// Check the dev environment: the sibling `soul-audio-core` checkout
    /// satisfies `dap/`'s path deps (`crates/{core,engine,index}`). Run this
    /// when a `cargo` command in `dap/` fails inside `cargo metadata`.
    Doctor,
    /// Fast pre-commit gate (lefthook `pre-commit`): fmt-check both
    /// workspaces, clippy only the active dap/ workspace.
    Precommit,
    /// Full pre-push / CI gate (lefthook `pre-push`): precommit, plus the
    /// dap/ board-h7a3 thumbv7em clippy + build, and `cargo test` in dap/.
    Verify,
    /// Validate a commit-message file against the shared commit convention
    /// (lefthook `commit-msg`; ADR 0021, docs/guardrails/workflow.md).
    CheckCommitMsg {
        /// Path to the commit-message file (lefthook passes this as `{1}`).
        path: String,
    },
    /// Validate a PR title (CI). `KEY_OPTIONAL=1` drops the trailing issue key.
    CheckPrTitle {
        /// The PR title.
        title: String,
    },
    /// Check every non-merge commit in a range, e.g. `origin/main..HEAD` (CI).
    CheckCommits {
        /// A git revision range.
        range: String,
    },
    /// Check the headers that landed on `main` in a range (CI on push).
    CheckMain {
        /// A git revision range.
        range: String,
    },
    /// Run the checker against the shared cases in
    /// `docs/guardrails/commit-vectors.json` (pre-push + CI).
    CommitVectors {
        /// Another vectors file (default: docs/guardrails/commit-vectors.json).
        file: Option<String>,
    },
    /// Local e-ink preview via dap-sim's `eink_preview` bin — in sync with what
    /// `board-h7a3` draws on the panel. `--window` opens a live GUI window; else
    /// writes the four orientation PNGs under `dap/target/`.
    Preview {
        /// Forwarded to the preview bin: `--window` for a live window, and/or an
        /// output PNG base path (relative to `dap/`, default `target/eink_preview.png`).
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Benchmark e-ink refresh modes on hardware; writes dap/target/eink-bench-results.json.
    Bench {
        /// Validate the harness (clock accuracy, repeatability across 3 flashes, physics bands).
        #[arg(long)]
        selftest: bool,
        /// Compare medians against a prior results JSON and flag regressions.
        #[arg(long)]
        compare: Option<String>,
    },
    /// Static memory profiler + budget gate (sections, statics, RAM ledger). Host-only,
    /// no flashing; `--frames` adds the per-function stack-frame table (nightly rebuild).
    Memory {
        /// Also emit per-function stack frames via a nightly `-Zemit-stack-sizes` rebuild.
        #[arg(long)]
        frames: bool,
    },
    /// Bake the Soul Audio mark PNG into dap-core's `Gray4` loading-screen const.
    /// `--check` verifies the committed module is in sync (CI drift guard).
    GenLogo {
        /// Verify the committed module matches a fresh regeneration instead of writing it.
        #[arg(long)]
        check: bool,
    },
    /// Render every DAP screen with sample data to a self-contained HTML gallery
    /// (default `dap/target/gallery/`), for browser review with no hardware.
    /// `--open` launches it in the default browser.
    Gallery {
        /// An output path (relative to `dap/`) and/or `--open`.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Hardware { command } => hardware::run(command),
        Commands::Doctor => doctor::run(),
        Commands::Precommit => gate::precommit(),
        Commands::Verify => gate::verify(),
        Commands::CheckCommitMsg { path } => convention("check-commit-msg", Some(path)),
        Commands::CheckPrTitle { title } => convention("check-pr-title", Some(title)),
        Commands::CheckCommits { range } => convention("check-commits", Some(range)),
        Commands::CheckMain { range } => convention("check-main", Some(range)),
        Commands::CommitVectors { file } => convention("commit-vectors", file),
        Commands::Preview { args } => preview::run(args),
        Commands::Bench { selftest, compare } => bench::run(bench::BenchArgs { selftest, compare }),
        Commands::Memory { frames } => memory::run(memory::MemoryArgs { frames }),
        Commands::GenLogo { check } => gen_logo::run(gen_logo::GenLogoArgs { check }),
        Commands::Gallery { args } => gallery::run(args),
    }
}

/// Run a commit-convention command (`commit_msg::cli`) as an xtask result.
fn convention(cmd: &str, arg: Option<String>) -> Result<()> {
    commit_msg::cli(cmd, arg).map_err(|e| anyhow::anyhow!(e))
}
