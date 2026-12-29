# Gates — hooks, CI, "done"

## Git hooks (lefthook.yml)

1. Hooks are opt-in per clone. Install the `lefthook` binary, then run `lefthook install` once.
   If your machine uses a global `core.hooksPath` dispatcher that already runs the repo's
   lefthook, do not run `lefthook install`: it would write to the global directory.
2. `pre-commit`:
   1. `fmt`: `rustfmt` formats the staged Rust files and re-stages them.
   2. `checks`: `cargo xtask precommit`: sibling check, `fmt --check` on all three workspaces,
      `clippy -D warnings` on `dap/` and `eink-ui/`.
   3. `hardware`: `cargo xtask hardware check-changed` for staged `hardware/**/*.ato|yaml`
      (skips with a notice when `ato` is not installed; see [hardware.md](hardware.md)).
   4. `adr-registry`: the ADR registry test, on `docs/adr/**` or `dap/arch-tests/**` changes.
3. `commit-msg`: `cargo xtask check-commit-msg {1}` ([workflow.md](workflow.md)).
4. `pre-push` (in order):
   1. `gate`: `cargo xtask verify`: precommit, board-h7a3 thumbv7em clippy + release build,
      `cargo test` in `dap/` (includes every architecture test), eink-ui host + thumbv7em build
      and `cargo test --features std`.
   2. `commit-vectors`: `cargo xtask commit-vectors` (53/53).
   3. `guardrails`: the ADR meta-test and the per-ADR tests for 0021-0023 (convention, agent
      config, size, toolchain).
   4. `agent-config`: `python3 scripts/guardrails/agent-config-check.py .`
5. Never `--no-verify`. If a hook fails, fix the cause.
6. A hook that fails on a timeout: rerun that one command alone, then retry the push.

## CI (GitHub Actions)

1. `CI - Firmware` (`ci-firmware.yml`): the authoritative build/test gate. One check,
   `CI success`, aggregates every job and is required to merge. A new job in that file goes into
   its `needs` in the same commit.
2. Heavy on-target gates live only in CI (not in `verify`): `mcu-stack-budget` (static, nightly),
   `mcu-stack-budget-dynamic` (QEMU), `mcu-memory-budget` (`cargo xtask memory`).
3. `CI - Guardrails` (`ci-guardrails.yml`): commit vectors, PR commits or landed `main`
   headers, ADR meta-test + per-ADR tests 0021-0023, agent-config check. Runs on every PR and
   push to `main`, docs-only changes included.
4. `PR - Title` (`pr-title.yml`): the PR title check, key optional.
5. `CI - Hardware` (`ci-hardware.yml`): atopile builds and design-rule checks.
6. `CD - Firmware` (`cd-firmware.yml`): release. Do not change it in an unrelated PR.
7. Actions are pinned to commit SHAs, except `dtolnay/rust-toolchain`, which is pinned to the
   repo toolchain version ([rust.md](rust.md)).

## Size limits (ADR 0023)

1. Code files (`rs py sh c cpp h toml yml yaml ps1`): max 400 lines.
2. `docs/guardrails/size-baseline.json` lists the files that were larger when the rule started.
   They may only shrink. When one fits, remove its entry in the same change.
3. `AGENTS.md`: max 40 lines. Each `docs/guardrails/*.md`: max 150 lines.
4. Files that start with `// @generated` are exempt.
5. Regenerate the baseline only from a clean `origin/main` tree, never to make a new file fit.

## Done means

1. `cargo xtask verify` passes locally (or you say which leg you could not run and why).
2. The guardrail commands above pass.
3. CI is green on the PR. Pre-existing red jobs on `main` are named in the PR body, not hidden.
4. Docs that the change makes wrong are fixed in the same PR (README, ADRs, these guardrails).
