# ADR 0021: Commits and PR titles follow the shared convention

- Status: Accepted
- Date: 2026-12-29
- Enforced by: `adr_0021_the_checker_passes_every_shared_vector`, `adr_0021_hooks_and_ci_run_the_checker` (`dap/arch-tests/tests/adr_0021_commit_convention.rs`)

## Context

The maintainers keep all their repositories on one commit and PR-title
convention, so history reads the same everywhere and changelogs are possible.
This repo had its own checker with its own rules (11 types, a ban on the bare
word "AI" anywhere in the message). Two rule sets drift, and a checker that
passes its own unit tests can still disagree with the shared spec.

## Decision

1. Commit headers follow the shared convention (Conventional Commits 1.0.0,
   17 types, lower-case scope, no final period, not all upper case, header max
   100, blank line before the body, no AI attribution). The summary is in
   `docs/guardrails/workflow.md`.
2. `docs/guardrails/commit-vectors.json` holds the 53 shared cases. The checker
   (`xtask/src/commit_msg.rs`) must accept every valid case and reject every
   invalid one. Two example values in the file are replaced with
   `example.com` values because this repo is public; cases and meaning are
   unchanged.
3. The PR title is a valid header, max 90 characters. The trailing issue key
   ` (KEY-12)` is optional here (`KEY_OPTIONAL=1` in CI): outside
   contributors have no key.
4. PRs merge by squash only, so the PR title becomes the commit on `main`.

## Consequences

The `commit-msg` hook, the pre-push hook and CI run the same checker. CI checks
the PR title, every commit in the PR, and the headers that land on `main`.
Older history with the former rules stays as it is. The vectors are compiled
into the architecture suite, so a weakened checker fails `cargo test` too.
