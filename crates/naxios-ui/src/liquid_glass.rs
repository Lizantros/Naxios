//! Real GPU-rendered Liquid Glass panel for Iced 0.13 + wgpu.
//!
//! Optical model (squircle SDF, quarter-circle bevel refraction, RGB chromatic
//! dispersion, Fresnel specular rim, inner glow/shadow, and caustic drop shadow)
//! adapted from `masterkpg/rust-glass` (MIT / Apache-2.0).

use std::collections::HashMap;

use iced::mouse;
use iced::widget::shader::{self, wgpu, Viewport};
use iced::widget::{container, shader as shader_widget, stack};
use iced::{Element, Length, Padding, Rectangle};

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GlassUniforms {
    /// Physical widget size (width, height) in pixels.
    size: [f32; 2],
    /// Corner radius in physical pixels.
    radius: f32,
    /// Animation phase (seconds) for subtle live light drift.
    time: f32,
    /// 0.0 = Aurora Light Glass, 1.0 = Dark Obsidian Glass.
    dark: f32,
    /// Physical pixels per logical point (DPI scale).
    scale: f32,
    /// Refraction & specular intensity (1.0 = regular, 1.35 = prominent).
    intensity: f32,
    /// Base tint opacity for crisp readability over busy content.
    tint_alpha: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct LiquidGlassProgram {
    pub radius: f32,
    pub dark: bool,
    pub time: f32,
    pub intensity: f32,
    pub tint_alpha: f32,
}

impl<Message> shader::Program<Message> for LiquidGlassProgram {
    type State = ();
    type Primitive = LiquidGlassPrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        _bounds: Rectangle,
    ) -> Self::Primitive {
        LiquidGlassPrimitive {
            radius: self.radius,
            dark: self.dark,
            time: self.time,
            intensity: self.intensity,
            tint_alpha: self.tint_alpha,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LiquidGlassPrimitive {
    radius: f32,
    dark: bool,
    time: f32,
    intensity: f32,
    tint_alpha: f32,
}

struct GlassPipeline {
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl GlassPipeline {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("naxios_liquid_glass_wgsl"),
            source: wgpu::ShaderSource::Wgsl(LIQUID_GLASS_WGSL.into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("naxios_liquid_glass_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("naxios_liquid_glass_layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("naxios_liquid_glass_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader_module,
                entry_point: "vs_main",
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader_module,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("naxios_liquid_glass_uniforms"),
            size: std::mem::size_of::<GlassUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("naxios_liquid_glass_bg"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        Self {
            pipeline,
            bind_group_layout,
            uniform_buffer,
            bind_group,
        }
    }
}

struct GlassState {
    pipeline: GlassPipeline,
    /// Per-size uniform buffers so multiple simultaneous Liquid Glass panels
    /// (e.g. left rail + project dropdown + topbar pill) each render with their
    /// own exact dimensions, corner radius, and tint opacity.
    by_size: HashMap<(u32, u32), (wgpu::Buffer, wgpu::BindGroup)>,
}

impl shader::Primitive for LiquidGlassPrimitive {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        storage: &mut shader::Storage,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        if !storage.has::<GlassState>() {
            storage.store(GlassState {
                pipeline: GlassPipeline::new(device, format),
                by_size: HashMap::new(),
            });
        }

        let state = storage.get_mut::<GlassState>().unwrap();
        let scale = viewport.scale_factor() as f32;
        let phys_w = (bounds.width * scale).round().max(1.0) as u32;
        let phys_h = (bounds.height * scale).round().max(1.0) as u32;
        let uniforms = GlassUniforms {
            size: [phys_w as f32, phys_h as f32],
            radius: self.radius * scale,
            time: self.time,
            dark: if self.dark { 1.0 } else { 0.0 },
            scale,
            intensity: self.intensity,
            tint_alpha: self.tint_alpha,
        };

        let key = (phys_w, phys_h);
        let entry = state.by_size.entry(key).or_insert_with(|| {
            let buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("naxios_glass_inst_u"),
                size: std::mem::size_of::<GlassUniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("naxios_glass_inst_bg"),
                layout: &state.pipeline.bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buf.as_entire_binding(),
                }],
            });
            (buf, bg)
        });

        queue.write_buffer(&entry.0, 0, bytemuck::bytes_of(&uniforms));
        queue.write_buffer(
            &state.pipeline.uniform_buffer,
            0,
            bytemuck::bytes_of(&uniforms),
        );
    }

    fn render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        storage: &shader::Storage,
        target: &wgpu::TextureView,
        clip_bounds: &Rectangle<u32>,
    ) {
        let Some(state) = storage.get::<GlassState>() else {
            return;
        };
        if clip_bounds.width == 0 || clip_bounds.height == 0 {
            return;
        }

        let bg = state
            .by_size
            .get(&(clip_bounds.width, clip_bounds.height))
            .map(|(_, bg)| bg)
            .unwrap_or(&state.pipeline.bind_group);

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("naxios_liquid_glass_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });

        pass.set_scissor_rect(
            clip_bounds.x,
            clip_bounds.y,
            clip_bounds.width,
            clip_bounds.height,
        );
        pass.set_viewport(
            clip_bounds.x as f32,
            clip_bounds.y as f32,
            clip_bounds.width as f32,
            clip_bounds.height as f32,
            0.0,
            1.0,
        );
        pass.set_pipeline(&state.pipeline.pipeline);
        pass.set_bind_group(0, bg, &[]);
        pass.draw(0..4, 0..1);
    }
}

/// Wraps any Iced element in a real GPU-rendered Liquid Glass surface (refraction,
/// chromatic dispersion, squircle bevel, Fresnel specular rim, and tinted shadow).
pub fn liquid_glass<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    radius: f32,
    padding: impl Into<Padding>,
    dark: bool,
    time: f32,
    tint_alpha: f32,
) -> Element<'a, Message> {
    let glass_bg = shader_widget(LiquidGlassProgram {
        radius,
        dark,
        time,
        intensity: 1.15,
        tint_alpha,
    })
    .width(Length::Fill)
    .height(Length::Fill);

    let inner = container(content).padding(padding);

    stack![glass_bg, inner].into()
}

