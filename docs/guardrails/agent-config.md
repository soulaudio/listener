# Agent config — skills, MCP servers, plugins, hooks

Decision: [ADR 0022](../adr/0022-agent-config-lives-in-the-repo.md). Everything a coding agent
needs is a file in this repo. A machine provides only programs and secrets.

## What lives where

1. `CLAUDE.md` is exactly `@AGENTS.md`. `AGENTS.md` routes to `docs/guardrails/*.md`.
   `hardware/AGENTS.md` is the detailed guide for `hardware/`.
2. Skills: `.claude/skills/<name>/SKILL.md`, front matter `name` (= directory) and
   `description`. Today: `atopile` (hardware design) and `embedded-debugger` (probe-rs
   flash/debug/RTT through the MCP server or its CLI).
3. MCP servers: `.mcp.json`. Today: `embedded-debugger` (`embedded-debugger-mcp serve`) and
   `stm32-docs` (`uvx --from git+...@<short commit>`). Neither needs a secret.
4. Hooks and LSP plugins: `.claude/settings.json`. It enables only
   `rust-analyzer-lsp@claude-plugins-official`. Git hooks are in `lefthook.yml`
   ([gates.md](gates.md)).
5. Machine needs: `.claude/requires.yaml` (programs, env vars, capabilities). The `embedded`
   capability brings `probe-rs`, `embedded-debugger-mcp` and `uvx`; only hardware work needs it.
6. Personal overrides: `.claude/settings.local.json`. It is git-ignored. Never commit it.

## Rules

1. Secrets appear only as `${VAR}` (or `${VAR:-default}`) in `.mcp.json`. Never a literal token,
   key or `user:pass@` URL.
2. Every `.mcp.json` `command` is in `requires.yaml` `programs`. Every `${VAR}` without a default
   is in `requires.yaml` `env`.
3. Remote MCP sources are pinned to a commit SHA of at least 12 hex digits
   (`git+https://...@<sha>`; the full 40 trips the shared secret scanner), and install commands
   in docs use `--rev <sha>`. Bump them deliberately.
4. `enabledPlugins` holds only `*-lsp@claude-plugins-official`. Anything else a plugin would
   give (skills, commands, MCP servers) is added as files.
5. Never add `extraKnownMarketplaces`, `enableAllProjectMcpServers` or `bypassPermissions`.
6. Do not install skills machine-wide for this repo (for example with
   `embedded-debugger-mcp skill install`); the repo copy is the one to keep current.
7. No personal paths, hostnames, accounts or secrets in a skill, agent or hook. This repo is
   public.
8. Add a skill only when this repo really uses it: every skill description loads into every
   session.

## The check

1. `scripts/guardrails/agent-config-check.py` is a vendored copy of the maintainers' shared
   checker. Do not edit it here; re-copy it when the standard changes.
2. It runs in pre-push (`agent-config` in `lefthook.yml`) and in CI (`CI - Guardrails`).
3. Run it by hand: `python3 scripts/guardrails/agent-config-check.py .`
4. ADR 0022's test (`dap/arch-tests/tests/adr_0022_agent_config.rs`) also checks `CLAUDE.md`,
   the plugin list, the `.gitignore` entry, the MCP commit pins and the wiring.
