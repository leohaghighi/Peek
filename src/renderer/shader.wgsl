struct ViewUniform {
    pan: vec2<f32>,
    zoom: f32,
    _pad0: f32,
    image_size: vec2<f32>,
    viewport_size: vec2<f32>,
};

@group(0) @binding(0)
var<uniform> view: ViewUniform;

@group(1) @binding(0)
var img_tex: texture_2d<f32>;

@group(1) @binding(1)
var img_sampler: sampler;

struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VertexOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-0.5, -0.5),
        vec2<f32>( 0.5, -0.5),
        vec2<f32>( 0.5,  0.5),
        vec2<f32>(-0.5, -0.5),
        vec2<f32>( 0.5,  0.5),
        vec2<f32>(-0.5,  0.5),
    );
    var uvs = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 0.0),
    );

    let px_pos = corners[vid] * (view.image_size * view.zoom) + view.pan;
    let ndc = vec2<f32>(
        (px_pos.x / (view.viewport_size.x * 0.5)),
        (px_pos.y / (view.viewport_size.y * 0.5))
    );

    var out: VertexOut;
    out.pos = vec4<f32>(ndc.x, -ndc.y, 0.0, 1.0);
    out.uv = uvs[vid];
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let color = textureSample(img_tex, img_sampler, in.uv);
    // Composite transparent pixels over the dark #121212 canvas
    let bg = vec3<f32>(0.0706, 0.0706, 0.0706);
    let rgb = mix(bg, color.rgb, color.a);
    return vec4<f32>(rgb, 1.0);
}
