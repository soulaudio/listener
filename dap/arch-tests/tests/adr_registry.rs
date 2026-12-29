//! The ADR system's own fitness functions: the constants in
//! `dap_arch_tests::adr` are well-formed, and they stay in 1:1 agreement with
//! the `docs/adr/` corpus, the README index, and the shell sidecar.
//!
//! Text-only (no embedded toolchain, no network) — mirrors `hardware_slices.rs`.

use dap_arch_tests::adr;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root resolves from dap/arch-tests")
}

#[test]
fn adr_constants_are_well_formed() {
    assert!(!adr::ALL.is_empty(), "no ADRs registered");
    let mut ids = std::collections::BTreeSet::new();
    let mut slugs = std::collections::BTreeSet::new();
    for a in adr::ALL {
        assert_eq!(a.id.len(), 4, "ADR id must be 4 digits: {:?}", a.id);
        assert!(
            a.id.chars().all(|c| c.is_ascii_digit()),
            "ADR id not numeric: {:?}",
            a.id
        );
        assert!(ids.insert(a.id), "duplicate ADR id {}", a.id);
        assert!(slugs.insert(a.slug), "duplicate ADR slug {}", a.slug);
        assert_eq!(a.path(), format!("docs/adr/{}-{}.md", a.id, a.slug));
        assert!(
            a.see().contains(a.id) && a.see().contains("docs/adr/"),
            "see() must name the id and the path: {:?}",
            a.see()
        );
    }
}

#[test]
fn every_adr_is_registered() {
    let root = repo_root();
    let dir = root.join("docs/adr");

    // 1. corpus <-> table 1:1, and each const's file exists.
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .expect("docs/adr exists")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".md") && n != "README.md")
        .collect();
    files.sort();
    let mut expected: Vec<String> = adr::ALL
        .iter()
        .map(|a| format!("{}-{}.md", a.id, a.slug))
        .collect();
    expected.sort();
    assert_eq!(
        files, expected,
        "docs/adr/*.md and adr::ALL disagree (left = on disk, right = registered)"
    );
    for a in adr::ALL {
        assert!(root.join(a.path()).is_file(), "missing {}", a.path());
    }

    // 2. each ADR names an enforcer (a backticked test/file, or `convention`).
    for a in adr::ALL {
        let body = std::fs::read_to_string(root.join(a.path())).unwrap();
        let line = body
            .lines()
            .find(|l| l.starts_with("- Enforced by:"))
            .unwrap_or("");
        assert!(
            line.contains('`') || line.contains("convention"),
            "ADR {} has no real `Enforced by` line: {:?}",
            a.id,
            line
        );
    }

    // 3. README index lists exactly the registered ADRs.
    let readme = std::fs::read_to_string(dir.join("README.md")).unwrap();
    for a in adr::ALL {
        assert!(
            readme.contains(&format!("{}-{}.md", a.id, a.slug)),
            "README index is missing ADR {}",
            a.id
        );
    }

    // 4. the shell sidecar exists and is current (the shell gates link ADRs
    //    through it, so it must stay in agreement with adr::ALL).
    let sidecar = root.join("tools/adr-paths.sh");
    assert!(
        sidecar.is_file(),
        "tools/adr-paths.sh is missing — the shell gates link ADRs through it"
    );
    let sh = std::fs::read_to_string(&sidecar).unwrap();
    for a in adr::ALL {
        assert!(
            sh.contains(&a.path()),
            "tools/adr-paths.sh is missing {}",
            a.path()
        );
    }
}

/// Every architecture test file under `dap/arch-tests/tests/` as (name, text),
/// without this meta-test itself.
fn arch_test_files() -> Vec<(String, String)> {
    let dir = repo_root().join("dap/arch-tests/tests");
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .expect("dap/arch-tests/tests exists")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("rs"))
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(&p).unwrap())
        })
        .filter(|(n, _)| n != "adr_registry.rs")
        .collect();
    out.sort();
    out
}

