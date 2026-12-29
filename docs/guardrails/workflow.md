# Workflow — issues, branches, commits, PRs

## Issues

1. Maintainers track their work in the maintainers' tracker. GitHub issues on this repo are for
   bug reports and feature requests.
2. For anything larger than a bug fix, open an issue first and say what you have in mind
   (`CONTRIBUTING.md`).
3. Security issues: never a public issue. See `SECURITY.md`.
4. A change that spans this repo and `soulaudio/core`: bump `.github/soul-audio-core.pin` in a
   separate, deliberate change (`tools/soul-audio-core-pin.sh`, ADR 0008).

## Branches

1. Never commit to `main`. Branch first.
2. Branch from `origin/main`, not from a local `main`: `git fetch` and
   `git checkout -b <type>/<slug> origin/main` (maintainers may use `<key>-<n>-<slug>`).
3. Keep the branch up to date with `main`; CI must pass on the merge result.
4. Do not force-push a shared branch.

## Commits

The rules are the maintainers' shared commit convention, based on Conventional Commits 1.0.0.
Decision: [ADR 0021](../adr/0021-commits-and-pr-titles-follow-the-shared-convention.md).

1. Header `<type>(<scope>)!: <subject>`, max 100 characters.
2. Types: `feat fix perf refactor docs test build ci chore revert style deps release ops content
   ux seo`.
3. Scope is optional and lower case: `a-z 0-9 . _ / , -`. Several scopes: `fix(dap,eink-ui): ...`.
   Common scopes: `dap`, `board-h7a3`, `eink-ui`, `epd`, `hardware`, `xtask`, `ci`, `agents`.
4. `!` before the colon (or a `BREAKING CHANGE:` footer) marks a breaking change.
5. The subject is not empty, has no final `.`, and is not ALL CAPS. Any other case is fine, so
   `ADRs`, `USB` or `SSD1677` may come first. Write it in the imperative ("add", not "added").
6. One blank line before the body. Body lines have no length limit (logs and URLs are fine).
7. An issue key goes in a footer when there is one: `Refs: KEY-12`.
8. **No AI attribution.** No `Co-Authored-By:` naming an AI tool, no "Generated with ..." line.
   Co-author lines for real people are fine.
9. Always valid: git's own `Merge ...` and `Revert "..."`, and `fixup!` / `squash!` commits.
10. One logical change per commit. Never `--no-verify`.

## Pull requests

1. The PR title is a valid commit header (above), max 90 characters, so the squash commit
   (`<title> (#<n>)`) stays within 100.
2. A trailing issue key in parentheses is optional: `feat(dap): add gapless (KEY-12)`. Outside
   contributors leave it out. CI runs the title check with `KEY_OPTIONAL=1`.
3. Keep a PR to one change. Say what you did and why; for a bug, how to reproduce it.
4. Write the body as short numbered points: Context, Change, Proof (commands and results), Not
   done.
5. Before you ask for a merge: `git diff --stat origin/main...HEAD` shows only the intended
   files, and every required check is green ([gates.md](gates.md)).
6. **Merge by squash only.** The commit on `main` is `<PR title> (#<n>)`.
7. A person merges. Agents never merge.

## How the convention is checked

1. `xtask/src/commit_msg.rs` is the one checker (pure Rust, same result on every OS).
2. `commit-msg` hook: `cargo xtask check-commit-msg <file>`.
3. CI `PR - Title`: `cargo xtask check-pr-title "<title>"` (job `conventional + clean`).
4. CI `CI - Guardrails`: every PR commit (`cargo xtask check-commits origin/main..HEAD`), and
   every header that lands on `main` (`cargo xtask check-main <before>..HEAD`).
5. `docs/guardrails/commit-vectors.json` holds the 53 shared cases, byte-identical to the
   maintainers' shared copy. The checker must accept every `valid` case and reject every
   `invalid` one: `cargo xtask commit-vectors` (pre-push + CI) and ADR 0021's test. Do not edit
   the cases here.
