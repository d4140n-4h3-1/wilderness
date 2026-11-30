//! Under the water: while the eye is below the surface of the water it is in, a pass over the
//! whole view (`underwater.shader`), plant_life's Fern River medium.

use fyrox::{
    graph::SceneGraph,
    asset::untyped::ResourceKind,
    core::{
        algebra::{Vector2, Vector3, Vector4},
        color::Color,
        log::Log,
        math::TriangleDefinition,
        pool::Handle,
        uuid::Uuid,
    },
    material::{
        shader::{Shader, ShaderResource},
        Material, MaterialResource,
    },
    scene::{
        base::BaseBuilder,
        graph::Graph,
        mesh::{
            buffer::{TriangleBuffer, VertexBuffer},
            surface::{SurfaceBuilder, SurfaceData, SurfaceResource},
            vertex::StaticVertex,
            MeshBuilder, RenderPath,
        },
        node::Node,
        transform::TransformBuilder,
    },
};

const SHADER: &str = include_str!("underwater.shader");

/// The pass, on the camera.
#[derive(Default, Debug, PartialEq)]
pub struct Underwater {
    node: Handle<Node>,
    material: Option<MaterialResource>,
    time: f32,
}

/// How the water is lit: toward the sun (or moon), its light and the light in the shade, and
/// the sky overhead, as colours (sRGB).
pub struct Light {
    pub toward: Vector3<f32>,
    pub sun: Color,
    pub strength: f32,
    pub ambient: Color,
    pub sky: Color,
}

impl Underwater {
    /// Puts the pass on `camera`, hidden until the eye goes under. None if its shader would not
    /// build.
    pub fn build(graph: &mut Graph, camera: Handle<Node>) -> Self {
        let shader = match Shader::from_string(SHADER) {
            Ok(shader) => ShaderResource::new_ok(Uuid::new_v4(), ResourceKind::Embedded, shader),
            Err(error) => {
                Log::err(format!("The underwater shader would not build: {error:?}; the water is clear from under it"));
                return Self::default();
            }
        };
        // A quad whose corners are the screen's (the shader puts them there), a meter ahead of
        // the eye so it is never culled, and nearest of all so it is drawn last.
        let vertices: Vec<StaticVertex> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .into_iter()
            .map(|(x, y)| StaticVertex {
                position: Vector3::new(x, y, 0.0),
                tex_coord: Vector2::new(x, y),
                normal: Vector3::z(),
                tangent: Vector4::new(1.0, 0.0, 0.0, 1.0),
            })
            .collect();
        let data = SurfaceData::new(
            VertexBuffer::new(vertices.len(), vertices).expect("a valid vertex layout"),
            TriangleBuffer::new(vec![TriangleDefinition([0, 1, 2]), TriangleDefinition([0, 2, 3])]),
        );
        let material = MaterialResource::new_ok(Uuid::new_v4(), ResourceKind::Embedded, Material::from_shader(shader));
        let node = MeshBuilder::new(
            BaseBuilder::new()
                .with_name("Underwater")
                .with_cast_shadows(false)
                .with_visibility(false)
                .with_local_transform(TransformBuilder::new().with_local_position(Vector3::new(0.0, 0.0, 1.0)).build()),
        )
        .with_surfaces(vec![SurfaceBuilder::new(SurfaceResource::new_embedded(data)).with_material(material.clone()).build()])
        .with_render_path(RenderPath::Forward)
        .build(graph)
        .to_base();
        graph.link_nodes(node, camera);
        Self { node, material: Some(material), time: 0.0 }
    }

    /// Shows the pass while `eye` is under `level` (the surface of the water it is in, if any),
    /// looking along `forward` with `up` and `right` (unit vectors) and a vertical field of view
    /// of `fov` radians, lit by `light`.
    pub fn update(&mut self, graph: &mut Graph, level: Option<f32>, eye: Vector3<f32>, view: [Vector3<f32>; 3], fov: f32, light: &Light, dt: f32) {
        let Some(material) = &self.material else {
            return;
        };
        let under = level.filter(|&level| eye.y < level);
        graph[self.node].set_visibility(under.is_some());
        let Some(level) = under else {
            return;
        };
        self.time += dt;
        let linear = |c: Color, k: f32| {
            let c = c.srgb_to_linear_f32();
            Vector3::new(c.x, c.y, c.z) * k
        };
        let [forward, right, up] = view;
        let reach = (fov * 0.5).tan();
        let mut material = material.data_ref();
        material.set_property("level", level);
        material.set_property("time", self.time);
        material.set_property("eyeForward", forward);
        material.set_property("eyeRight", right * reach);
        material.set_property("eyeUp", up * reach);
        material.set_property("sunDirection", light.toward);
        material.set_property("sunLight", linear(light.sun, light.strength));
        material.set_property("ambient", linear(light.ambient, 1.0));
        material.set_property("sky", linear(light.sky, 1.0));
    }
}
