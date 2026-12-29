//! ADR 0022: agent config lives in the repo (docs/guardrails/agent-config.md).

use dap_arch_tests::adr::AGENT_CONFIG as ADR;
use dap_arch_tests::wiring;

#[test]
fn adr_0022_claude_md_routes_to_agents_md() {
    assert_eq!(
        wiring::read(&ADR, "CLAUDE.md").trim(),
        "@AGENTS.md",
        "CLAUDE.md must be exactly `@AGENTS.md`. {}",
        ADR.see()
    );
    let agents = wiring::read(&ADR, "AGENTS.md");
    assert!(
        agents.contains("docs/guardrails/") && agents.contains("docs/adr/"),
        "AGENTS.md must route to docs/guardrails/ and docs/adr/. {}",
        ADR.see()
    );
}

#[test]
fn adr_0022_settings_enable_only_lsp_plugins() {
    let settings: serde_json::Value =
        serde_json::from_str(&wiring::read(&ADR, ".claude/settings.json"))
            .unwrap_or_else(|e| panic!(".claude/settings.json is not JSON: {e}. {}", ADR.see()));
    let obj = settings.as_object().expect("settings.json is an object");
    let extra: Vec<&String> = obj
        .keys()
        .filter(|k| !["hooks", "enabledPlugins", "env"].contains(&k.as_str()))
        .collect();
    assert!(
        extra.is_empty(),
        "settings.json may hold only hooks, enabledPlugins, env; found {extra:?}. {}",
        ADR.see()
    );
    let plugins = obj
        .get("enabledPlugins")
        .and_then(|p| p.as_object())
        .unwrap_or_else(|| panic!("settings.json must set enabledPlugins. {}", ADR.see()));
    let bad: Vec<&String> = plugins
        .keys()
        .filter(|k| !k.ends_with("-lsp@claude-plugins-official"))
        .collect();
    assert!(
        bad.is_empty(),
        "only *-lsp@claude-plugins-official plugins are allowed, found {bad:?}. {}",
        ADR.see()
    );
    assert_eq!(
        plugins.get("rust-analyzer-lsp@claude-plugins-official"),
        Some(&serde_json::Value::Bool(true)),
        "rust-analyzer-lsp must be enabled. {}",
        ADR.see()
    );
    let gitignore = wiring::read(&ADR, ".gitignore");
    let lines: Vec<&str> = gitignore.lines().map(str::trim).collect();
    assert!(
        lines.contains(&".claude/settings.local.json")
            && !lines
                .iter()
                .any(|l| matches!(*l, "/.claude/" | ".claude/" | "/.claude" | ".claude")),
        ".gitignore must ignore .claude/settings.local.json, not the whole .claude/. {}",
        ADR.see()
    );
}

#[test]
fn adr_0022_mcp_sources_are_pinned() {
    let mcp: serde_json::Value = serde_json::from_str(&wiring::read(&ADR, ".mcp.json"))
        .unwrap_or_else(|e| panic!(".mcp.json is not JSON: {e}. {}", ADR.see()));
    for (name, server) in mcp["mcpServers"].as_object().into_iter().flatten() {
        for arg in server["args"].as_array().into_iter().flatten() {
            let arg = arg.as_str().unwrap_or("");
            if let Some(url) = arg.strip_prefix("git+") {
                let rev = url.rsplit_once('@').map(|(_, r)| r).unwrap_or("");
                // A commit SHA, at least 12 hex digits. The full 40 would trip the
                // shared secret scanner (agent-config-check.py); 12 is unambiguous.
                assert!(
                    (12..=40).contains(&rev.len()) && rev.bytes().all(|b| b.is_ascii_hexdigit()),
                    ".mcp.json server `{name}` installs `{arg}` without a commit pin. {}",
                    ADR.see()
                );
            }
        }
    }
}

#[test]
fn adr_0022_the_vendored_checker_runs_in_hooks_and_ci() {
    let checker = "scripts/guardrails/agent-config-check.py";
    for f in [checker, ".claude/requires.yaml"] {
        assert!(
            wiring::repo_root().join(f).is_file(),
            "{f} is missing. {}",
            ADR.see()
        );
    }
    for f in ["lefthook.yml", ".github/workflows/ci-guardrails.yml"] {
        wiring::assert_contains(&ADR, f, checker, "the agent-config check");
    }
}
