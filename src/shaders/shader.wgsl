// Shader base: trasforma i vertici con modello + camera e applica una luce direzionale.

struct CameraUniform {
    view_proj: mat4x4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: CameraUniform;

struct ModelUniform {
    model: mat4x4<f32>,
};

@group(1) @binding(0)
var<uniform> object: ModelUniform;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
};

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;

    let world_position = object.model * vec4<f32>(in.position, 1.0);
    out.clip_position = camera.view_proj * world_position;

    // Normale in spazio mondo: basta la parte 3x3 del modello finche la scala
    // resta uniforme (con scala non uniforme servirebbe l'inversa trasposta).
    let normal_matrix = mat3x3<f32>(
        object.model[0].xyz,
        object.model[1].xyz,
        object.model[2].xyz,
    );
    out.normal = normal_matrix * in.normal;
    out.uv = in.uv;

    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let light_dir = normalize(vec3<f32>(0.5, 1.0, 0.3));
    let diffuse = max(dot(normalize(in.normal), light_dir), 0.0);
    // Ambiente + diffusa: le facce in ombra restano leggibili invece che nere.
    let intensity = 0.15 + 0.85 * diffuse;
    let base = vec3<f32>(0.80, 0.80, 0.85);
    return vec4<f32>(base * intensity, 1.0);
}
