//! The eframe web runner: canvas lookup, backend selection, the loading screen's startup steps,
//! browser shortcuts the app takes over, and startup errors shown in the page.

use materialcraft_ui_egui::MaterialCraftApp;
use std::cell::{Cell, RefCell};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::*;

thread_local! {
    static GENERATION: Cell<u64> = const { Cell::new(0) };
    static MOUNTING: Cell<bool> = const { Cell::new(false) };
    static DOWNLOAD: RefCell<Option<web_sys::AbortController>> = const { RefCell::new(None) };
    // Install eframe's panic hook once for the lifetime of this module.
    static WEB: eframe::WebRunner = eframe::WebRunner::new();
    static ACTIVE: RefCell<Option<web_sys::HtmlCanvasElement>> = const { RefCell::new(None) };
    static CTX: RefCell<Option<eframe::egui::Context>> = const { RefCell::new(None) };
}

const CANVAS_ID: &str = "materialcraft_canvas";
const LOADING_ID: &str = "materialcraft_loading";
const STATUS_ID: &str = "materialcraft_status";
const PROGRESS_ID: &str = "materialcraft_progress";
/// Where `index.html` copies the SBS library's `resources/`, relative to the page
const LIBRARY_URL: &str = "sbs";
/// How long startup waits for the library files; a response that stalls would otherwise keep the
/// loading screen up for good. Two minutes fits the 14 MB of bitmaps on a slow connection
const LIBRARY_DOWNLOAD_TIMEOUT_MS: i32 = 120_000;

fn canvas() -> Option<web_sys::HtmlCanvasElement> {
    web_sys::window()?.document()?.get_element_by_id(CANVAS_ID)?.dyn_into().ok()
}

fn hosted(canvas: &web_sys::HtmlCanvasElement) -> bool {
    canvas.get_attribute("data-host").as_deref() == Some("page")
}

pub fn start() {
    let Some(target) = canvas().filter(|c| !hosted(c)) else { return };
    eframe::WebLogger::init(log::LevelFilter::Info).ok();
    wasm_bindgen_futures::spawn_local(async move {
        let result = run(target, GENERATION.get()).await;
        if let Some(el) = web_sys::window().and_then(|w| w.document()).and_then(|doc| doc.get_element_by_id(LOADING_ID)) {
            match result {
                Ok(()) => el.remove(),
                Err(e) => {
                    log::error!("MaterialCraft failed to start: {e}");
                    el.set_text_content(Some(&format!(
                        "MaterialCraft failed to start: {e}. It needs a browser with WebGPU (current Chrome, Edge or Safari) or at least WebGL2."
                    )));
                }
            }
        }
    });
}

#[wasm_bindgen]
pub fn mount() -> js_sys::Promise {
    let Some(target) = canvas().filter(hosted) else { return js_sys::Promise::reject(&"missing canvas".into()) };
    if ACTIVE.with_borrow(Option::is_some) || MOUNTING.replace(true) {
        return js_sys::Promise::reject(&"already mounted".into());
    }
    let generation = GENERATION.get();
    wasm_bindgen_futures::future_to_promise(async move {
        let result = run(target, generation).await;
        MOUNTING.set(false);
        if result.is_err() {
            destroy();
            return Err("canvas unavailable".into());
        }
        Ok(JsValue::UNDEFINED)
    })
}

#[wasm_bindgen]
pub fn destroy() {
    GENERATION.set(GENERATION.get().wrapping_add(1));
    if let Some(download) = DOWNLOAD.take() {
        download.abort();
    }
    if ACTIVE.take().is_some() {
        WEB.with(eframe::WebRunner::destroy);
    }
    CTX.take();
}

