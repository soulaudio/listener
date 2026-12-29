# ADR 0022: Agent config lives in the repo

- Status: Accepted
- Date: 2026-12-29
- Enforced by: `adr_0022_claude_md_routes_to_agents_md`, `adr_0022_settings_enable_only_lsp_plugins`, `adr_0022_the_vendored_checker_runs_in_hooks_and_ci` (`dap/arch-tests/tests/adr_0022_agent_config.rs`)

## Context

Coding agents (and people using them) need the same setup on every machine:
the same router file, skills, MCP servers and hooks. Setup that lives only on
one machine (a skill under a home directory, a plugin installed by hand) is
invisible to review and missing on the next machine. The embedded-debugger
skill was such a machine-level file.

## Decision

1. `CLAUDE.md` is exactly `@AGENTS.md`. `AGENTS.md` is a router (max 40 lines)
   to `docs/guardrails/*.md` and `docs/adr/`.
2. Skills live in `.claude/skills/<name>/SKILL.md` (front matter `name` equals
   the directory, plus a `description`). No personal paths or secrets.
3. `.mcp.json` holds the MCP servers; secrets only as `${VAR}`. Every command it
   runs, and every program the hooks need, is listed in `.claude/requires.yaml`.
   Remote sources are pinned to a commit SHA (12+ hex digits).
4. `.claude/settings.json` holds only hooks, `env` without secrets, and
   `*-lsp@claude-plugins-official` plugins. No marketplaces, no
   `enableAllProjectMcpServers`, no `bypassPermissions`.
   `.claude/settings.local.json` is git-ignored.
5. `scripts/guardrails/agent-config-check.py` is vendored byte-identical from
   the shared standard and runs in pre-push and CI.

## Consequences

A new machine needs only the programs in `requires.yaml`. Changing agent setup
is a reviewed PR. Hardware-touching MCP servers stay opt-in per user: Claude
Code asks once per server.