/// WGSL Liquid Glass shader ported from masterkpg/rust-glass optical equations:
/// - Superellipse squircle SDF (`sd_squircle`, continuous-curvature corners)
/// - Quarter-circle curved bevel lens (`bevel`) with RGB chromatic dispersion
/// - Directional specular Fresnel rim light + inner refraction glow & shadow
/// - Soft caustic drop shadow outside the glass outline
const LIQUID_GLASS_WGSL: &str = r#"
struct Uniforms {
    size: vec2<f32>,
    radius: f32,
    time: f32,
    dark: f32,
    scale: f32,
    intensity: f32,
    tint_alpha: f32,
};

@group(0) @binding(0) var<uniform> U: Uniforms;

struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> VertexOut {
    let x = f32(vi & 1u);
    let y = f32((vi >> 1u) & 1u);
    var out: VertexOut;
    out.uv = vec2<f32>(x, y);
    out.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    return out;
}

// Continuous-curvature squircle SDF from masterkpg/rust-glass (common.wgsl)
fn sd_squircle(p: vec2<f32>, half: vec2<f32>, r_in: f32, n: f32) -> vec3<f32> {
    let r = max(min(vec2<f32>(r_in), half), vec2<f32>(0.001));
    let s = select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0));
    let q = abs(p) - (half - r);
    if (q.x > 0.0 && q.y > 0.0) {
        let u = q / r;
        let l = pow(pow(u.x, n) + pow(u.y, n), 1.0 / n);
        let k = pow(l, 1.0 - n);
        let g = vec2<f32>(pow(u.x, n - 1.0), pow(u.y, n - 1.0)) * k / r;
        let gl = max(length(g), 1e-5);
        return vec3<f32>((l - 1.0) / gl, s * g / gl);
    }
    let e = q - r;
    if (e.x > e.y) {
        return vec3<f32>(e.x, s.x, 0.0);
    }
    return vec3<f32>(e.y, 0.0, s.y);
}

// Quarter-circle bevel profile from masterkpg/rust-glass (glass.wgsl)
fn bevel(t: f32) -> f32 {
    let u = 1.0 - clamp(t, 0.0, 1.0);
    return 1.0 - sqrt(max(1.0 - u * u, 0.0));
}

fn gauss(x: f32) -> f32 {
    return exp(-x * x);
}