#[wasm_bindgen]
pub fn request(method: &str, params: JsValue) -> Result<JsValue, JsValue> {
    let text = js_sys::JSON::stringify(&params)?.as_string().ok_or("invalid request")?;
    let target = ACTIVE.with_borrow(Clone::clone).ok_or("not mounted")?;
    let runner = WEB.with(Clone::clone);
    if !hosted(&target) || canvas().as_ref() != Some(&target) {
        return Err("not mounted".into());
    }
    let mut app = runner.app_mut::<MaterialCraftApp>().ok_or("not ready")?;
    let ctx = CTX.with_borrow(Clone::clone).ok_or("not ready")?;
    let result = app.page_request(&ctx, method, &text).ok_or("command unavailable")?;
    js_sys::JSON::parse(&result)
}

async fn run(target: web_sys::HtmlCanvasElement, generation: u64) -> Result<(), String> {
    let current = || generation == GENERATION.get() && canvas().as_ref() == Some(&target);
    if !current() {
        return Err("closed".into());
    }
    let page = hosted(&target);
    let library = if page {
        let base = target.get_attribute("data-asset-base").ok_or("missing asset path")?;
        if !base.starts_with('/') || base.starts_with("//") || base.contains(['\\', '?', '#']) {
            return Err("invalid asset path".into());
        }
        format!("{}/{LIBRARY_URL}", base.trim_end_matches('/'))
    } else {
        step(0.3, "Downloading the material library…").await;
        LIBRARY_URL.to_owned()
    };
    download_library(&library, generation).await;
    if !current() {
        return Err("closed".into());
    }
    if !page {
        step(0.5, "Preparing a new package…").await;
    }
    let session = materialcraft_engine::new_session();
    if !page {
        step(0.8, "Starting the renderer…").await;
    }
    let mut options = eframe::WebOptions::default();
    if !page
        && query().contains("webgl")
        && let eframe::egui_wgpu::WgpuSetup::CreateNew(create) = &mut options.wgpu_options.wgpu_setup
    {
        create.instance_descriptor.backends = eframe::wgpu::Backends::GL;
    }
    let runner = WEB.with(Clone::clone);
    let result = runner
        .start(
            target.clone(),
            options,
            Box::new(move |cc| {
                if generation != GENERATION.get() {
                    return Err("closed".into());
                }
                CTX.set(Some(cc.egui_ctx.clone()));
                let options = if page { materialcraft_ui_egui::StartOptions::default() } else { materialcraft_ui_egui::StartOptions::browser() };
                let mut app = MaterialCraftApp::new(cc, session, options);

                // One thread cooks in the browser, so keep previews small
                app.ui.prefs.preview_size = app.ui.prefs.preview_size.clamp(128, 256);
                Ok(Box::new(app))
            }),
        )
        .await
        .map_err(|e| e.as_string().unwrap_or_else(|| format!("{e:?}")));
    if result.is_err() || !current() {
        runner.destroy();
        CTX.take();
        return result.and(Err("closed".into()));
    }
    capture_app_shortcuts(&runner, &target);
    ACTIVE.set(Some(target));
    Ok(())
}

