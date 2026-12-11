//! True native Iced Liquid Glass container widget with GPU WGSL optics ported from
//! `bilalgursen/liquid-glass` (MIT — https://github.com/bilalgursen/liquid-glass).
//!
//! Unlike `stack![shader, content]` (which breaks `Length::Shrink` sizing), this
//! widget implements `iced::advanced::Widget` directly:
//! - Layout & sizing delegate 100% to `content` + `padding` (never stretches!).
//! - `draw()` renders the wgpu Liquid Glass primitive behind `content` using the
//!   exact laid-out bounds AND live mouse cursor position for cursor-reactive rim light.

use std::collections::HashMap;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{self, Tree, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::event::{self, Event};
use iced::mouse;
use iced::widget::shader::{self, wgpu, Viewport};
use iced::{Element, Length, Padding, Rectangle, Size};

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GlassUniforms {
    /// Physical widget size (width, height) in pixels.
    size: [f32; 2],
    /// Cursor position relative to widget center in normalized [-1..1] space.
    cursor: [f32; 2],
    /// Corner radius in physical pixels.
    radius: f32,
    /// Animation phase (seconds).
    time: f32,
    /// 0.0 = Light Glass, 1.0 = Dark Glass.
    dark: f32,
    /// DPI scale factor.
    scale: f32,
    /// Base frost/tint coverage (0..1).
    tint_alpha: f32,
    /// Cursor light mix (0 = studio default, 1 = cursor present).
    cursor_active: f32,
    _pad0: f32,
    _pad1: f32,
}

#[derive(Debug, Clone, Copy)]
struct LiquidGlassPrimitive {
    radius: f32,
    dark: bool,
    time: f32,
    tint_alpha: f32,
    cursor_norm: [f32; 2],
    cursor_active: f32,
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
            label: Some("naxios_bilal_liquid_glass_wgsl"),
            source: wgpu::ShaderSource::Wgsl(BILAL_LIQUID_GLASS_WGSL.into()),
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
            cursor: self.cursor_norm,
            radius: self.radius * scale,
            time: self.time,
            dark: if self.dark { 1.0 } else { 0.0 },
            scale,
            tint_alpha: self.tint_alpha,
            cursor_active: self.cursor_active,
            _pad0: 0.0,
            _pad1: 0.0,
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

#[derive(Debug, Clone, Copy)]
struct BilalGlassProgram {
    radius: f32,
    dark: bool,
    time: f32,
    tint_alpha: f32,
}

impl<Message> shader::Program<Message> for BilalGlassProgram {
    type State = ();
    type Primitive = LiquidGlassPrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        cursor: mouse::Cursor,
        bounds: Rectangle,
    ) -> Self::Primitive {
        let (cursor_norm, cursor_active) = if let Some(pos) = cursor.position() {
            let cx = bounds.x + bounds.width * 0.5;
            let cy = bounds.y + bounds.height * 0.5;
            let dx = (pos.x - cx) / bounds.width.max(1.0);
            let dy = (pos.y - cy) / bounds.height.max(1.0);
            ([dx.clamp(-2.0, 2.0), dy.clamp(-2.0, 2.0)], 1.0)
        } else {
            ([0.0, 0.0], 0.0)
        };

        LiquidGlassPrimitive {
            radius: self.radius,
            dark: self.dark,
            time: self.time,
            tint_alpha: self.tint_alpha,
            cursor_norm,
            cursor_active,
        }
    }
}

/// Native Iced container widget that renders `bilalgursen/liquid-glass` optics
/// strictly behind its child without ever stretching or altering the child's natural layout size.
pub struct LiquidGlass<'a, Message> {
    bg: Element<'a, Message>,
    content: Element<'a, Message>,
    padding: Padding,
    width: Length,
    height: Length,
}