/// The `pub const NAME: Adr` identifier of each registered ADR, from adr.rs.
fn adr_const_names() -> Vec<(String, String)> {
    let src = std::fs::read_to_string(repo_root().join("dap/arch-tests/src/adr.rs")).unwrap();
    let mut out = Vec::new();
    let mut name = None;
    for line in src.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("pub const ") {
            name = rest.split(':').next().map(str::to_owned);
        } else if let Some(id) = line.strip_prefix("id: \"") {
            if let Some(n) = name.take() {
                out.push((id.trim_end_matches("\",").to_owned(), n));
            }
        }
    }
    out
}

#[test]
fn every_adr_has_a_test() {
    let consts = adr_const_names();
    assert_eq!(
        consts.len(),
        adr::ALL.len(),
        "could not map every ADR in adr.rs to its const name"
    );
    let tests = arch_test_files();
    let mut missing = Vec::new();
    for (id, name) in consts {
        let cited = tests.iter().any(|(_, text)| {
            // `adr::NAME.see()`, `use ...::adr::NAME as ADR;`, or
            // `use ...::adr::NAME;` followed by `NAME.see()`.
            text.contains("#[test]")
                && (text.contains(&format!("adr::{name}."))
                    || text.contains(&format!("adr::{name} as "))
                    || (text.contains(&format!("adr::{name};"))
                        && text.contains(&format!("{name}.see()"))))
        });
        if !cited {
            missing.push(format!("ADR {id} (adr::{name})"));
        }
    }
    assert!(
        missing.is_empty(),
        "every ADR needs an architecture test that cites it through dap_arch_tests::adr \
         (add dap/arch-tests/tests/adr_NNNN_<topic>.rs; see docs/adr/README.md): {missing:?}"
    );
}

#[test]
fn every_adr_has_a_valid_status_on_line_3() {
    let mut bad = Vec::new();
    for a in adr::ALL {
        let body = std::fs::read_to_string(repo_root().join(a.path())).unwrap();
        let line = body.lines().nth(2).unwrap_or("").trim_end();
        let status = line.strip_prefix("- Status: ").unwrap_or("");
        let superseded = status
            .strip_prefix("Superseded by ADR-")
            .or_else(|| status.strip_prefix("Superseded by ADR "))
            .is_some_and(|n| n.len() == 4 && n.bytes().all(|b| b.is_ascii_digit()));
        if !(["Proposed", "Accepted", "Deprecated"].contains(&status) || superseded) {
            bad.push(format!("{}: line 3 is {line:?}", a.path()));
        }
    }
    assert!(
        bad.is_empty(),
        "line 3 of an ADR must be `- Status: Proposed|Accepted|Deprecated|Superseded by \
         ADR-NNNN` (docs/adr/README.md):\n  {}",
        bad.join("\n  ")
    );
}

#[test]
fn the_index_links_no_missing_adr() {
    let readme = std::fs::read_to_string(repo_root().join("docs/adr/README.md")).unwrap();
    let known: Vec<String> = adr::ALL
        .iter()
        .map(|a| format!("{}-{}.md", a.id, a.slug))
        .collect();
    let dangling: Vec<&str> = readme
        .split("](")
        .skip(1)
        .filter_map(|l| l.split(')').next())
        .filter(|t| t.len() > 5 && t[..4].bytes().all(|b| b.is_ascii_digit()) && t.ends_with(".md"))
        .filter(|t| !known.iter().any(|k| k == t))
        .collect();
    assert!(
        dangling.is_empty(),
        "docs/adr/README.md links ADRs that do not exist: {dangling:?}"
    );
}

#[test]
fn no_architecture_test_is_empty_or_ignored() {
    let ignore_attr = concat!("#[", "ignore");
    let mut bad = Vec::new();
    for (name, text) in arch_test_files() {
        if text.contains(ignore_attr) {
            bad.push(format!("{name}: has an ignored test"));
        }
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        for (i, l) in lines.iter().enumerate() {
            if *l == "#[test]" {
                let sig = lines.get(i + 1).copied().unwrap_or("");
                let next = lines.get(i + 2).copied().unwrap_or("");
                if sig.ends_with("{}") || (sig.ends_with('{') && next == "}") {
                    bad.push(format!("{name}: empty test `{sig}`"));
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "architecture tests must not be empty or ignored (docs/adr/README.md):\n  {}",
        bad.join("\n  ")
    );
}
