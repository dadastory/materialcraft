//! The app's own icon set: the glyphs the app shows that the framework catalog has no meaning for. Each is Phosphor's
//! regular SVG (MIT, `assets/icons/phosphor/LICENSE.txt`), named by its Phosphor file name, which no catalog meaning
//! uses, so none is refused at registration.

use craft_ui::primitives::{AppIcons, register_app_icons};

/// One icon of the set: its Phosphor name and the SVG compiled into the binary.
macro_rules! phosphor {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../assets/icons/phosphor/", $name, ".svg")))),*]
    };
}

/// The app's icons, drawn as drawn (Phosphor regular is a fill set).
pub(crate) static APP_ICONS: AppIcons = AppIcons::new(
    "materialcraft",
    None,
    phosphor![
        "flow-arrow",
        "function",
        "dice-five",
        "checkerboard",
        "circle-half-tilt",
        "bounding-box",
        "sphere",
        "cursor-click",
        "wrench",
        "cube-transparent",
        "cloud-rain",
        "toolbox",
        "path",
        "math-operations",
        "wave-sine",
        "globe-hemisphere-west",
        "hash",
        "dot-outline",
        "sign-in",
        "tree-structure",
        "equals",
        "tree-view",
        "video-camera",
        "lightbulb",
        "sun-horizon",
        "mountains",
        "vector-three",
        "lightbulb-filament",
        "package",
        "corners-out",
        "columns",
        "rows",
        "map-pin",
        "shuffle",
        "wind",
        "arrows-out-line-horizontal",
        "code",
        "waves",
        "sign-out",
    ],
);

/// Registers the app's icons once, before the first pass.
pub(crate) fn register() {
    register_app_icons(&APP_ICONS);
}
