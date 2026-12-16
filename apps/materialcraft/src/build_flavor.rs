//! Build-time channel is distinct from a launch selector. A runtime environment cannot promote a stable build.

pub use craft_nightly::BuildFlavor;

pub const COMPILED: BuildFlavor = if cfg!(materialcraft_nightly_v1) { BuildFlavor::NightlyV1 } else { BuildFlavor::Stable };

/// The packaging/version probe must work even when no profile location can be resolved.
pub fn version_query(args: &[std::ffi::OsString]) -> bool {
    matches!(args, [arg] if arg == "--version" || arg == "-V")
}

pub fn needs_native_error(flavor: BuildFlavor, desktop_session: bool) -> bool {
    desktop_session && flavor == BuildFlavor::NightlyV1
}

pub fn version(flavor: BuildFlavor, stable: &str) -> String {
    match flavor {
        BuildFlavor::Stable => stable.to_owned(),
        BuildFlavor::NightlyV1 => format!("{stable} (nightly-v1)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_version_queries_are_unambiguous() {
        assert!(super::version_query(&["--version".into()]));
        assert!(super::version_query(&["-V".into()]));
        assert!(!super::version_query(&["--".into(), "--version".into()]));
        assert!(!super::version_query(&["--version".into(), "example".into()]));
    }

    #[test]
    fn only_a_nightly_desktop_refusal_requests_a_native_dialog() {
        assert!(needs_native_error(BuildFlavor::NightlyV1, true));
        assert!(!needs_native_error(BuildFlavor::NightlyV1, false));
        assert!(!needs_native_error(BuildFlavor::Stable, true));
        assert!(!needs_native_error(BuildFlavor::Stable, false));
    }

    #[test]
    fn nightly_build_self_isolates_on_direct_launch_without_launcher_flags() {
        let expected = craft_nightly::canonical_profile_root(crate::profile_root::APP_ID).unwrap();
        let launch = crate::launch_profile::parse_startup(BuildFlavor::NightlyV1, Vec::new()).unwrap();
        assert_eq!(launch.profile, craft_nightly::Profile::NightlyV1(expected));
        assert!(launch.passthrough_args.is_empty());
    }

    #[test]
    fn stable_flavor_rejects_nightly_flags_while_nightly_accepts_them() {
        let root = if cfg!(windows) { r"C:\NightlyData\profiles\materialcraft" } else { "/nightly-data/profiles/materialcraft" };
        let nightly_args = craft_nightly::launch_arguments(std::path::Path::new(root), &[]);

        let stable = crate::launch_profile::parse_startup(BuildFlavor::Stable, Vec::new()).unwrap();
        assert_eq!(stable.profile, craft_nightly::Profile::Stable);

        let stable_with_flags = crate::launch_profile::parse_startup(BuildFlavor::Stable, nightly_args.clone());
        assert!(matches!(stable_with_flags, Err(craft_nightly::ProfileError::NightlyFlagsInStableBuild)));

        let nightly = crate::launch_profile::parse_startup(BuildFlavor::NightlyV1, nightly_args).unwrap();
        assert_eq!(nightly.profile, craft_nightly::Profile::NightlyV1(std::path::PathBuf::from(root)));
    }

    #[test]
    fn nightly_version_format_is_unambiguous() {
        assert_eq!(version(BuildFlavor::Stable, "0.4.1"), "0.4.1");
        assert_eq!(version(BuildFlavor::NightlyV1, "0.4.1"), "0.4.1 (nightly-v1)");
    }
}
