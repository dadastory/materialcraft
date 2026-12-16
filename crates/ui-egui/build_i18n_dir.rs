//! The craft-i18n checkout the build script hands craft-i18n-build, shared with the crate's tests.

use std::ffi::OsString;
use std::path::PathBuf;

/// An existing relative `CRAFT_I18N_DIR`, made absolute against the directory the build script runs in (the package
/// directory). craft-i18n-build embeds each catalog with `include_str!` on its path as given, which would resolve a
/// relative path against the generated file under `OUT_DIR`, so it refuses one. `None` leaves the variable to
/// craft-i18n-build: unset or empty (the app's own catalogs only), absolute, or naming nothing (its warning says why).
pub fn checkout_dir(var: Option<OsString>) -> Option<PathBuf> {
    let dir = PathBuf::from(var.filter(|dir| !dir.is_empty())?);
    // `absolute`, not `canonicalize`: on Windows the latter gives a `\\?\` path `include_str!` can't read.
    (dir.is_relative() && dir.is_dir()).then(|| std::path::absolute(&dir).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::checkout_dir;

    /// Guards a relative `CRAFT_I18N_DIR` (review on #347): an existing one becomes absolute, so the generated
    /// `include_str!` finds its catalogs; an unset, empty, absolute or missing one is left to craft-i18n-build.
    #[test]
    fn an_existing_relative_checkout_becomes_absolute() {
        // Tests, like build scripts, run in the package directory, which has `locales/`.
        let dir = checkout_dir(Some("locales".into())).expect("an existing relative folder");
        assert!(dir.is_absolute() && dir.ends_with("locales") && dir.is_dir(), "{}", dir.display());
        assert_eq!(checkout_dir(None), None);
        assert_eq!(checkout_dir(Some("".into())), None);
        assert_eq!(checkout_dir(Some(dir.clone().into_os_string())), None, "an absolute path is used as it is");
        assert_eq!(checkout_dir(Some("no-such-checkout".into())), None);
    }
}
