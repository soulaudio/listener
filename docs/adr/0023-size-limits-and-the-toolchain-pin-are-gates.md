# ADR 0023: Size limits and the toolchain pin are gates

- Status: Accepted
- Date: 2026-12-29
- Enforced by: `adr_0023_code_files_fit_or_only_shrink`, `adr_0023_router_and_guardrail_docs_fit`, `adr_0023_the_toolchain_is_pinned_exactly` (`dap/arch-tests/tests/adr_0023_size_and_toolchain.rs`)

## Context

Large files are hard to review and hard for agents to read in one pass. Docs
that agents must read on every task cost context when they grow. A floating
toolchain (`stable`) lets a new release change clippy results or codegen under
an unchanged commit; CI used `stable`, 1.87 and nightly in different jobs.

## Decision

1. Code files (`rs py sh c cpp h toml yml yaml ps1`) are max 400 lines.
   `docs/guardrails/size-baseline.json` lists the files that were larger when
   the rule started; they may only shrink, and leave the list once they fit.
   Files that start with `// @generated` are exempt.
2. `AGENTS.md` is max 40 lines; each `docs/guardrails/*.md` max 150.
3. `rust-toolchain.toml` pins an exact `X.Y.Z` release. Workflows install that
   release (`dtolnay/rust-toolchain@<pin>`). Two documented exceptions:
   `tools/mcu-stackprobe` keeps its own pin (it is part of a measured budget),
   and the static stack gate uses nightly for `-Z emit-stack-sizes`.

## Consequences

A new oversize file fails the build. Splitting a baselined file is welcome; the
baseline entry is then lowered or removed in the same change. Bumping the
toolchain is one deliberate change to `rust-toolchain.toml` and the workflow
pins together.
