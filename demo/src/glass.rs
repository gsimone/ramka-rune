//! The chrome's glass backdrop (UI-613, UI-614): Chrome's `backdrop-filter: blur(40px) saturate(1.5)`.
//!
//! Chrome filters the backdrop *inside the element's border box only*: the blur's input is the backdrop
//! clipped to the box with mirrored edges, so nothing outside the button bleeds in, then `saturate(1.5)`
//! (the Filter Effects matrix on sRGB values), then the element's fill, border and shadows paint over it.
//! Rune's `El::backdrop_blur` samples the window around the element (the neighbouring slide's sky tinted the
//! dark glass blue) and has no saturate, so the glass elements are effect slots (`El::effect` with a backdrop
//! copy, ahead of their own fill) and this compositor draws the filtered backdrop there. Everything else is
//! Rune's default frame.
use std::collections::HashMap;

use rune::render::EffectSite;
use rune::{Compositor, Frame};

use crate::app::DemoApp;

/// `El::effect` mark of a glass backdrop slot.
pub const GLASS_MARK: u32 = 0x6c61_7373;
/// CSS `blur(40px)` (`backdrop-blur-2xl`).
pub const GLASS_BLUR_PX: f32 = 40.0;
/// CSS `saturate(1.5)` (`backdrop-saturate-150`).
pub const GLASS_SATURATE: f32 = 1.5;

const SHADER: &str = r#"
struct U {
    rect: vec4<f32>,    // slot box in window device pixels: x, y, w, h
    p: vec4<f32>,       // sigma px, saturate, opacity, corner radius px
    q: vec4<f32>,       // srgb_blend (1 = values are sRGB-encoded), clip x0, y0, x1 (window px)
    r: vec4<f32>,       // clip y1, this pass's window origin x, y, unused
    s: vec4<f32>,       // this pass's size w, h, unused, unused
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var bd: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let c = vec2<f32>(f32(i & 1u), f32(i >> 1u));
    let px = u.rect.xy + c * u.rect.zw - u.r.yz;
    let ndc = vec2<f32>(px.x / u.s.x * 2.0 - 1.0, 1.0 - px.y / u.s.y * 2.0);
    return vec4<f32>(ndc, 0.0, 1.0);
}

fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}
fn to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((max(c, vec3<f32>(0.0)) + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

// Gaussian weight of a source pixel centre `s` (0 ≤ s < n) at output `x`, the input mirrored at 0 and n.
fn folded(x: f32, s: f32, n: f32, sigma: f32) -> f32 {
    var w = 0.0;
    for (var k = -3; k <= 3; k++) {
        let o = 2.0 * f32(k) * n;
        let a = (x - (o + s)) / sigma;
        let b = (x - (o - s)) / sigma;
        w += exp(-0.5 * a * a) + exp(-0.5 * b * b);
    }
    return w;
}

@fragment fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let w = u.rect.z;
    let h = u.rect.w;
    let win = pos.xy + u.r.yz;
    let local = win - u.rect.xy;
    // Rounded-box coverage (1 px antialiased edge) and the clip rectangle.
    let half = vec2<f32>(w, h) * 0.5;
    let rad = min(u.p.w, min(half.x, half.y));
    let d = abs(local - half) - (half - vec2<f32>(rad));
    let dist = length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - rad;
    var cover = clamp(0.5 - dist, 0.0, 1.0);
    if (win.x < u.q.y || win.y < u.q.z || win.x > u.q.w || win.y > u.r.x) { cover = 0.0; }
    if (cover <= 0.0) { discard; }
    let sigma = max(u.p.x, 0.5);
    // 2 × 2 blocks read with one bilinear tap at their centre.
    let nx = max(1, i32(ceil(w / 2.0)));
    let ny = max(1, i32(ceil(h / 2.0)));
    let size = vec2<f32>(textureDimensions(bd));
    var acc = vec4<f32>(0.0);
    var wsum = 0.0;
    for (var j = 0; j < ny; j++) {
        let sy = min(f32(j) * 2.0 + 1.0, h - 0.5);
        let wy = folded(local.y, sy, h, sigma);
        for (var i = 0; i < nx; i++) {
            let sx = min(f32(i) * 2.0 + 1.0, w - 0.5);
            let wt = wy * folded(local.x, sx, w, sigma);
            // The backdrop copy is window-sized, its pixels at window coordinates.
            let uv = (u.rect.xy + vec2<f32>(sx, sy)) / size;
            var c = textureSampleLevel(bd, smp, uv, 0.0);
            if (u.q.x < 0.5) { c = vec4<f32>(to_srgb(c.rgb / max(c.a, 1e-5)) * c.a, c.a); }
            acc += c * wt;
            wsum += wt;
        }
    }
    let m = acc / max(wsum, 1e-6);
    // saturate(s) on the unpremultiplied sRGB colour (Filter Effects 1, §13.1.1).
    let s = u.p.y;
    let rgb = m.rgb / max(m.a, 1e-5);
    let sat = mat3x3<f32>(
        vec3<f32>(0.213 + 0.787 * s, 0.213 - 0.213 * s, 0.213 - 0.213 * s),
        vec3<f32>(0.715 - 0.715 * s, 0.715 + 0.285 * s, 0.715 - 0.715 * s),
        vec3<f32>(0.072 - 0.072 * s, 0.072 - 0.072 * s, 0.072 + 0.928 * s),
    );
    var out = clamp(sat * rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    if (u.q.x < 0.5) { out = to_linear(out); }
    let a = m.a * u.p.z * cover;
    return vec4<f32>(out * a, a);
}
"#;

/// Uniform slots per frame (256-byte dynamic offsets).
const SLOTS: usize = 16;
const STRIDE: u64 = 256;

struct Gpu {
    key: rune::compose::DeviceKey,
    module: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    pipe_layout: wgpu::PipelineLayout,
    pipelines: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    uniforms: wgpu::Buffer,
    sampler: wgpu::Sampler,
}

impl Gpu {
    fn new(device: &wgpu::Device, key: rune::compose::DeviceKey) -> Gpu {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ramka glass"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ramka glass"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(80),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ramka glass"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ramka glass"),
            size: STRIDE * SLOTS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ramka glass"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Gpu {
            key,
            module,
            layout,
            pipe_layout,
            pipelines: HashMap::new(),
            uniforms,
            sampler,
        }
    }

    fn pipeline(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> &wgpu::RenderPipeline {
        let (module, layout) = (&self.module, &self.pipe_layout);
        self.pipelines.entry(format).or_insert_with(|| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("ramka glass"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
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
                multiview_mask: None,
                cache: None,
            })
        })
    }
}

