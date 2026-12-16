//! What leaves the 3D view: the rendered frame as a file or on the clipboard, the shown mesh as
//! an OBJ file, and the view's state as a file to load again later

use crate::MaterialCraftApp;
use crate::i18n::{tr, trf};
use craft_ui::runtime::commands::{ClipItem, ClipboardHandle};

mod destination;
#[cfg(not(target_arch = "wasm32"))]
mod render_export;

use destination::Destination;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use render_export::RenderExport;

use super::view3d_state::FramePixels;

#[cfg(not(target_arch = "wasm32"))]
use materialcraft_render::gpu_viewport::ViewportFrame;

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn read_gpu(frame: &ViewportFrame) -> Result<FramePixels, &'static str> {
    let pixels = frame.read_rgba8().ok_or("The 3D view could not be read from the GPU. Please try again.")?;
    Ok((frame.size[0], frame.size[1], std::sync::Arc::new(pixels)))
}

/// Pin the texture that was on screen at the click. A newer render can use another texture.
fn export(app: &mut MaterialCraftApp, ctx: &egui::Context, destination: Destination) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if app.render_export.is_some() {
            app.toast(tr("The previous render export is still in progress"), true);
            return;
        }

        if let Some(frame) = app.view3d.gpu.as_ref().and_then(super::gpu_view::GpuView::displayed_frame).cloned() {
            let (send, result) = std::sync::mpsc::channel();
            let (wake, viewport) = (ctx.clone(), ctx.viewport_id());
            let worker = std::thread::Builder::new().name("materialcraft-render-export".into()).spawn(move || {
                let _ = send.send(read_gpu(&frame));
                wake.request_repaint_of(viewport);
            });
            if worker.is_ok() {
                app.render_export = Some(RenderExport { destination, result });
            } else {
                app.toast(tr("The render export could not start. Please try again."), true);
            }
            return;
        }
    }
    if let Some(frame) = app.view3d.shown.clone() {
        deliver(app, ctx, destination, frame);
    }
}

/// Poll from the window's frame loop, including while the 3D panel is hidden.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn poll_render(app: &mut MaterialCraftApp, ctx: &egui::Context) {
    use std::sync::mpsc::TryRecvError;

    let Some(export) = app.render_export.take() else { return };
    if matches!(export.destination, Destination::File(_)) && crate::native_dialogs::pending(app) {
        app.render_export = Some(export);
        return;
    }

    match export.result.try_recv() {
        Ok(Ok(frame)) => deliver(app, ctx, export.destination, frame),
        Ok(Err(message)) => app.toast(tr(message), true),
        Err(TryRecvError::Disconnected) => app.toast(tr("The render export stopped. Please try again."), true),
        Err(TryRecvError::Empty) => app.render_export = Some(export),
    }
}

fn deliver(app: &mut MaterialCraftApp, ctx: &egui::Context, destination: Destination, frame: FramePixels) {
    match destination {
        Destination::Clipboard => copy_pixels(app, ctx, frame),
        #[cfg(not(target_arch = "wasm32"))]
        Destination::File(name) => save_pixels(app, name, frame),
    }
}

/// Put the shown frame on the clipboard
pub(super) fn copy_render(app: &mut MaterialCraftApp, context: &egui::Context) {
    export(app, context, Destination::Clipboard);
}

fn copy_pixels(app: &mut MaterialCraftApp, context: &egui::Context, (width, height, pixels): FramePixels) {
    let image = egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &pixels);
    match ClipboardHandle::of(context).offer(&[ClipItem::Image(std::sync::Arc::new(image))]) {
        Ok(_) => app.toast(tr("Render copied to the clipboard"), false),
        Err(error) => {
            let reason = error.text().map_or_else(|| format!("{error:?}"), |text| tr(text.english).to_string());
            app.toast(trf("The render could not be copied: {reason}", &[("reason", &reason)]), true);
        }
    }
}

/// Ask where to save the shown frame: PNG (the default), OpenEXR or TGA, named after the package
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn save_render(app: &mut MaterialCraftApp, ctx: &egui::Context) {
    let name = render_file_name(&app.session.pkg.name);
    export(app, ctx, Destination::File(name));
}