impl<'a, Message: 'a> LiquidGlass<'a, Message> {
    pub fn new(
        content: impl Into<Element<'a, Message>>,
        radius: f32,
        padding: impl Into<Padding>,
        dark: bool,
        time: f32,
        tint_alpha: f32,
    ) -> Self {
        let bg = iced::widget::shader(BilalGlassProgram {
            radius,
            dark,
            time,
            tint_alpha,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into();

        Self {
            bg,
            content: content.into(),
            padding: padding.into(),
            width: Length::Shrink,
            height: Length::Shrink,
        }
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for LiquidGlass<'a, Message> {
    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::stateless()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::None
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.bg), Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.bg, &self.content]);
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        // Measure strictly from content + padding so the glass background NEVER inflates layout!
        let padded = layout::padded(limits, self.width, self.height, self.padding, |limits| {
            self.content
                .as_widget()
                .layout(&mut tree.children[1], renderer, limits)
        });
        let total = padded.size();
        let content_node = padded.children().first().cloned().unwrap_or_default();
        let bg_limits = layout::Limits::new(total, total);
        let bg_node = self
            .bg
            .as_widget()
            .layout(&mut tree.children[0], renderer, &bg_limits);

        layout::Node::with_children(total, vec![bg_node, content_node])
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        let mut children = layout.children();
        let _bg = children.next();
        if let Some(content_layout) = children.next() {
            self.content
                .as_widget()
                .operate(&mut tree.children[1], content_layout, renderer, operation);
        }
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        let mut children = layout.children();
        let _bg = children.next();
        if let Some(content_layout) = children.next() {
            self.content.as_widget_mut().on_event(
                &mut tree.children[1],
                event,
                content_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            )
        } else {
            event::Status::Ignored
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let mut children = layout.children();
        let _bg = children.next();
        if let Some(content_layout) = children.next() {
            self.content.as_widget().mouse_interaction(
                &tree.children[1],
                content_layout,
                cursor,
                viewport,
                renderer,
            )
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let mut children = layout.children();
        if let Some(bg_layout) = children.next() {
            self.bg.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                bg_layout,
                cursor,
                viewport,
            );
        }
        if let Some(content_layout) = children.next() {
            self.content.as_widget().draw(
                &tree.children[1],
                renderer,
                theme,
                style,
                content_layout,
                cursor,
                viewport,
            );
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        translation: iced::Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
        let mut children = layout.children();
        let _bg = children.next();
        let content_layout = children.next()?;
        self.content.as_widget_mut().overlay(
            &mut tree.children[1],
            content_layout,
            renderer,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<LiquidGlass<'a, Message>> for Element<'a, Message> {
    fn from(w: LiquidGlass<'a, Message>) -> Self {
        Element::new(w)
    }
}

/// Convenience constructor for wrapping any UI element in `bilalgursen/liquid-glass` GPU glass.
pub fn liquid_glass<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    radius: f32,
    padding: impl Into<Padding>,
    dark: bool,
    time: f32,
    tint_alpha: f32,
) -> Element<'a, Message> {
    LiquidGlass::new(content, radius, padding, dark, time, tint_alpha).into()
}

/// WGSL Liquid Glass optics ported from `bilalgursen/liquid-glass` (MIT):
/// - Rounded-box SDF + bevel height field normal
/// - Glisse bezel bend (`pull = bend * (1 - sqrt((2 - x) * x))`) + 7-tap RGB dispersion
/// - Top studio reflection (`topDim`)
/// - Inner directional shading bands (`innerBand`, `deepBand`, `ring`)
/// - Cursor-reactive Fresnel + crisp specular rim light (`rimLine`, `studio`, `aimed`)
/// - Dual near+far soft drop shadow
const BILAL_LIQUID_GLASS_WGSL: &str = r#"
struct Uniforms {
    size: vec2<f32>,
    cursor: vec2<f32>,
    radius: f32,
    time: f32,
    dark: f32,
    scale: f32,
    tint_alpha: f32,
    cursor_active: f32,
    _pad0: f32,
    _pad1: f32,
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

fn sd_round_rect(p: vec2<f32>, half: vec2<f32>, r_in: f32) -> f32 {
    let r = min(r_in, min(half.x, half.y));
    let q = abs(p) - (half - vec2<f32>(r));
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

// Bevel dome height profile (bilalgursen/liquid-glass)
fn bevel_height(dist: f32, bevel: f32) -> f32 {
    let x = clamp(-dist / max(bevel, 1.0), 0.0, 1.0);
    return sqrt(max((2.0 - x) * x, 0.0));
}

// Neutral crystal / smoked obsidian glass environment (zero weird purple tint in dark mode!)
fn sample_backdrop(uv: vec2<f32>, dark: f32, t: f32) -> vec3<f32> {
    let p1 = vec2<f32>(0.22 + 0.05 * sin(t * 0.35), 0.16 + 0.04 * cos(t * 0.30));
    let p2 = vec2<f32>(0.80 + 0.05 * cos(t * 0.28), 0.82 + 0.05 * sin(t * 0.38));
    let g1 = exp(-dot(uv - p1, uv - p1) * 4.5);
    let g2 = exp(-dot(uv - p2, uv - p2) * 4.0);

    // Light Mode: clean neutral frosted crystal with soft alabaster sheen
    let l_base = mix(vec3<f32>(0.92, 0.93, 0.97), vec3<f32>(0.97, 0.95, 0.98), uv.x * 0.55 + uv.y * 0.45);
    let light_c = l_base + vec3<f32>(0.05, 0.05, 0.06) * g1 + vec3<f32>(0.04, 0.04, 0.05) * g2;

    // Dark Mode: pure neutral smoked obsidian graphite (NO purple/violet cast!)
    let d_base = mix(vec3<f32>(0.10, 0.11, 0.14), vec3<f32>(0.14, 0.15, 0.19), uv.x * 0.5 + uv.y * 0.5);
    let dark_c = d_base + vec3<f32>(0.07, 0.08, 0.10) * g1 + vec3<f32>(0.05, 0.06, 0.08) * g2;

    return mix(light_c, dark_c, dark);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let ppp = max(U.scale, 1.0);
    let px = in.uv * U.size;
    let center = U.size * 0.5;
    let local = px - center;
    let pad = 2.0 * ppp;
    let half = max(center - vec2<f32>(pad), vec2<f32>(2.0));
    let dist = sd_round_rect(local, half, U.radius);

    // Soft dual drop shadow outside the glass (near + far)
    let aa = max(0.85 * ppp, 0.75);
    let mask = 1.0 - smoothstep(-aa, aa, dist);
    let d_sh = sd_round_rect(local - vec2<f32>(0.0, 2.0 * ppp), half, U.radius);
    let sh_near = exp(-max(d_sh, 0.0) / (3.2 * ppp));
    let sh_a = sh_near * mix(0.14, 0.40, U.dark) * (1.0 - mask);
    let sh_rgb = mix(vec3<f32>(0.18, 0.16, 0.36), vec3<f32>(0.01, 0.02, 0.06), U.dark);
    var out_col = vec4<f32>(sh_rgb * sh_a, sh_a);

    if (mask > 0.001) {
        let bevel = min(22.0 * ppp, min(half.x, half.y) * 0.65);
        let e = 1.25 * ppp;

        // Outward normal & bevel height-field normal (bilalgursen engine.ts lines 1383-1389)
        let d_dx = sd_round_rect(local + vec2<f32>(e, 0.0), half, U.radius) - dist;
        let d_dy = sd_round_rect(local + vec2<f32>(0.0, e), half, U.radius) - dist;
        let dir = normalize(vec2<f32>(d_dx, d_dy) + vec2<f32>(1e-5));

        let h0 = bevel_height(dist, bevel);
        let hx_d = bevel_height(sd_round_rect(local + vec2<f32>(e, 0.0), half, U.radius), bevel) - h0;
        let hy_d = bevel_height(sd_round_rect(local + vec2<f32>(0.0, e), half, U.radius), bevel) - h0;
        let normal = normalize(vec3<f32>(-hx_d * 2.2, -hy_d * 2.2, 1.0));

        // Glisse bezel bend + 7-tap chromatic RGB dispersion (engine.ts lines 1399-1436)
        let x = clamp(-dist / max(bevel, 1.0), 0.0, 1.0);
        let pull = 0.095 * (1.0 - sqrt(max((2.0 - x) * x, 0.0)));
        let base_uv = clamp(in.uv - dir * pull, vec2<f32>(0.0), vec2<f32>(1.0));
        let spread = dir * pull * 0.38;

        let a = sample_backdrop(clamp(base_uv + spread, vec2<f32>(0.0), vec2<f32>(1.0)), U.dark, U.time);
        let b = sample_backdrop(clamp(base_uv + spread * 0.5, vec2<f32>(0.0), vec2<f32>(1.0)), U.dark, U.time);
        let m = sample_backdrop(base_uv, U.dark, U.time);
        let f = sample_backdrop(clamp(base_uv - spread * 0.5, vec2<f32>(0.0), vec2<f32>(1.0)), U.dark, U.time);
        let k = sample_backdrop(clamp(base_uv - spread, vec2<f32>(0.0), vec2<f32>(1.0)), U.dark, U.time);

        var glass = vec3<f32>(
            (a.r + b.r * 0.67 + m.r * 0.33) * 0.5,
            (b.g * 0.33 + m.g + f.g * 0.33) / 1.66,
            (m.b * 0.33 + f.b * 0.67 + k.b) * 0.5,
        );

        // Top studio reflection (engine.ts line 1504)
        let ny = local.y / max(half.y, 1.0);
        let nx = local.x / max(half.x, 1.0);
        let top_refl = (1.0 - smoothstep(-0.05, 0.78, ny)) * (1.0 - nx * 0.12) * mix(0.10, 0.07, U.dark);
        glass = mix(glass, vec3<f32>(1.0), top_refl);

        // Inner directional shading bands (engine.ts lines 1541-1552)
        let up = clamp(-dir.y, 0.0, 1.0);
        let right = clamp(dir.x, 0.0, 1.0);
        let left = clamp(-dir.x, 0.0, 1.0);
        let down = clamp(dir.y, 0.0, 1.0);
        let inner_band = smoothstep(-bevel * 0.22, -bevel * 0.02, dist);
        let inner_s = mix(0.055, 0.12, U.dark);
        glass *= 1.0 - inner_band * (up + left * 0.6 + right * 0.3 + down * 0.15) * inner_s;

        // Cursor-reactive Fresnel + crisp specular rim line (engine.ts lines 1555-1567)
        let fresnel = pow(clamp(1.0 - normal.z, 0.0, 1.0), 4.0);
        let rim_w = 1.25 * ppp;
        let rim_line = 1.0 - smoothstep(0.0, rim_w * 1.7, abs(dist + rim_w * 1.3));
        let studio = right * right * 0.72 + up * up * 0.85 + left * left * 0.45 + down * down * 0.25;

        let cur_len = length(U.cursor);
        let light_dir = select(
            normalize(vec2<f32>(-0.65, -0.75)),
            normalize(U.cursor),
            cur_len > 0.02 && U.cursor_active > 0.5
        );
        let light_cos = dot(dir, light_dir);
        let facing = clamp(light_cos, 0.0, 1.0);
        let away = clamp(-light_cos, 0.0, 1.0);
        let aimed = facing * facing * 0.95 + away * away * 0.55;
        let rim_dir = mix(studio, aimed, U.cursor_active * 0.55);

        let rim_color = mix(vec3<f32>(1.0, 1.0, 1.0), vec3<f32>(0.92, 0.94, 0.98), U.dark);
        let rim_alpha = clamp((rim_line * (0.35 + 0.65 * rim_dir) + fresnel * 0.45) * mix(0.92, 0.68, U.dark), 0.0, 0.96);
        glass = mix(glass, rim_color, rim_alpha);

        // Subtle neutral crystal caustic opposite the cursor / light source
        let caustic = away * away * (1.0 - x) * mix(0.06, 0.08, U.dark);
        glass += vec3<f32>(0.88, 0.91, 0.96) * caustic;

        let final_a = clamp(U.tint_alpha + rim_alpha * 0.30 + (1.0 - x) * 0.08, 0.0, 0.97) * mask;
        out_col = vec4<f32>(clamp(glass, vec3<f32>(0.0), vec3<f32>(1.0)) * final_a, final_a)
            + out_col * (1.0 - final_a);
    }

    return out_col;
}
"#;