/// The demo's compositor: Rune's frame, with the glass backdrop drawn at its slots.
#[derive(Default)]
pub struct GlassCompositor {
    gpu: Option<Gpu>,
}

impl Compositor<DemoApp> for GlassCompositor {
    fn render(&mut self, f: &mut Frame<'_, DemoApp>) {
        if f.effect_slots().next().is_none() {
            f.draw_ui();
            return;
        }
        let key = f.device_key();
        if self.gpu.as_ref().is_none_or(|g| g.key != key) {
            self.gpu = Some(Gpu::new(f.device, key));
        }
        let gpu = self.gpu.as_mut().expect("glass gpu");
        let (device, queue) = (f.device, f.queue);
        let clear = f.rt.clear_color();
        f.ui.set_fade_stops(f.rt.fade_stops());
        f.ui.prepare(device, queue, &mut f.rt.text.atlas, &f.rt.instances, f.size);
        let mut slot = 0usize;
        f.ui.draw_with(f.encoder, f.target, clear, &mut |pass, site| {
            if site.mark != GLASS_MARK || slot >= SLOTS {
                return;
            }
            let Some(backdrop) = site.backdrop else {
                return;
            };
            draw_slot(gpu, device, queue, pass, site, backdrop, slot);
            slot += 1;
        });
    }

    fn release_gpu(&mut self) {
        self.gpu = None;
    }

    fn draws_own(&self) -> bool {
        false
    }
}

fn draw_slot(
    gpu: &mut Gpu,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pass: &mut wgpu::RenderPass<'_>,
    site: &EffectSite<'_>,
    backdrop: &wgpu::TextureView,
    slot: usize,
) {
    let i = site.instance;
    let [ox, oy] = site.origin;
    let rect = i.rect;
    let radius = i.radii.iter().fold(0.0f32, |m, r| m.max(r.abs()));
    let sigma = GLASS_BLUR_PX * site.scale;
    let clip = i.clip;
    let data: [f32; 20] = [
        rect[0],
        rect[1],
        rect[2],
        rect[3],
        sigma,
        GLASS_SATURATE,
        site.opacity,
        radius,
        if site.srgb_blend { 1.0 } else { 0.0 },
        clip[0],
        clip[1],
        clip[2],
        clip[3],
        ox,
        oy,
        0.0,
        site.size[0] as f32,
        site.size[1] as f32,
        0.0,
        0.0,
    ];
    let mut bytes = [0u8; 80];
    for (n, v) in data.iter().enumerate() {
        bytes[n * 4..n * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
    let offset = STRIDE * slot as u64;
    queue.write_buffer(&gpu.uniforms, offset, &bytes);
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ramka glass"),
        layout: &gpu.layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &gpu.uniforms,
                    offset: 0,
                    size: wgpu::BufferSize::new(80),
                }),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(backdrop),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(&gpu.sampler),
            },
        ],
    });
    let pipeline = gpu.pipeline(device, site.format).clone();
    pass.set_pipeline(&pipeline);
    pass.set_bind_group(0, Some(&bind), &[offset as u32]);
    pass.draw(0..4, 0..1);
}
