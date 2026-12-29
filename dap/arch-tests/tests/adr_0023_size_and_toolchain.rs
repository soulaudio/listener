//! ADR 0023: size limits (with a shrink-only baseline) and the toolchain pin.

use dap_arch_tests::adr::SIZE_AND_TOOLCHAIN as ADR;
use dap_arch_tests::wiring;
use std::collections::BTreeMap;
use std::process::Command;

const CODE_LIMIT: usize = 400;
const AGENTS_LIMIT: usize = 40;
const GUARDRAIL_LIMIT: usize = 150;
const CODE_EXT: &[&str] = &[
    "rs", "py", "sh", "c", "cpp", "h", "toml", "yml", "yaml", "ps1",
];

fn tracked_files() -> Vec<String> {
    let out = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(wiring::repo_root())
        .output()
        .unwrap_or_else(|e| panic!("the size check needs git: {e}. {}", ADR.see()));
    assert!(out.status.success(), "git ls-files failed. {}", ADR.see());
    String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

fn baseline() -> BTreeMap<String, usize> {
    let text = wiring::read(&ADR, "docs/guardrails/size-baseline.json");
    let v: serde_json::Value = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("size-baseline.json is not JSON: {e}. {}", ADR.see()));
    v["files"]
        .as_object()
        .unwrap_or_else(|| panic!("size-baseline.json needs a `files` object. {}", ADR.see()))
        .iter()
        .map(|(k, n)| (k.clone(), n.as_u64().unwrap_or(0) as usize))
        .collect()
}

#[test]
fn adr_0023_code_files_fit_or_only_shrink() {
    let root = wiring::repo_root();
    let base = baseline();
    let mut problems = Vec::new();
    let mut seen = BTreeMap::new();
    for f in tracked_files() {
        let ext = f.rsplit('.').next().unwrap_or("");
        if !CODE_EXT.contains(&ext) {
            continue;
        }
        // Deleted in the work tree (not yet committed) or not UTF-8: skip.
        let Ok(text) = std::fs::read_to_string(root.join(&f)) else {
            continue;
        };
        if text.starts_with("// @generated") {
            continue;
        }
        let n = text.lines().count();
        seen.insert(f.clone(), n);
        match base.get(&f) {
            Some(&max) if n > max => {
                problems.push(format!("{f}: {n} lines, baseline {max} (may only shrink)"));
            }
            None if n > CODE_LIMIT => problems.push(format!("{f}: {n} lines (max {CODE_LIMIT})")),
            _ => {}
        }
    }
    for f in base.keys() {
        match seen.get(f) {
            None => problems.push(format!("{f}: in the baseline but gone; remove the entry")),
            Some(&n) if n <= CODE_LIMIT => {
                problems.push(format!(
                    "{f}: now {n} lines, fits; remove the baseline entry"
                ));
            }
            _ => {}
        }
    }
    assert!(
        problems.is_empty(),
        "size limits (docs/guardrails/size-baseline.json):\n  {}\n{}",
        problems.join("\n  "),
        ADR.see()
    );
}

#[test]
fn adr_0023_router_and_guardrail_docs_fit() {
    let mut problems = Vec::new();
    let agents = wiring::read(&ADR, "AGENTS.md").lines().count();
    if agents > AGENTS_LIMIT {
        problems.push(format!("AGENTS.md: {agents} lines (max {AGENTS_LIMIT})"));
    }
    let dir = wiring::repo_root().join("docs/guardrails");
    for e in std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("docs/guardrails is missing: {e}. {}", ADR.see()))
        .flatten()
    {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) == Some("md") {
            let n = std::fs::read_to_string(&p)
                .unwrap_or_default()
                .lines()
                .count();
            if n > GUARDRAIL_LIMIT {
                problems.push(format!(
                    "{}: {n} lines (max {GUARDRAIL_LIMIT})",
                    p.display()
                ));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "doc size limits:\n  {}\n{}",
        problems.join("\n  "),
        ADR.see()
    );
}

/// The `channel = "..."` value of a rust-toolchain.toml.
fn channel_of(rel: &str) -> String {
    wiring::read(&ADR, rel)
        .lines()
        .find_map(|l| l.trim().strip_prefix("channel = "))
        .map(|v| v.trim_matches('"').to_owned())
        .unwrap_or_default()
}

#[test]
fn adr_0023_the_toolchain_is_pinned_exactly() {
    let pin = channel_of("rust-toolchain.toml");
    let parts: Vec<&str> = pin.split('.').collect();
    assert!(
        parts.len() == 3
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())),
        "rust-toolchain.toml must pin an exact X.Y.Z channel, found {pin:?}. {}",
        ADR.see()
    );
    // The measured stack probe keeps its own pin (see that file).
    let probe_pin = channel_of("tools/mcu-stackprobe/rust-toolchain.toml");

    let mut problems = Vec::new();
    let (mut nightly, mut probe) = (0, 0);
    let dir = wiring::repo_root().join(".github/workflows");
    for e in std::fs::read_dir(&dir)
        .expect(".github/workflows")
        .flatten()
    {
        let name = e.file_name().to_string_lossy().into_owned();
        // The release workflow is left as it is; the root pin governs its
        // cargo runs anyway (rustup reads rust-toolchain.toml).
        if name == "cd-firmware.yml" {
            continue;
        }
        let text = std::fs::read_to_string(e.path()).unwrap_or_default();
        for line in text.lines().filter(|l| !l.trim_start().starts_with('#')) {
            let Some(v) = line.split("dtolnay/rust-toolchain@").nth(1) else {
                continue;
            };
            let v = v.split_whitespace().next().unwrap_or("");
            match v {
                _ if v == pin => {}
                _ if v == probe_pin => probe += 1,
                "nightly" => nightly += 1,
                _ => problems.push(format!(
                    "{name}: `dtolnay/rust-toolchain@{v}` (pin is {pin})"
                )),
            }
        }
        for bad in ["rustup toolchain install", "rustup default"] {
            if text.contains(bad) {
                problems.push(format!("{name}: `{bad}` selects another toolchain"));
            }
        }
        let plus = text.match_indices("cargo +").any(|(i, m)| {
            text[i + m.len()..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphanumeric())
        });
        if plus {
            problems.push(format!(
                "{name}: `cargo +<toolchain>` selects another toolchain"
            ));
        }
        if text.contains("RUSTUP_TOOLCHAIN") {
            problems.push(format!("{name}: RUSTUP_TOOLCHAIN overrides the pin"));
        }
    }
    if nightly > 1 {
        problems.push(format!(
            "{nightly} nightly installs; only the static stack gate may use nightly"
        ));
    }
    if probe > 1 {
        problems.push(format!(
            "{probe} installs of the stack-probe pin; only its QEMU job may use it"
        ));
    }
    assert!(
        problems.is_empty(),
        "the toolchain pin:\n  {}\n{}",
        problems.join("\n  "),
        ADR.see()
    );
}
