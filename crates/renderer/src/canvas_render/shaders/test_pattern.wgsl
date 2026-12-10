struct CanvasUniforms {
    resolution: vec2<f32>,
    pattern: u32,
    padding: u32,
};

@group(0) @binding(0)
var<uniform> uniforms: CanvasUniforms;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(
    @builtin(vertex_index) vertex_index: u32
) -> VertexOutput {

    let positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0),
        vec2<f32>(-1.0,  3.0)
    );

    let position = positions[vertex_index];

    var output: VertexOutput;

    output.position = vec4<f32>(
        position,
        0.0,
        1.0
    );

    output.uv = vec2<f32>(
        position.x * 0.5 + 0.5,
        0.5 - position.y * 0.5
    );

    return output;
}

fn color_bars(uv: vec2<f32>) -> vec3<f32> {
    let colors = array<vec3<f32>, 7>(
        vec3<f32>(0.92, 0.92, 0.92),
        vec3<f32>(0.92, 0.92, 0.00),
        vec3<f32>(0.00, 0.92, 0.92),
        vec3<f32>(0.00, 0.92, 0.00),
        vec3<f32>(0.92, 0.00, 0.92),
        vec3<f32>(0.92, 0.00, 0.00),
        vec3<f32>(0.00, 0.00, 0.92)
    );

    let index = min(
        u32(clamp(uv.x, 0.0, 0.99999) * 7.0),
        6u
    );

    if uv.y < 0.72 {
        return colors[index];
    }

    if uv.y < 0.82 {
        if index % 2u == 0u {
            return colors[6u - index];
        }

        return vec3<f32>(0.05);
    }

    let gray_index = min(
        floor(uv.x * 4.0),
        3.0
    );

    return vec3<f32>(gray_index / 3.0);
}

fn checkerboard(uv: vec2<f32>) -> vec3<f32> {
    let pixel = uv * uniforms.resolution;

    let cell_size = max(
        uniforms.resolution.y / 12.0,
        1.0
    );

    let cell = vec2<u32>(
        floor(pixel / cell_size)
    );

    let parity = (cell.x + cell.y) % 2u;

    if parity == 0u {
        return vec3<f32>(0.75);
    }

    return vec3<f32>(0.15);
}

fn gradient(uv: vec2<f32>) -> vec3<f32> {
    return vec3<f32>(
        uv.x,
        uv.y,
        0.25 + uv.x * 0.5
    );
}

@fragment
fn fs_main(
    input: VertexOutput
) -> @location(0) vec4<f32> {

    let uv = clamp(
        input.uv,
        vec2<f32>(0.0),
        vec2<f32>(1.0)
    );

    var color = vec3<f32>(0.0);

    switch uniforms.pattern {
        case 0u: {
            color = color_bars(uv);
        }

        case 1u: {
            color = checkerboard(uv);
        }

        case 2u: {
            color = gradient(uv);
        }

        default: {
            color = vec3<f32>(0.0);
        }
    }

    return vec4<f32>(color, 1.0);
}