// Luminous environment field refracted through the curved liquid-glass bevel
fn sample_env(uv: vec2<f32>, dark: f32, t: f32) -> vec3<f32> {
    // Gently drifting ambient light lobes matching Naxios Aurora / Obsidian palette
    let p1 = vec2<f32>(0.22 + 0.08 * sin(t * 0.45), 0.18 + 0.06 * cos(t * 0.35));
    let p2 = vec2<f32>(0.82 + 0.07 * cos(t * 0.38), 0.78 + 0.07 * sin(t * 0.42));
    let p3 = vec2<f32>(0.50 + 0.10 * sin(t * 0.25), 0.10);

    let g1 = exp(-dot(uv - p1, uv - p1) * 3.8);
    let g2 = exp(-dot(uv - p2, uv - p2) * 3.2);
    let g3 = exp(-dot(uv - p3, uv - p3) * 5.5);

    // Light Aurora environment (lavender-blue -> warm rose-violet + soft white sheen)
    let light_base = mix(vec3<f32>(0.80, 0.83, 0.96), vec3<f32>(0.93, 0.85, 0.94), uv.x * 0.65 + uv.y * 0.35);
    let light_env = light_base
        + vec3<f32>(0.14, 0.18, 0.28) * g1
        + vec3<f32>(0.22, 0.12, 0.20) * g2
        + vec3<f32>(0.18, 0.20, 0.22) * g3;

    // Dark Obsidian Glass environment (deep slate-indigo + cyan/violet prismatic refractions)
    let dark_base = mix(vec3<f32>(0.08, 0.10, 0.18), vec3<f32>(0.13, 0.11, 0.23), uv.x * 0.6 + uv.y * 0.4);
    let dark_env = dark_base
        + vec3<f32>(0.10, 0.22, 0.38) * g1
        + vec3<f32>(0.22, 0.11, 0.36) * g2
        + vec3<f32>(0.12, 0.18, 0.28) * g3;

    return mix(light_env, dark_env, dark);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let ppp = max(U.scale, 1.0);
    let p = in.uv * U.size;
    let center = U.size * 0.5;
    // Leave tiny margin for soft anti-aliased edge + outer shadow
    let pad = 2.0 * ppp;
    let half = max(center - vec2<f32>(pad), vec2<f32>(1.0));

    let sdf = sd_squircle(p - center, half, U.radius, 4.2);
    let d = sdf.x;
    let n = sdf.yz;
    let cov = smoothstep(0.75, -0.75, d);

    // Soft caustic shadow outside the outline
    var out_col = vec4<f32>(0.0);
    if (cov < 1.0) {
        let ds = sd_squircle(p - center - vec2<f32>(0.0, 2.0 * ppp), half, U.radius, 4.2).x;
        let soft = exp(-max(ds, 0.0) / (4.5 * ppp));
        let sa = soft * mix(0.14, 0.38, U.dark);
        let srgb = mix(vec3<f32>(0.20, 0.18, 0.42), vec3<f32>(0.02, 0.03, 0.08), U.dark);
        out_col = vec4<f32>(srgb * sa, sa);
    }

    if (cov > 0.0) {
        let depth = max(-d, 0.0);
        let bevel_w = min(18.0 * ppp, min(half.x, half.y) * 0.48);
        let b = bevel(depth / max(bevel_w, 1.0));

        // Optical refraction + RGB chromatic dispersion along the curved bevel
        let shift = -b * 0.11 * U.intensity;
        let disp = 0.28 * U.intensity;
        let uv_r = clamp(in.uv + n * shift * (1.0 + disp), vec2<f32>(0.0), vec2<f32>(1.0));
        let uv_g = clamp(in.uv + n * shift, vec2<f32>(0.0), vec2<f32>(1.0));
        let uv_b = clamp(in.uv + n * shift * (1.0 - disp), vec2<f32>(0.0), vec2<f32>(1.0));

        var c = vec3<f32>(
            sample_env(uv_r, U.dark, U.time).r,
            sample_env(uv_g, U.dark, U.time).g,
            sample_env(uv_b, U.dark, U.time).b,
        );

        // Subtle prismatic dispersion highlight right along the curved glass shoulder
        let prism = vec3<f32>(0.55, 0.78, 1.0) * b * mix(0.10, 0.22, U.dark) * U.intensity;
        c += prism;

        // Directional light vector slowly breathing for alive liquid-glass sheen
        let angle = -0.82 + 0.12 * sin(U.time * 0.55);
        let light = vec2<f32>(cos(angle), sin(angle));
        let facing = dot(n, light);
        let near_l = max(facing, 0.0);
        let far_l = max(-facing, 0.0);

        // Inner shadow on near bevel, focused inner glow on far bevel
        let body_w = max(min(min(half.x, half.y) * 0.85, 28.0 * ppp), 1.0);
        let e = 1.0 - smoothstep(0.0, body_w, depth);
        c = c * (1.0 - 0.10 * e * e * near_l);
        c = mix(c, vec3<f32>(1.0), mix(0.24, 0.14, U.dark) * e * e * far_l);

        // Crisp specular Fresnel rim light (rust-glass profile)
        let rw = 1.25 * ppp;
        let fine_line = gauss((depth - rw * 0.55) / (rw * 0.72));
        let soft_rim = exp(-depth / (rw * 3.8));
        let profile = 0.62 * fine_line + 0.38 * soft_rim;
        let dir = 0.85 * pow(near_l, 1.4) + 0.65 * pow(far_l, 1.3);
        let key = 0.26 + 0.74 * min(dir, 1.0);
        let rim_rgb = mix(vec3<f32>(1.0, 1.0, 1.0), vec3<f32>(0.76, 0.88, 1.0), U.dark);
        let rim_a = clamp(mix(0.88, 0.62, U.dark) * key * profile * U.intensity, 0.0, 0.95);
        c = mix(c, rim_rgb, rim_a);

        // Balanced glass body opacity so text & icons stay crystal-clear
        let glass_alpha = clamp(U.tint_alpha + rim_a * 0.35 + b * 0.12, 0.0, 0.98) * cov;
        out_col = vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)) * glass_alpha, glass_alpha)
            + out_col * (1.0 - glass_alpha);
    }

    return out_col;
}
"#;
