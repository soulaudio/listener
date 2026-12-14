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
