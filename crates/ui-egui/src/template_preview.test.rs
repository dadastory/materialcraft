use super::*;

use std::sync::Arc;

use craft_ui::primitives::{Priority, TextureState, ThumbnailOptions, Thumbnails};

use super::super::{TEMPLATE_STORE, TemplateSource, Thumbs};

fn template_frame(ctx: &egui::Context, draw: impl FnMut(&mut egui::Ui)) {
    let mut frame = ctx.run_ui(Default::default(), draw);
    frame.textures_delta.clear();
}

#[test]
fn clearing_previews_discards_finished_and_queued_template_pictures() {
    let context = egui::Context::default();
    let jobs = Arc::new(craft_host::ManualJobs::new());
    let store = Thumbnails::in_context(&context, TEMPLATE_STORE, ThumbnailOptions::new().lanes(1).jobs(jobs.clone()));
    let mut thumbs = Thumbs::default();
    let source = thumbs.template_source();
    let studio = Arc::downgrade(&source.studio);
    let request = ThumbRequest::exact(16.0, 1.0);
    let keys = ["empty", "pbr"].map(|id| ThumbKey::Template(id.to_owned()));

    template_frame(&context, |ui| {
        for key in &keys {
            assert!(matches!(store.state(ui.ctx(), &source, key, &request, Priority::VISIBLE), TextureState::Loading { .. }));
        }
    });
    drop(source);
    assert!(jobs.run_next(), "finish one thumbnail before Clear");
    assert!(studio.upgrade().is_some_and(|studio| studio.get().is_some()), "the queued card should share the studio");

    thumbs.configure_cache(&context, Default::default(), 1);
    store.hold(true);
    jobs.run_all();

    assert!(studio.upgrade().is_none(), "Clear should release the abandoned studio");
    template_frame(&context, |ui| {
        let source = thumbs.template_source();
        for key in &keys {
            let state = store.state(ui.ctx(), &source, key, &request, Priority::VISIBLE);
            assert!(matches!(state, TextureState::Loading { stand_in: None, waited: None, .. }), "old template work survived Clear");
        }
    });
    assert_eq!(store.cache().statistics(&context).entries, 0);

    store.hold(false);
    let source = thumbs.template_source();
    let replacement = Arc::downgrade(&source.studio);
    template_frame(&context, |ui| {
        for key in &keys {
            assert!(matches!(store.state(ui.ctx(), &source, key, &request, Priority::VISIBLE), TextureState::Loading { .. }));
        }
    });
    drop(source);
    jobs.run_all();

    assert!(replacement.upgrade().is_none(), "finished pictures should not retain the studio");
    template_frame(&context, |ui| {
        let source = thumbs.template_source();
        for key in &keys {
            assert!(matches!(store.state(ui.ctx(), &source, key, &request, Priority::VISIBLE), TextureState::Ready(_)));
        }
    });
}

#[test]
fn suspended_graph_edits_do_not_hold_template_previews() {
    let context = egui::Context::default();
    let jobs = Arc::new(craft_host::ManualJobs::new());
    let store = Thumbnails::in_context(&context, TEMPLATE_STORE, ThumbnailOptions::new().lanes(1).jobs(jobs.clone()));
    let mut app = crate::MaterialCraftApp::headless(materialcraft_engine::new_session(), crate::UiState::default());
    app.cooker.suspended = true;
    app.session.dirty = true;
    let request = ThumbRequest::exact(16.0, 1.0);
    let key = ThumbKey::Template("empty".into());

    template_frame(&context, |ui| {
        app.step(ui.ctx());
        let _ = store.state(ui.ctx(), &app.thumbs.template_source(), &key, &request, Priority::VISIBLE);
    });

    assert!(app.session.dirty && !app.cooker.running(), "the foreground graph should remain suspended");
    assert!(store.waited(&context, &key).is_some(), "the visible template should have a queued preview");
    jobs.run_all();
}

#[test]
fn unchanged_template_skips_the_cook_after_reopening_and_changed_graph_renders_again() {
    let dir = tempfile::tempdir().unwrap();
    let open = || Some(PreviewDiskCache::open(dir.path().to_owned(), PreviewCacheSettings::new(Default::default())));
    let template = || materialcraft_engine::samples::template("atomics", "t", TEMPLATE_COOK_LOG2_SIDE).unwrap();
    let source = TemplatePreview::default();
    let cancel = Cancel::new();

    let first = template_pixels(open(), template(), 8, &cancel, |graph| source.render_template(graph, 8, &cancel)).unwrap();

    let warm = template_pixels(open(), template(), 8, &cancel, |_| panic!("unexpected warm render")).unwrap();
    assert_eq!(warm, first);

    let key = ThumbKey::Template("atomics".into());
    let ThumbRender::Later(render) = TemplateSource.render(&key, &ThumbRequest::exact(8.0, 1.0)) else {
        panic!("missing standalone template render");
    };

    let LoadedPicture::Image(standalone) = render(&cancel).unwrap() else { panic!("missing standalone image") };
    assert_eq!(standalone, ColorImage::from_rgba_unmultiplied([8, 8], &warm));

    let mut changed = template();
    changed.seed += 1;
    let replacement: Vec<u8> = first.iter().map(|byte| !byte).collect();

    let updated = template_pixels(open(), changed, 8, &cancel, |_| Some(replacement.clone())).unwrap();

    assert_eq!(updated, replacement);
    assert_eq!(template_pixels(open(), template(), 8, &cancel, |_| panic!("unchanged entry lost")), Some(first));
}
