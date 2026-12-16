use super::{FontRef, ui_font_stack};
use craft_theme::AppSizes;

/// A path or value the framework rejects makes the app's metrics fall back to the size set's without a word at run
/// time; this fails instead.
#[test]
fn app_sizes_parse() {
    let sizes = AppSizes::parse(include_bytes!("sizes.json")).expect("sizes.json is a valid size block");
    assert!(!sizes.is_empty());
}

/// Every family a type role draws with reaches the Phosphor faces, so an icon glyph in a heading (a function node's
/// symbol) draws the icon, not a missing-glyph box.
#[test]
fn every_text_family_draws_the_icon_glyphs() {
    let stack = ui_font_stack();
    let icons: Vec<String> = crate::theme::icon_faces().into_keys().collect();
    for family in [FontRef::proportional(), FontRef::named(craft_ui::fonts::SEMIBOLD)] {
        let chain = stack.chain(&family);
        assert!(!chain.is_empty(), "{family:?} has faces");
        assert!(icons.iter().all(|icon| chain.contains(icon)), "{family:?} reaches the icon faces: {chain:?}");
    }
}