#[cfg(not(target_arch = "wasm32"))]
fn save_pixels(app: &mut MaterialCraftApp, name: String, frame: FramePixels) {
    let dialog = craft_host::PickRequest::save("export").file_name(name).filter("PNG", &["png"]).filter("OpenEXR", &["exr"]).filter("TGA", &["tga"]);
    crate::native_dialogs::ask(app, dialog, crate::native_dialogs::Then::SaveRender(Box::new(frame)));
}

/// The Save Render dialog's default name: the package name, sanitized, with `-3d.png`
#[cfg(any(not(target_arch = "wasm32"), test))]
pub(crate) fn render_file_name(package: &str) -> String {
    format!("{}-3d.png", materialcraft_engine::formats::safe_file_name(package))
}

/// The browser has no file dialog for a render: the frame goes to the clipboard instead
#[cfg(target_arch = "wasm32")]
pub(super) fn save_render(app: &mut MaterialCraftApp, _: &egui::Context) {
    app.toast(tr("Saving a render needs the desktop app; copy it to the clipboard instead"), true);
}

/// Ask where to save the mesh the view shows, raised by the height output when it is, as an OBJ file
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn export_geometry(app: &mut MaterialCraftApp) {
    let Some(mesh) = displayed_mesh(app) else {
        app.toast(tr("The 3D view has not drawn a mesh yet"), true);
        return;
    };
    let name = format!("{}.obj", materialcraft_engine::formats::safe_file_name(&super::frame::shown_label(app)));
    let dialog = craft_host::PickRequest::save("export").file_name(name).filter("Wavefront OBJ", &["obj"]);
    crate::native_dialogs::ask(app, dialog, crate::native_dialogs::Then::ExportGeometry(mesh));
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn displayed_mesh(app: &MaterialCraftApp) -> Option<std::sync::Arc<materialcraft_engine::geom::Mesh>> {
    app.view3d.shown_scene.as_ref().map(|frame| frame.scene.mesh.clone())
}

/// Ask where to save the view's state
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn save_state(app: &mut MaterialCraftApp) {
    let extension = materialcraft_engine::VIEW_STATE_EXTENSION;
    let dialog = craft_host::PickRequest::save("export").file_name(format!("3d-view.{extension}")).filter(tr("3D view state"), &[extension]);
    crate::native_dialogs::ask(app, dialog, crate::native_dialogs::Then::SaveViewState);
}

/// Ask for a saved state to apply; `with_mesh` also switches to the mesh it was saved with
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn load_state(app: &mut MaterialCraftApp, with_mesh: bool) {
    let dialog = craft_host::PickRequest::open("import").filter(tr("3D view state"), &[materialcraft_engine::VIEW_STATE_EXTENSION]);
    crate::native_dialogs::ask(app, dialog, crate::native_dialogs::Then::LoadViewState { with_mesh });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_deferred_save_keeps_the_requested_pixels_when_the_view_changes() {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), crate::UiState::default());
        let ctx = egui::Context::default();
        let (send, result) = std::sync::mpsc::channel();
        app.render_export = Some(RenderExport { destination: Destination::File(render_file_name("clay")), result });
        poll_render(&mut app, &ctx);
        assert!(app.picks.is_empty());
        app.view3d.shown = Some((1, 1, std::sync::Arc::new(vec![255; 4])));
        let requested = (1, 1, std::sync::Arc::new(vec![0; 4]));
        send.send(Ok(requested.clone())).unwrap();
        poll_render(&mut app, &ctx);
        assert!(app.picks.values().any(|pick| matches!(pick, crate::native_dialogs::Then::SaveRender(frame) if **frame == requested)));
        assert!(app.render_export.is_none());
    }

    #[test]
    fn the_save_render_dialog_defaults_to_the_package_name_as_png() {
        assert_eq!(render_file_name("clay"), "clay-3d.png");
        assert_eq!(render_file_name("My/Studio: clay"), "Studio_ clay-3d.png");
        assert_eq!(render_file_name(""), "resource-3d.png");
    }
}
