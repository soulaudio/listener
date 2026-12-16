//! Logical device identity + build-time firmware version.
//!
//! Pure data + pure functions: `no_std`, no `unsafe`, no embassy, no board or
//! USB-connector knowledge. The board (`board-h7a3`) consumes these to build an
//! `embassy_usb::Config` and to write `device.json`; the host tests + golden
//! gates (`dap-arch-tests`) assert the values.

/// The firmware version: crate semver plus git provenance embedded at build time
/// (see `build.rs`). Git fields are `Option` so a non-git build still works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirmwareVersion {
    pub semver: &'static str,
    pub git_sha: Option<&'static str>,
    pub git_dirty: bool,
    pub git_describe: Option<&'static str>,
    pub build_timestamp: Option<&'static str>,
}

impl FirmwareVersion {
    /// This build's version, read from the env the `build.rs` emitted.
    pub fn current() -> Self {
        Self {
            semver: env!("CARGO_PKG_VERSION"),
            git_sha: option_env!("VERGEN_GIT_SHA"),
            git_dirty: matches!(option_env!("VERGEN_GIT_DIRTY"), Some("true")),
            git_describe: option_env!("VERGEN_GIT_DESCRIBE"),
            build_timestamp: option_env!("VERGEN_BUILD_TIMESTAMP"),
        }
    }
}

/// Write `"{semver}"`, then `"+g{sha}"` if a SHA is present, then `".dirty"` when
/// the tree was dirty — the `+build`-metadata semver form, composed host-side.
pub fn write_full_version(
    v: &FirmwareVersion,
    out: &mut impl core::fmt::Write,
) -> core::fmt::Result {
    out.write_str(v.semver)?;
    if let Some(sha) = v.git_sha {
        out.write_str("+g")?;
        out.write_str(sha)?;
    }
    if v.git_dirty {
        out.write_str(".dirty")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_version_is_the_crate_semver() {
        assert_eq!(FirmwareVersion::current().semver, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn full_version_composes_semver_sha_and_dirty() {
        let v = FirmwareVersion {
            semver: "0.1.0",
            git_sha: Some("9f3a2c1"),
            git_dirty: true,
            git_describe: Some("v0.1.0-0-g9f3a2c1"),
            build_timestamp: Some("2026-12-17T00:00:00.000000000Z"),
        };
        let mut s = heapless::String::<64>::new();
        write_full_version(&v, &mut s).unwrap();
        assert_eq!(s.as_str(), "0.1.0+g9f3a2c1.dirty");
    }

    #[test]
    fn full_version_without_git_is_just_semver() {
        let v = FirmwareVersion {
            semver: "0.1.0",
            git_sha: None,
            git_dirty: false,
            git_describe: None,
            build_timestamp: None,
        };
        let mut s = heapless::String::<64>::new();
        write_full_version(&v, &mut s).unwrap();
        assert_eq!(s.as_str(), "0.1.0");
    }
}
