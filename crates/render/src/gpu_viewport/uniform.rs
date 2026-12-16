use materialcraft_geom::view::{Background, ColorSpace, Shader, ViewChannels};

use crate::{Lighting, Scene, Settings, camera};

// Parameter rows shared with the viewport ray and shading shaders
const SETTINGS_ROWS: usize = 39;

pub(super) fn make(scene: &Scene, light: &Lighting, s: &Settings, [w, h]: [u32; 2], maps: u32, nodes: u32) -> [[f32; 4]; SETTINGS_ROWS] {
    let mut p = [[0.0; 4]; SETTINGS_ROWS];
    let cam = camera(scene, s);
    p[..4].copy_from_slice(&cam.view_proj(w as f32 / h as f32).inverse().to_cols_array_2d());
    p[4] = cam.eye().extend(2f32.powf(s.exposure)).to_array();
    p[5] = cam.forward().extend(scene.radius).to_array();
    let [near, far] = s.clip.unwrap_or([0.0, f32::MAX]);
    p[6] = [s.tiling * s.uv_scale[0], s.tiling * s.uv_scale[1], near, far];
    let [alpha, cull, transparent, ortho, manual_clip, aces, env, parallax] =
        [s.alpha_view, s.backface_culling, s.transparency, s.ortho, s.clip.is_some(), s.color_space == ColorSpace::Aces, s.env_light, s.look.parallax];
    let flags = [alpha, cull, transparent, ortho, manual_clip, aces, env, parallax].into_iter().enumerate().fold(0, |f, (i, flag)| f | (u32::from(flag) << i));
    p[7] = [w as f32, h as f32, s.supersample.clamp(1, 4) as f32, flags as f32];
    let look = &s.look;
    p[8] = look.base_color.extend(look.base_weight).to_array();
    p[9] = [look.roughness, look.metalness, look.opacity, look.ambient_occlusion];
    let use_maps =
        [look.base_color_map, look.normal_map, look.roughness_map, look.metalness_map, look.ambient_occlusion_map, look.emission_map, look.opacity_map, true]
            .into_iter()
            .enumerate()
            .fold(0, |f, (i, flag)| f | (u32::from(flag) << i));
    p[10] = look.normal.extend((maps & use_maps) as f32).to_array();
    p[11] = look.specular_color.extend(look.specular_weight).to_array();
    p[12] = look.emission_color.extend(look.emission_luminance).to_array();
    let (sin, cos) = (-s.env_rotation).to_radians().sin_cos();
    p[13] = [sin, cos, look.ior, look.diffuse_roughness];
    p[14] = [s.ambient[0], s.ambient[1], s.ambient[2], look.glossiness];
    let background = match s.background {
        Background::Studio => 0.0,
        Background::Color => 1.0,
        Background::Environment => 2.0,
    };
    let model = match look.shader {
        Shader::Unlit => 1.0,
        Shader::Lambert => 2.0,
        Shader::Blinn => 3.0,
        Shader::SpecularGlossiness => 4.0,
        _ => 0.0,
    };
    let lit = !s.alpha_view && model != 1.0;
    let background_color = s.background_color.map(|x| {
        if lit && aces {
            inverse_aces(x)
        } else if s.alpha_view {
            craft_texture::linear_to_srgb(x)
        } else {
            x
        }
    });
    p[15] = [background_color[0], background_color[1], background_color[2], background];
    let studio = crate::preview::BACKDROP_DISPLAY.map(|x| if aces { inverse_aces(x) } else { x });
    let channels = match s.channels {
        ViewChannels::Rgb => 0.0,
        ViewChannels::Red => 1.0,
        ViewChannels::Green => 2.0,
        ViewChannels::Blue => 3.0,
    };
    p[16] = [studio[0], studio[1], channels, model];
    for (row, value) in p[17..26].iter_mut().zip(light.sh) {
        *row = [value[0], value[1], value[2], 0.0];
    }
    for (index, lamp) in s.lights.iter().enumerate() {
        if let Some(lamp) = lamp {
            let position = scene.center + materialcraft_geom::glam::Vec3::from(lamp.position) * scene.radius;
            p[26 + index * 2] = position.extend(1.0).to_array();
            p[27 + index * 2] = [lamp.color[0], lamp.color[1], lamp.color[2], 0.0];
        }
    }
    p[30] = look.glossy_specular.extend(if s.normal_y_flip { -1.0 } else { 1.0 }).to_array();
    p[31] = [s.relief.depth * 0.5, s.relief.level, nodes as f32, light.specular.len().saturating_sub(1) as f32];
    p[32] = look.subsurface_color.extend(look.subsurface_weight).to_array();
    p[33] = look.subsurface_tint.extend(look.anisotropy).to_array();
    p[34] = look.fuzz_color.extend(look.fuzz_weight).to_array();
    p[35] = look.coat_color.extend(look.coat_weight).to_array();
    p[36] = [look.coat_ior, look.coat_roughness, look.coat_darkening, look.fuzz_roughness];
    p[37] = look.transmission_color.extend(look.transmission_weight).to_array();
    p[38] = [look.thin_film_weight, look.thin_film_thickness, look.thin_film_ior, 0.0];
    p
}

fn inverse_aces(display: f32) -> f32 {
    crate::preview::inverse_tone_map(ColorSpace::Aces, display)
}
