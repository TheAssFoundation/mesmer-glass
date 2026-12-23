//! The liquidGL lens as a native iced shader (naughtyduk/liquidGL 88f681a, MIT; see LICENSE-liquidGL).
//! The WGSL is assembled from src/shaders: a header, the lens template (instantiated twice) and the entry point.

use std::time::Instant;

use cosmic::iced::Rectangle;
use cosmic::iced::mouse;
use cosmic::iced::widget::shader::{self, Viewport};

const HEADER_WGSL: &str = include_str!("shaders/header.wgsl");
const LENS_LAYER_WGSL: &str = include_str!("shaders/lens_layer.wgsl");
const FRAGMENT_WGSL: &str = include_str!("shaders/fragment.wgsl");

/// Thirty-six f32 values per lens, see the uniform layout in shaders/header.wgsl.
const UNIFORM_FLOATS: usize = 36;
const UNIFORM_BYTES: u64 = (UNIFORM_FLOATS * 4) as u64;
const SHADOW_OFFSET_PX: f32 = 14.0;
const SHADOW_BLUR_PX: f32 = 18.0;

/// Builds the full WGSL module: header, one lens over the backdrop, entry point. One layer only.
fn build_wgsl() -> String {
    let lens = LENS_LAYER_WGSL
        .replace("__NAME__", "lens_base")
        .replace("__UNDER__", "backdrop");
    format!("{HEADER_WGSL}\n{lens}\n{FRAGMENT_WGSL}")
}

/// GPU state shared by every glass primitive: one uniform buffer per lens, read through one bind group.
pub struct GlassPipeline {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    buffer_bottom: wgpu::Buffer,
}

impl shader::Pipeline for GlassPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let source = build_wgsl();
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("liquidGL lenses"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let make_buffer = |label: &str| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: UNIFORM_BYTES,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let buffer_bottom = make_buffer("mesmer glass bottom lens uniforms");
        let entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mesmer glass layout"),
            entries: &[entry(0)],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mesmer glass bind group"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer_bottom.as_entire_binding(),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mesmer glass pipeline layout"),
            bind_group_layouts: &[&layout],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("mesmer glass pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            bind_group,
            buffer_bottom,
        }
    }
}

/// One lens in physical pixels, as the shader wants it.
#[derive(Debug, Clone, Copy)]
struct Lens {
    centre: (f32, f32),
    size: (f32, f32),
    radius: f32,
    refraction: f32,
    frost: f32,
    aberration: f32,
    magnify: f32,
    tilt: (f32, f32),
    reveal: f32,
    shadow: f32,
}

/// Pointer interaction shared by both lenses: pointer and drag are in the shader's y-up pixel space.
#[derive(Debug, Clone, Copy)]
struct Pointing {
    pointer_px: (f32, f32),
    drag_px: (f32, f32),
    reach: f32,
}

impl Lens {
    fn floats(&self, res: (f32, f32), time: f32, scale: f32, pointing: Pointing) -> [f32; UNIFORM_FLOATS] {
        let bevel_depth = 0.03;
        let bevel_width = 0.12;
        let aberration = self.aberration;
        let specular = 1.0;
        let tint = [0.8_f32, 0.9, 1.0, 0.15];
        [
            res.0, res.1, time, specular, // a
            self.centre.0, self.centre.1, self.size.0, self.size.1, // b
            self.radius, self.refraction, bevel_depth, bevel_width, // c
            aberration, self.frost, 0.0, 0.0, // d
            tint[0], tint[1], tint[2], tint[3], // e
            self.magnify, self.tilt.0, self.tilt.1, 0.0, // f
            pointing.pointer_px.0, pointing.pointer_px.1, pointing.drag_px.0, pointing.drag_px.1, // g
            pointing.reach, 0.0, 0.0, 0.0, // h
            self.reveal, self.shadow, SHADOW_OFFSET_PX * scale, SHADOW_BLUR_PX * scale, // i
        ]
    }
}

/// A lens is at most 70% of the surface in each direction, so a small preview still shows its rim.
/// The tester's full window is larger than that, so it keeps its design size.
fn lens_size(want_w: f32, want_h: f32, surface_w: f32, surface_h: f32) -> (f32, f32) {
    (want_w.min(surface_w * 0.7), want_h.min(surface_h * 0.7))
}

/// The corner radius scales with the lens when the lens is cut down.
fn radius_for(want: f32, size: (f32, f32)) -> f32 {
    want.min(size.0.min(size.1) * 0.25)
}

