use std::sync::{Arc, Weak};

use wgpu::util::DeviceExt;

use crate::Scene;

pub(super) struct Geometry {
    scene: Weak<Scene>,
    pub nodes: wgpu::Buffer,
    pub vertices: wgpu::Buffer,
    pub triangles: wgpu::Buffer,
    pub node_count: u32,
}

impl Geometry {
    pub fn matches(&self, scene: &Arc<Scene>) -> bool {
        self.scene.ptr_eq(&Arc::downgrade(scene))
    }

    pub fn new(device: &wgpu::Device, scene: &Arc<Scene>) -> Option<Self> {
        let mesh = &scene.mesh;
        let positions = &mesh.positions;
        let order = scene.bvh.triangle_order();
        if order.is_empty() || [mesh.normals.len(), mesh.tangents.len(), mesh.uvs.len()].iter().any(|&count| count != positions.len()) {
            return None;
        }

        let nodes: Vec<[[u32; 4]; 3]> = scene
            .bvh
            .depth_first_nodes()
            .into_iter()
            .map(|(lo, hi, range, escape)| {
                let row = |v: materialcraft_geom::glam::Vec3| v.extend(0.0).to_array().map(f32::to_bits);
                [row(lo), row(hi), [range.start, range.end, escape, 0]]
            })
            .collect();
        let vertices: Vec<[[f32; 4]; 4]> = positions
            .iter()
            .enumerate()
            .map(|(index, position)| {
                [
                    position.extend(0.0).to_array(),
                    mesh.normals[index].extend(0.0).to_array(),
                    mesh.tangents[index].to_array(),
                    [mesh.uvs[index].x, mesh.uvs[index].y, 0.0, 0.0],
                ]
            })
            .collect();
        let triangles: Option<Vec<[u32; 4]>> = order
            .iter()
            .map(|&index| {
                let [a, b, c] = mesh.tri(index as usize)?;
                Some([u32::try_from(a).ok()?, u32::try_from(b).ok()?, u32::try_from(c).ok()?, 0])
            })
            .collect();
        let triangles = triangles?;
        let storage = |label, contents: &[u8]| {
            let limits = device.limits();
            if contents.len() as u64 > crate::compute::ordinary_limit(&limits) {
                return None;
            }

            Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage: wgpu::BufferUsages::STORAGE }))
        };
        Some(Self {
            scene: Arc::downgrade(scene),
            nodes: storage("Viewport BVH", bytemuck::cast_slice(&nodes))?,
            vertices: storage("Viewport vertices", bytemuck::cast_slice(&vertices))?,
            triangles: storage("Viewport triangles", bytemuck::cast_slice(&triangles))?,
            node_count: u32::try_from(nodes.len()).ok()?,
        })
    }
}