/// Fetch the SBS library files that ship beside the wasm (`index.html` copies them to
/// [`LIBRARY_URL`]) before the first cook needs one. A file that fails to download, or is still
/// downloading after [`LIBRARY_DOWNLOAD_TIMEOUT_MS`], is logged and reported by the nodes that use
/// it; it doesn't stop startup.
async fn download_library(library_url: &str, generation: u64) {
    use materialcraft_formats::sbs::library;
    let Some(window) = web_sys::window() else { return };

    // One deadline covers every request and body; aborting rejects whatever is still pending
    let controller = web_sys::AbortController::new().ok();
    DOWNLOAD.set(controller.clone());
    let init = web_sys::RequestInit::new();
    init.set_signal(controller.as_ref().map(|c| c.signal()).as_ref());
    let abort = controller.map(|c| Closure::<dyn FnMut()>::new(move || c.abort()));
    let timer = abort
        .as_ref()
        .and_then(|abort| window.set_timeout_with_callback_and_timeout_and_arguments_0(abort.as_ref().unchecked_ref(), LIBRARY_DOWNLOAD_TIMEOUT_MS).ok());

    // Start every fetch before awaiting its response
    let requests: Vec<_> = library::external_assets()
        .iter()
        .map(|relative| {
            let url = String::from(js_sys::encode_uri(&format!("{library_url}/{relative}")));
            (*relative, wasm_bindgen_futures::JsFuture::from(window.fetch_with_str_and_init(&url, &init)))
        })
        .collect();
    for (relative, request) in requests {
        let bytes = fetch_bytes(request).await;
        if generation != GENERATION.get() {
            continue;
        }
        if let Err(e) = bytes.and_then(|bytes| library::install(relative, bytes)) {
            log::warn!("couldn't download sbs://{relative}: {e}");
        }
    }

    // The closure must outlive the timer, so cancel the timer before dropping it
    if let Some(timer) = timer {
        window.clear_timeout_with_handle(timer);
    }
    DOWNLOAD.take();
    drop(abort);
}

async fn fetch_bytes(request: wasm_bindgen_futures::JsFuture) -> Result<Vec<u8>, String> {
    let response: web_sys::Response = request.await.and_then(|r| r.dyn_into()).map_err(|e| format!("{e:?}"))?;
    if !response.ok() {
        return Err(format!("HTTP {}", response.status()));
    }

    let buffer = response.array_buffer().map_err(|e| format!("{e:?}"))?;
    let buffer = wasm_bindgen_futures::JsFuture::from(buffer).await.map_err(|e| format!("{e:?}"))?;

    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

/// Show a startup step on the loading screen and let the browser paint it before the next
/// (blocking) step runs.
async fn step(progress: f32, status: &str) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else { return };
    if let Some(el) = document.get_element_by_id(STATUS_ID) {
        el.set_text_content(Some(status));
    }
    if let Some(el) = document.get_element_by_id(PROGRESS_ID) {
        let _ = el.set_attribute("value", &progress.to_string());
    }

    // A timer lets background tabs resume even without animation frames
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(w) = web_sys::window() {
            let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 20);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// The app's shortcuts (Ctrl+S, Ctrl+O, Ctrl+D, F5…) would also trigger the browser's own
/// actions; take them first. Copy, cut and paste stay with the browser, which turns them into
/// the clipboard events egui reads. Shortcuts the browser reserves (Ctrl+N, Ctrl+T, Ctrl+W)
/// never reach the page.
fn capture_app_shortcuts(runner: &eframe::WebRunner, canvas: &web_sys::HtmlCanvasElement) {
    let Some(window) = web_sys::window() else { return };
    let target = if hosted(canvas) { canvas.as_ref() } else { window.as_ref() };
    let options = web_sys::AddEventListenerOptions::new();
    options.set_capture(true);
    let _ = runner.add_event_listener_ex(target, "keydown", &options, |e: web_sys::KeyboardEvent, _, _| {
        let ctrl = e.ctrl_key() || e.meta_key();
        let k = e.key().to_ascii_lowercase();
        let taken = (ctrl && ["s", "o", "d", "a", "z", "y", "e"].contains(&k.as_str())) || k == "f5" || (k == " " && !ctrl);
        if taken {
            e.prevent_default();
        }
    });
}

fn query() -> String {
    web_sys::window().and_then(|w| w.location().search().ok()).unwrap_or_default()
}

/// Hand changes to the native input pass without borrowing an active frame.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = setAppearance)]
pub fn set_appearance(percent: u16, dark: bool) {
    if !(100..=125).contains(&percent) {
        return;
    }
    CTX.with_borrow(|slot| {
        if let Some(ctx) = slot {
            ctx.data_mut(|data| data.insert_temp(eframe::egui::Id::unique("page-appearance"), (percent, dark)));
            ctx.request_repaint();
        }
    });
}