fn bytes(values: &[f32; UNIFORM_FLOATS]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// One frame of the glass scene.
#[derive(Debug)]
pub struct GlassPrimitive {
    time: f32,
    refraction: f32,
    frost: f32,
    aberration: f32,
    magnify: f32,
    tilt_x: f32,
    tilt_y: f32,
    pointer: Option<(f32, f32)>,
    drag: (f32, f32),
    reveal: f32,
    shadow: f32,
    drift: bool,
}

impl shader::Primitive for GlassPrimitive {
    type Pipeline = GlassPipeline;

    fn prepare(
        &self,
        pipeline: &mut GlassPipeline,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let scale = viewport.scale_factor() as f32;
        let w = bounds.width * scale;
        let h = bounds.height * scale;
        let t = self.time;

        // Pointer and drag come in logical, top-left coordinates; the shader works in physical, y-up pixels.
        let pointing = match self.pointer {
            Some((x, y)) => Pointing {
                pointer_px: (x * scale, (bounds.height - y) * scale),
                drag_px: (self.drag.0 * scale, -self.drag.1 * scale),
                reach: 0.5,
            },
            None => Pointing {
                pointer_px: (0.0, 0.0),
                drag_px: (self.drag.0 * scale, -self.drag.1 * scale),
                reach: 0.0,
            },
        };

        // Bottom lens: drifting.
        // Drift is off by default (the owner asked for a still lens); when on, it is the old sway.
        let (drift_x, drift_y) = if self.drift {
            ((t * 0.5).sin() * w * 0.12, (t * 0.3).cos() * h * 0.08)
        } else {
            (0.0, 0.0)
        };
        let bottom = Lens {
            centre: (w * 0.5 + drift_x, h * 0.5 + drift_y),
            size: lens_size(460.0 * scale, 280.0 * scale, w, h),
            radius: radius_for(70.0 * scale, lens_size(460.0 * scale, 280.0 * scale, w, h)),
            refraction: self.refraction,
            frost: self.frost,
            aberration: self.aberration,
            magnify: self.magnify,
            tilt: (self.tilt_x, self.tilt_y),
            reveal: self.reveal,
            shadow: self.shadow,
        };

        let res = (w, h);
        queue.write_buffer(
            &pipeline.buffer_bottom,
            0,
            &bytes(&bottom.floats(res, t, scale, pointing)),
        );
    }

    fn render(
        &self,
        pipeline: &GlassPipeline,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        clip_bounds: &Rectangle<u32>,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("mesmer glass lens pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipeline.pipeline);
        pass.set_bind_group(0, &pipeline.bind_group, &[]);
        pass.set_scissor_rect(
            clip_bounds.x,
            clip_bounds.y,
            clip_bounds.width,
            clip_bounds.height,
        );
        pass.draw(0..3, 0..1);
    }
}

/// The lens settings, as the popup sets them.
#[derive(Debug, Clone, Copy)]
pub struct Settings {
    pub time: f32,
    pub refraction: f32,
    pub frost: f32,
    /// Colour fringe (chromatic aberration) at the rim, 0 to 1.
    pub aberration: f32,
    pub magnify: f32,
    pub tilt_x: f32,
    pub tilt_y: f32,
    pub reveal: f32,
    pub shadow: f32,
    pub drift: bool,
}

/// The shader program: draws the glass lens for the current settings.
pub struct GlassProgram {
    pub settings: Settings,
}

/// Pointer tracking: the last position and a decaying drag, which gives the viscous feel of upstream's fluid mode.
#[derive(Debug, Default)]
pub struct PointerState {
    last: Option<(f32, f32)>,
    drag: (f32, f32),
}

/// How much of the pointer's movement each event adds to the drag, and how much of the drag is kept per event.
const DRAG_GAIN: f32 = 1.0;
const DRAG_KEEP: f32 = 0.9;
const DRAG_LIMIT: f32 = 60.0;

impl<Message> shader::Program<Message> for GlassProgram {
    type State = PointerState;
    type Primitive = GlassPrimitive;

    fn update(
        &self,
        state: &mut PointerState,
        _event: &cosmic::iced::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<shader::Action<Message>> {
        match cursor.position_in(bounds) {
            Some(p) => {
                if let Some((lx, ly)) = state.last {
                    let dx = (p.x - lx) * DRAG_GAIN;
                    let dy = (p.y - ly) * DRAG_GAIN;
                    state.drag.0 = (state.drag.0 * DRAG_KEEP + dx).clamp(-DRAG_LIMIT, DRAG_LIMIT);
                    state.drag.1 = (state.drag.1 * DRAG_KEEP + dy).clamp(-DRAG_LIMIT, DRAG_LIMIT);
                }
                state.last = Some((p.x, p.y));
            }
            None => {
                state.last = None;
                state.drag = (0.0, 0.0);
            }
        }
        None
    }

    fn draw(&self, state: &PointerState, cursor: mouse::Cursor, bounds: Rectangle) -> GlassPrimitive {
        let s = self.settings;
        GlassPrimitive {
            time: s.time,
            refraction: s.refraction,
            frost: s.frost,
            aberration: s.aberration,
            magnify: s.magnify,
            tilt_x: s.tilt_x,
            tilt_y: s.tilt_y,
            pointer: cursor.position_in(bounds).map(|p| (p.x, p.y)),
            drag: state.drag,
            reveal: s.reveal,
            shadow: s.shadow,
            drift: s.drift,
        }
    }
}

/// Start time for animation, kept by the applet.
pub fn elapsed(start: Instant, now: Instant) -> f32 {
    now.duration_since(start).as_secs_f32()
}
