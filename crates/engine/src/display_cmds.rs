//! Commands that consume the pixels or mesh captured from the displayed view

use serde_json::{Value as J, json};

#[cfg(not(target_arch = "wasm32"))]
use crate::commands::strp;
use crate::commands::{CommandSpec, always, bad};
use crate::{DisplaySnapshot, Result, Session, cmd};

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "view.3d.saveRender",
            "Save displayed render",
            [],
            None,
            "{path} writes the captured displayed RGBA frame as PNG, or as OpenEXR/TGA when the path ends in .exr/.tga",
            always,
            save_render
        ),
        cmd!("view.3d.exportGeometry", "Export displayed geometry", [], None, "{path} writes the captured displayed mesh as OBJ", always, export_geometry),
        cmd!(
            "view.2d.copyImage",
            "Copy displayed image",
            [],
            None,
            "{} returns the captured displayed RGBA image to the UI clipboard handler",
            always,
            copy_image
        ),
    ]
}

fn take(session: &mut Session, command: &str) -> Result<DisplaySnapshot> {
    session.display_snapshot.take().ok_or_else(|| bad(command, "no displayed snapshot was supplied"))
}

fn copy_image(session: &mut Session, _: &J) -> Result<J> {
    const COMMAND: &str = "view.2d.copyImage";
    let snapshot = take(session, COMMAND)?;
    let DisplaySnapshot::Image { width, height, ref pixels, premultiplied } = snapshot else {
        return Err(bad(COMMAND, "a displayed 2D image is required"));
    };
    DisplaySnapshot::valid_rgba(COMMAND, width, height, pixels)?;

    session.display_output = Some(snapshot);
    Ok(json!({"width": width, "height": height, "premultiplied": premultiplied}))
}

/// The image file a render path asks for; PNG when the path has no extension
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RenderFormat {
    Png,
    OpenExr,
    Tga,
}

#[cfg(not(target_arch = "wasm32"))]
impl RenderFormat {
    fn from_path(command: &str, path: &std::path::Path) -> Result<Self> {
        let extension = path.extension().and_then(|extension| extension.to_str()).unwrap_or("png").to_ascii_lowercase();
        match extension.as_str() {
            "png" => Ok(Self::Png),
            "exr" => Ok(Self::OpenExr),
            "tga" => Ok(Self::Tga),
            other => Err(bad(command, format!("unsupported render format `{other}`; save a .png, .exr or .tga file"))),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::OpenExr => "exr",
            Self::Tga => "tga",
        }
    }
}

/// Encode the displayed RGBA8 pixels. PNG keeps the exact display bytes; OpenEXR decodes the
/// display sRGB colour to linear floats (alpha stays linear) and TGA keeps the display bytes.
#[cfg(not(target_arch = "wasm32"))]
fn encode_render(command: &str, format: RenderFormat, width: u32, height: u32, pixels: &[u8]) -> Result<Vec<u8>> {
    use image::ImageEncoder as _;

    let failed = |error: image::ImageError| bad(command, format!("the render could not be encoded: {error}"));
    match format {
        RenderFormat::Png => {
            let mut png = Vec::new();
            image::codecs::png::PngEncoder::new(&mut png).write_image(pixels, width, height, image::ExtendedColorType::Rgba8).map_err(failed)?;
            Ok(png)
        }
        RenderFormat::Tga => {
            let mut tga = Vec::new();
            image::codecs::tga::TgaEncoder::new(&mut tga).write_image(pixels, width, height, image::ExtendedColorType::Rgba8).map_err(failed)?;
            Ok(tga)
        }
        RenderFormat::OpenExr => {
            let linear = |channel: u8| materialcraft_core::srgb_to_linear(f32::from(channel) / 255.0);
            let mut floats = Vec::with_capacity(pixels.len() * 4);
            for &[red, green, blue, alpha] in pixels.as_chunks::<4>().0 {
                for value in [linear(red), linear(green), linear(blue), f32::from(alpha) / 255.0] {
                    floats.extend_from_slice(&value.to_ne_bytes());
                }
            }
            let mut cursor = std::io::Cursor::new(Vec::new());
            image::codecs::openexr::OpenExrEncoder::new(&mut cursor).write_image(&floats, width, height, image::ExtendedColorType::Rgba32F).map_err(failed)?;
            Ok(cursor.into_inner())
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn save_render(session: &mut Session, parameters: &J) -> Result<J> {
    const COMMAND: &str = "view.3d.saveRender";
    let snapshot = take(session, COMMAND)?;
    let DisplaySnapshot::Render { width, height, pixels, path } = snapshot else { return Err(bad(COMMAND, "a displayed 3D frame is required")) };
    let path = path
        .or_else(|| strp(parameters, "path").filter(|path| !path.is_empty()).map(std::path::PathBuf::from))
        .ok_or_else(|| bad(COMMAND, "`path` is required"))?;
    let format = RenderFormat::from_path(COMMAND, &path)?;
    DisplaySnapshot::valid_rgba(COMMAND, width, height, &pixels)?;

    let bytes = encode_render(COMMAND, format, width, height, &pixels)?;
    materialcraft_formats::write_atomic(&path, &bytes)?;
    Ok(json!({"path": path.display().to_string(), "width": width, "height": height, "format": format.name()}))
}

#[cfg(target_arch = "wasm32")]
fn save_render(_: &mut Session, _: &J) -> Result<J> {
    Err(bad("view.3d.saveRender", "saving a render by path needs the desktop app"))
}

#[cfg(not(target_arch = "wasm32"))]
fn export_geometry(session: &mut Session, parameters: &J) -> Result<J> {
    const COMMAND: &str = "view.3d.exportGeometry";
    let snapshot = take(session, COMMAND)?;
    let DisplaySnapshot::Geometry { mesh, path } = snapshot else { return Err(bad(COMMAND, "a displayed 3D mesh is required")) };
    let path = path
        .or_else(|| strp(parameters, "path").filter(|path| !path.is_empty()).map(std::path::PathBuf::from))
        .ok_or_else(|| bad(COMMAND, "`path` is required"))?;
    DisplaySnapshot::valid_geometry(COMMAND, &mesh)?;

    let text = materialcraft_formats::mesh::obj_text(&mesh)?;
    materialcraft_formats::write_atomic(&path, text.as_bytes())?;
    Ok(json!({"path": path.display().to_string(), "triangles": mesh.triangle_count()}))
}

#[cfg(target_arch = "wasm32")]
fn export_geometry(_: &mut Session, _: &J) -> Result<J> {
    Err(bad("view.3d.exportGeometry", "exporting geometry by path needs the desktop app"))
}
