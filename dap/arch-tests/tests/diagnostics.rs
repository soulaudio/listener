//! Diagnostic-code registry discipline (soulaudio/listener healthcheck UX) as
//! fitness functions. The registry (`dap_core::diagnostics`) is what the Soul
//! Audio Player companion app and support docs key on, so these guard the
//! properties that keep it trustworthy: codes are unique, well-formed, internally
//! consistent, documented, and — above all — **stable/append-only**.

use std::collections::BTreeSet;

use dap_core::diagnostics::{Code, ALL_CODES};

/// Every code string is unique — a collision would make two different faults
/// indistinguishable to the companion app.
#[test]
fn code_strings_are_unique() {
    let mut seen = BTreeSet::new();
    for &c in ALL_CODES {
        assert!(
            seen.insert(c.as_str()),
            "duplicate diagnostic code string {} ({c:?})",
            c.as_str()
        );
    }
}

/// Every code matches the `E-<DOM>-<NN>` shape: `E`, a 3-letter uppercase domain,
/// and a 2-digit number (the OBD-II-style readable form the UI shows).
#[test]
fn code_strings_are_well_formed() {
    for &c in ALL_CODES {
        let s = c.as_str();
        let parts: Vec<&str> = s.split('-').collect();
        assert_eq!(parts.len(), 3, "{s}: expected E-<DOM>-<NN>");
        assert_eq!(parts[0], "E", "{s}: must start with `E-`");
        assert!(
            parts[1].len() == 3 && parts[1].chars().all(|ch| ch.is_ascii_uppercase()),
            "{s}: domain segment must be 3 uppercase letters"
        );
        assert!(
            parts[2].len() == 2 && parts[2].chars().all(|ch| ch.is_ascii_digit()),
            "{s}: number segment must be 2 digits"
        );
    }
}

/// A code's domain segment equals its declared [`Domain`](dap_core::diagnostics::Domain)
/// tag — the string and the structured metadata can't drift apart.
#[test]
fn code_domain_segment_matches_declared_domain() {
    for &c in ALL_CODES {
        let info = c.info();
        let seg = info.code.split('-').nth(1).expect("E-<DOM>-<NN>");
        assert_eq!(
            seg,
            info.domain.tag(),
            "{}: domain segment must equal the declared domain tag",
            info.code
        );
    }
}

/// Every code carries a non-empty human title (used in the SD report + app).
#[test]
fn code_titles_are_nonempty() {
    for &c in ALL_CODES {
        assert!(!c.title().is_empty(), "{c:?} has an empty title");
    }
}

/// **Stability snapshot.** These codes have shipped — never renumber or repurpose
/// one; the companion app and support docs key on the string. Adding a fault means
/// a new variant with a new code *and* a new row here; changing an existing string
/// must be a deliberate edit. The length check catches a variant added to
/// `ALL_CODES` without being pinned here.
#[test]
fn codes_are_stable_and_append_only() {
    let snapshot: &[(Code, &str)] = &[
        (Code::StorageRootReadFailed, "E-STO-01"),
        (Code::DecodeOpenFailed, "E-DEC-01"),
        (Code::DecodeReadFailed, "E-DEC-02"),
        (Code::DecodeEmptyRead, "E-DEC-03"),
    ];
    for &(code, expected) in snapshot {
        assert_eq!(
            code.as_str(),
            expected,
            "diagnostic code {code:?} changed string — append a new code, never renumber"
        );
    }
    assert_eq!(
        ALL_CODES.len(),
        snapshot.len(),
        "a Code was added or removed — update this append-only snapshot to match ALL_CODES"
    );
}
