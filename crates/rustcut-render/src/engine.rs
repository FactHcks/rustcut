use std::collections::HashMap;
use std::sync::mpsc;

use bytemuck::{Pod, Zeroable};
use rustcut_core::{
    us_to_secs, Clip, ClipKind, ClipMask, ColorGrade, EvaluatedLayer, MediaAsset, Project, TimeUs,
    Transform2D, TransitionKind, VfxInstance,
};
use thiserror::Error;
use wgpu::util::DeviceExt;

use crate::lut::Lut3D;
use crate::text_raster::rasterize_text_overlay;
use crate::transform::build_inverse_transform_matrix;

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("No compatible Vulkan/GPU adapter found")]
    NoAdapter,
    #[error("Failed to request GPU device: {0}")]
    DeviceRequest(String),
    #[error("GPU buffer readback failed: {0}")]
    Readback(String),
}

/// Raw RGBA8 CPU image frame (`width * height * 4` bytes).
#[derive(Debug, Clone)]
pub struct RgbaFrame {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl RgbaFrame {
    pub fn solid(width: u32, height: u32, rgba: [u8; 4]) -> Self {
        let mut data = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..(width * height) {
            data.extend_from_slice(&rgba);
        }
        Self {
            width,
            height,
            data,
        }
    }

    /// Generates a cinematic atmospheric studio frame with soft bokeh glow & vignette
    /// for synthetic/demo clips when no file is on disk.
    pub fn synthetic_clip(width: u32, height: u32, base_rgba: [u8; 4], time_sec: f32) -> Self {
        let mut data = vec![0u8; (width * height * 4) as usize];
        let phase = time_sec * 0.9;
        let aspect = width as f32 / height.max(1) as f32;
        let br = base_rgba[0] as f32 / 255.0;
        let bg = base_rgba[1] as f32 / 255.0;
        let bb = base_rgba[2] as f32 / 255.0;

        // Soft drifting cinematic light orbs (aspect-corrected circular glow)
        let orb1 = [0.28 + 0.12 * phase.sin(), 0.36 + 0.08 * (phase * 0.7).cos()];
        let orb2 = [0.74 - 0.10 * (phase * 0.8).cos(), 0.62 + 0.09 * phase.sin()];
        let orb3 = [0.52 + 0.16 * (phase * 0.5).sin(), 0.25 + 0.06 * phase.cos()];

        for y in 0..height {
            let v = y as f32 / height.max(1) as f32;
            for x in 0..width {
                let u = x as f32 / width.max(1) as f32;

                // Deep cinematic twilight gradient
                let top_mix = 1.0 - v;
                let mut r = br * (0.14 + 0.38 * top_mix) + 0.03;
                let mut g = bg * (0.18 + 0.42 * (0.6 * top_mix + 0.4 * u)) + 0.03;
                let mut b = bb * (0.24 + 0.46 * (0.5 + 0.5 * u)) + 0.05;

                // Smooth aspect-corrected radial bokeh blooms
                let d1 = ((u - orb1[0]) * aspect).hypot(v - orb1[1]);
                let d2 = ((u - orb2[0]) * aspect).hypot(v - orb2[1]);
                let d3 = ((u - orb3[0]) * aspect).hypot(v - orb3[1]);

                let glow1 = (-d1 * d1 * 6.0).exp() * 0.42;
                let glow2 = (-d2 * d2 * 5.0).exp() * 0.36;
                let glow3 = (-d3 * d3 * 9.0).exp() * 0.28;

                r += glow1 * (0.2 + br * 0.8) + glow2 * 0.35 + glow3 * 0.15;
                g += glow1 * (0.65 + bg * 0.35) + glow2 * 0.22 + glow3 * 0.75;
                b += glow1 * 0.85 + glow2 * (0.55 + bb * 0.45) + glow3 * 0.90;

                // Subtle horizon light band + vignette
                let horizon = (-((v - 0.68) * 7.5).powi(2)).exp() * 0.10;
                let vig = (1.0 - ((u - 0.5).hypot(v - 0.5) * 1.15).powi(2) * 0.45).clamp(0.35, 1.0);
                r = ((r + horizon) * vig).clamp(0.0, 1.0);
                g = ((g + horizon * 1.1) * vig).clamp(0.0, 1.0);
                b = ((b + horizon * 1.2) * vig).clamp(0.0, 1.0);

                let idx = ((y * width + x) * 4) as usize;
                data[idx] = (r * 255.0) as u8;
                data[idx + 1] = (g * 255.0) as u8;
                data[idx + 2] = (b * 255.0) as u8;
                data[idx + 3] = base_rgba[3];
            }
        }
        Self {
            width,
            height,
            data,
        }
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let idx = ((y.min(self.height - 1) * self.width + x.min(self.width - 1)) * 4) as usize;
        [
            self.data[idx],
            self.data[idx + 1],
            self.data[idx + 2],
            self.data[idx + 3],
        ]
    }
}

/// Callback interface for supplying decoded media frames to the GPU compositor.
pub trait FrameProvider {
    fn fetch_frame(
        &mut self,
        asset: &MediaAsset,
        source_time_us: TimeUs,
        target_w: u32,
        target_h: u32,
    ) -> Option<RgbaFrame>;
}

/// Default provider that returns `None` so `RenderEngine` synthesizes crisp procedural frames.
pub struct SyntheticFrameProvider;

impl FrameProvider for SyntheticFrameProvider {
    fn fetch_frame(
        &mut self,
        _asset: &MediaAsset,
        _source_time_us: TimeUs,
        _target_w: u32,
        _target_h: u32,
    ) -> Option<RgbaFrame> {
        None
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct TransitionUniforms {
    transition_id: u32,
    progress: f32,
    direction: f32,
    intensity: f32,
    aspect: f32,
    time_sec: f32,
    _pad0: f32,
    _pad1: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ColorGradeUniforms {
    exposure: f32,
    contrast: f32,
    highlights: f32,
    shadows: f32,
    whites: f32,
    blacks: f32,
    temp: f32,
    tint: f32,
    saturation: f32,
    vibrance: f32,
    sharpen: f32,
    vignette: f32,
    film_grain: f32,
    lut_intensity: f32,
    time_sec: f32,
    opacity: f32,
    texel_size: [f32; 2],
    _pad: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct VfxUniforms {
    vfx_id: u32,
    intensity: f32,
    param_a: f32,
    param_b: f32,
    key_r: f32,
    key_g: f32,
    key_b: f32,
    similarity: f32,
    smoothness: f32,
    spill: f32,
    time_sec: f32,
    aspect: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CompositeUniforms {
    inv_transform: [[f32; 4]; 4],
    blend_mode: u32,
    opacity: f32,
    flip_x: u32,
    flip_y: u32,
    mask_shape: u32,
    mask_invert: u32,
    mask_rotation: f32,
    mask_feather: f32,
    mask_center: [f32; 2],
    mask_size: [f32; 2],
}

struct GpuTexture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    width: u32,
    height: u32,
}

struct PingPong {
    targets: [GpuTexture; 2],
    current: usize,
}

impl PingPong {
    fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        Self {
            targets: [
                create_render_texture(device, width, height, "ping_pong_0"),
                create_render_texture(device, width, height, "ping_pong_1"),
            ],
            current: 0,
        }
    }

    fn ensure_size(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if self.targets[0].width != width || self.targets[0].height != height {
            *self = Self::new(device, width, height);
        }
    }

    fn read_target(&self) -> &GpuTexture {
        &self.targets[self.current]
    }

    fn write_target(&self) -> &GpuTexture {
        &self.targets[1 - self.current]
    }

    fn swap(&mut self) {
        self.current = 1 - self.current;
    }
}

/// Multi-pass Vulkan `wgpu 31.0.1` offscreen GPU compositing engine with ping-pong targets,
/// 42 WGSL transitions, 13-parameter color grading + 3D LUTs, 9 VFX shaders, and 8 blend modes.
pub struct RenderEngine {
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter_info: wgpu::AdapterInfo,
    sampler: wgpu::Sampler,

    transition_pipeline: wgpu::RenderPipeline,
    transition_bgl: wgpu::BindGroupLayout,

    color_grade_pipeline: wgpu::RenderPipeline,
    color_grade_bgl: wgpu::BindGroupLayout,

    vfx_pipeline: wgpu::RenderPipeline,
    vfx_bgl: wgpu::BindGroupLayout,

    composite_pipeline: wgpu::RenderPipeline,
    composite_bgl: wgpu::BindGroupLayout,

    identity_lut_view: wgpu::TextureView,
    lut_cache: HashMap<String, (wgpu::Texture, wgpu::TextureView)>,

    canvas_pp: PingPong,
    scratch_pp: PingPong,
}

impl RenderEngine {
    pub fn new_headless() -> Result<Self, RenderError> {
        pollster::block_on(Self::new_headless_async())
    }

    async fn new_headless_async() -> Result<Self, RenderError> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        #[cfg(target_os = "windows")]
        {
            desc.backends = wgpu::Backends::VULKAN | wgpu::Backends::DX12;
        }
        #[cfg(not(target_os = "windows"))]
        {
            desc.backends = wgpu::Backends::VULKAN;
        }
        let instance = wgpu::Instance::new(desc);

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
                ..Default::default()
            })
            .await
            .map_err(|_| RenderError::NoAdapter)?;

        let adapter_info = adapter.get_info();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("rustcut_render_device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                ..Default::default()
            })
            .await
            .map_err(|e| RenderError::DeviceRequest(e.to_string()))?;

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("rustcut_linear_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let (transition_bgl, transition_pipeline) = build_transition_pipeline(&device);
        let (color_grade_bgl, color_grade_pipeline) = build_color_grade_pipeline(&device);
        let (vfx_bgl, vfx_pipeline) = build_vfx_pipeline(&device);
        let (composite_bgl, composite_pipeline) = build_composite_pipeline(&device);

        let identity_lut = Lut3D::identity(2);
        let (_id_tex, identity_lut_view) = upload_lut3d(&device, &queue, &identity_lut);

        let canvas_pp = PingPong::new(&device, 640, 360);
        let scratch_pp = PingPong::new(&device, 640, 360);

        Ok(Self {
            device,
            queue,
            adapter_info,
            sampler,
            transition_pipeline,
            transition_bgl,
            color_grade_pipeline,
            color_grade_bgl,
            vfx_pipeline,
            vfx_bgl,
            composite_pipeline,
            composite_bgl,
            identity_lut_view,
            lut_cache: HashMap::new(),
            canvas_pp,
            scratch_pp,
        })
    }

    pub fn adapter_summary(&self) -> String {
        format!(
            "{} ({:?}, {:?})",
            self.adapter_info.name, self.adapter_info.backend, self.adapter_info.device_type
        )
    }

    /// Loads and caches a `.cube` 3D LUT file on the GPU.
    pub fn load_lut_file(&mut self, path: &str) -> Result<(), crate::lut::LutError> {
        if self.lut_cache.contains_key(path) {
            return Ok(());
        }
        let lut = Lut3D::from_cube_file(path)?;
        let pair = upload_lut3d(&self.device, &self.queue, &lut);
        self.lut_cache.insert(path.to_string(), pair);
        Ok(())
    }

    /// Registers an already-parsed `Lut3D` under a cache key.
    pub fn register_lut(&mut self, key: impl Into<String>, lut: &Lut3D) {
        let pair = upload_lut3d(&self.device, &self.queue, lut);
        self.lut_cache.insert(key.into(), pair);
    }

    /// Renders a single GPU transition between two CPU RGBA frames and returns the result frame.
    #[allow(clippy::too_many_arguments)]
    pub fn render_transition_frames(
        &mut self,
        frame_a: &RgbaFrame,
        frame_b: &RgbaFrame,
        kind: TransitionKind,
        progress: f32,
        direction: f32,
        intensity: f32,
        out_w: u32,
        out_h: u32,
    ) -> Result<RgbaFrame, RenderError> {
        let tex_a = upload_rgba_texture(&self.device, &self.queue, frame_a, "trans_a");
        let tex_b = upload_rgba_texture(&self.device, &self.queue, frame_b, "trans_b");
        self.canvas_pp.ensure_size(&self.device, out_w, out_h);

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("transition_encoder"),
            });
        self.encode_transition_pass(
            &mut encoder,
            &tex_a.view,
            &tex_b.view,
            &self.canvas_pp.write_target().view,
            kind,
            progress,
            direction,
            intensity,
            out_w,
            out_h,
            progress,
        );
        self.canvas_pp.swap();
        self.queue.submit(Some(encoder.finish()));

        self.readback_texture(self.canvas_pp.read_target())
    }

    /// Renders a ColorGrade pass (including optional 3D LUT) on an RGBA frame.
    pub fn render_color_grade_frame(
        &mut self,
        frame: &RgbaFrame,
        grade: &ColorGrade,
        lut_override: Option<&Lut3D>,
        time_sec: f32,
    ) -> Result<RgbaFrame, RenderError> {
        let src = upload_rgba_texture(&self.device, &self.queue, frame, "grade_src");
        self.canvas_pp
            .ensure_size(&self.device, frame.width, frame.height);

        let temp_lut = lut_override.map(|l| upload_lut3d(&self.device, &self.queue, l));
        let has_lut = temp_lut.is_some()
            || grade
                .lut_path
                .as_deref()
                .is_some_and(|p| self.lut_cache.contains_key(p));

        if temp_lut.is_none() {
            if let Some(path) = grade.lut_path.clone() {
                let _ = self.load_lut_file(&path);
            }
        }

        let lut_view = if let Some((_, ref v)) = temp_lut {
            v
        } else if let Some(path) = grade.lut_path.as_deref() {
            self.lut_cache
                .get(path)
                .map_or(&self.identity_lut_view, |(_, v)| v)
        } else {
            &self.identity_lut_view
        };

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("color_grade_encoder"),
            });
        self.encode_color_grade_pass(
            &mut encoder,
            &src.view,
            lut_view,
            &self.canvas_pp.write_target().view,
            grade,
            has_lut || grade.lut_path.is_some(),
            time_sec,
            1.0,
            frame.width,
            frame.height,
        );
        self.canvas_pp.swap();
        self.queue.submit(Some(encoder.finish()));

        self.readback_texture(self.canvas_pp.read_target())
    }

    /// Renders a single VFX effect pass on an RGBA frame.
    pub fn render_vfx_frame(
        &mut self,
        frame: &RgbaFrame,
        vfx: &VfxInstance,
        time_sec: f32,
    ) -> Result<RgbaFrame, RenderError> {
        let src = upload_rgba_texture(&self.device, &self.queue, frame, "vfx_src");
        self.canvas_pp
            .ensure_size(&self.device, frame.width, frame.height);

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("vfx_encoder"),
            });
        self.encode_vfx_pass(
            &mut encoder,
            &src.view,
            &self.canvas_pp.write_target().view,
            vfx,
            time_sec,
            frame.width as f32 / frame.height.max(1) as f32,
        );
        self.canvas_pp.swap();
        self.queue.submit(Some(encoder.finish()));

        self.readback_texture(self.canvas_pp.read_target())
    }

    /// Composites `fg` onto `bg` using 2D/2.5D transform matrix, blend mode, and opacity.
    pub fn render_composite_frames(
        &mut self,
        bg: &RgbaFrame,
        fg: &RgbaFrame,
        transform: &Transform2D,
    ) -> Result<RgbaFrame, RenderError> {
        self.render_composite_masked_frames(bg, fg, transform, &ClipMask::default())
    }

    /// Composites `fg` onto `bg` with 2D/2.5D transform, blend mode, opacity, and GPU clip mask.
    pub fn render_composite_masked_frames(
        &mut self,
        bg: &RgbaFrame,
        fg: &RgbaFrame,
        transform: &Transform2D,
        mask: &ClipMask,
    ) -> Result<RgbaFrame, RenderError> {
        let bg_tex = upload_rgba_texture(&self.device, &self.queue, bg, "comp_bg");
        let fg_tex = upload_rgba_texture(&self.device, &self.queue, fg, "comp_fg");
        self.canvas_pp
            .ensure_size(&self.device, bg.width, bg.height);

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("composite_encoder"),
            });
        self.encode_composite_pass(
            &mut encoder,
            &bg_tex.view,
            &fg_tex.view,
            &self.canvas_pp.write_target().view,
            transform,
            mask,
            bg.width as f32 / bg.height.max(1) as f32,
        );
        self.canvas_pp.swap();
        self.queue.submit(Some(encoder.finish()));

        self.readback_texture(self.canvas_pp.read_target())
    }

    /// Full multi-track timeline frame renderer: evaluates all tracks, transitions, transforms,
    /// keyframes, VFX, color grading, LUTs, text/captions, and adjustment layers at `time_us`.
    pub fn render_project_frame(
        &mut self,
        project: &Project,
        time_us: TimeUs,
        width: u32,
        height: u32,
        provider: &mut dyn FrameProvider,
    ) -> Result<RgbaFrame, RenderError> {
        let width = width.max(16);
        let height = height.max(16);
        let aspect = width as f32 / height as f32;
        let time_sec = us_to_secs(time_us) as f32;

        self.canvas_pp.ensure_size(&self.device, width, height);
        self.scratch_pp.ensure_size(&self.device, width, height);

        // Pre-load any referenced .cube LUTs cleanly before encoding
        let layers = project.timeline.evaluate_visual_layers(time_us);
        for layer in &layers {
            match layer {
                EvaluatedLayer::SingleClip { clip, .. }
                | EvaluatedLayer::Adjustment { clip, .. } => {
                    if let Some(p) = clip.color_grade.lut_path.as_deref() {
                        let _ = self.load_lut_file(p);
                    }
                }
                EvaluatedLayer::Transition {
                    left_clip,
                    right_clip,
                    ..
                } => {
                    if let Some(p) = left_clip.color_grade.lut_path.as_deref() {
                        let _ = self.load_lut_file(p);
                    }
                    if let Some(p) = right_clip.color_grade.lut_path.as_deref() {
                        let _ = self.load_lut_file(p);
                    }
                }
            }
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("project_frame_encoder"),
            });

        // Clear initial canvas read target to solid studio black (#0A0A0C)
        {
            let _clear_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear_canvas"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.canvas_pp.read_target().view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.04,
                            g: 0.04,
                            b: 0.05,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }

        for layer in layers {
            match layer {
                EvaluatedLayer::SingleClip {
                    clip,
                    transform,
                    source_time_us,
                    ..
                } => {
                    let raw_frame =
                        obtain_clip_frame(project, clip, time_us, source_time_us, width, height, provider);
                    let processed_tex = self.prepare_clip_texture(
                        &mut encoder,
                        &raw_frame,
                        clip,
                        time_sec,
                        width,
                        height,
                    );
                    self.encode_composite_pass(
                        &mut encoder,
                        &self.canvas_pp.read_target().view,
                        &processed_tex.view,
                        &self.canvas_pp.write_target().view,
                        &transform,
                        &clip.mask,
                        aspect,
                    );
                    self.canvas_pp.swap();
                }

                EvaluatedLayer::Transition {
                    junction,
                    left_clip,
                    right_clip,
                    left_transform,
                    left_source_us,
                    right_source_us,
                    progress,
                    ..
                } => {
                    let frame_a = obtain_clip_frame(
                        project,
                        left_clip,
                        time_us,
                        left_source_us,
                        width,
                        height,
                        provider,
                    );
                    let frame_b = obtain_clip_frame(
                        project,
                        right_clip,
                        time_us,
                        right_source_us,
                        width,
                        height,
                        provider,
                    );

                    let tex_a = self.prepare_clip_texture(
                        &mut encoder,
                        &frame_a,
                        left_clip,
                        time_sec,
                        width,
                        height,
                    );
                    let tex_b = self.prepare_clip_texture(
                        &mut encoder,
                        &frame_b,
                        right_clip,
                        time_sec,
                        width,
                        height,
                    );

                    let trans_out =
                        create_render_texture(&self.device, width, height, "transition_out");
                    self.encode_transition_pass(
                        &mut encoder,
                        &tex_a.view,
                        &tex_b.view,
                        &trans_out.view,
                        junction.kind,
                        progress,
                        junction.direction,
                        junction.intensity,
                        width,
                        height,
                        time_sec,
                    );

                    self.encode_composite_pass(
                        &mut encoder,
                        &self.canvas_pp.read_target().view,
                        &trans_out.view,
                        &self.canvas_pp.write_target().view,
                        &left_transform,
                        &left_clip.mask,
                        aspect,
                    );
                    self.canvas_pp.swap();
                }

                EvaluatedLayer::Adjustment { clip, opacity, .. } => {
                    if !clip.color_grade.is_identity() {
                        let lut_view = clip
                            .color_grade
                            .lut_path
                            .as_deref()
                            .and_then(|p| self.lut_cache.get(p))
                            .map_or(&self.identity_lut_view, |(_, v)| v);
                        self.encode_color_grade_pass(
                            &mut encoder,
                            &self.canvas_pp.read_target().view,
                            lut_view,
                            &self.canvas_pp.write_target().view,
                            &clip.color_grade,
                            clip.color_grade.lut_path.is_some(),
                            time_sec,
                            opacity,
                            width,
                            height,
                        );
                        self.canvas_pp.swap();
                    }
                    for vfx in &clip.vfx {
                        if vfx.enabled {
                            self.encode_vfx_pass(
                                &mut encoder,
                                &self.canvas_pp.read_target().view,
                                &self.canvas_pp.write_target().view,
                                vfx,
                                time_sec,
                                aspect,
                            );
                            self.canvas_pp.swap();
                        }
                    }
                }
            }
        }

        self.queue.submit(Some(encoder.finish()));
        self.readback_texture(self.canvas_pp.read_target())
    }

    fn prepare_clip_texture(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        raw_frame: &RgbaFrame,
        clip: &Clip,
        time_sec: f32,
        width: u32,
        height: u32,
    ) -> GpuTexture {
        let mut current = upload_rgba_texture(&self.device, &self.queue, raw_frame, "clip_raw");
        let aspect = width as f32 / height.max(1) as f32;

        // Color grading pass if non-identity
        if !clip.color_grade.is_identity() {
            let next = create_render_texture(&self.device, width, height, "clip_graded");
            let lut_view = clip
                .color_grade
                .lut_path
                .as_deref()
                .and_then(|p| self.lut_cache.get(p))
                .map_or(&self.identity_lut_view, |(_, v)| v);
            self.encode_color_grade_pass(
                encoder,
                &current.view,
                lut_view,
                &next.view,
                &clip.color_grade,
                clip.color_grade.lut_path.is_some(),
                time_sec,
                1.0,
                width,
                height,
            );
            current = next;
        }

        // VFX chain
        for vfx in &clip.vfx {
            if !vfx.enabled {
                continue;
            }
            let next = create_render_texture(&self.device, width, height, "clip_vfx");
            self.encode_vfx_pass(encoder, &current.view, &next.view, vfx, time_sec, aspect);
            current = next;
        }

        current
    }

    #[allow(clippy::too_many_arguments)]
    fn encode_transition_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view_a: &wgpu::TextureView,
        view_b: &wgpu::TextureView,
        dst_view: &wgpu::TextureView,
        kind: TransitionKind,
        progress: f32,
        direction: f32,
        intensity: f32,
        width: u32,
        height: u32,
        time_sec: f32,
    ) {
        let uniforms = TransitionUniforms {
            transition_id: kind.shader_id(),
            progress,
            direction,
            intensity,
            aspect: width as f32 / height.max(1) as f32,
            time_sec,
            _pad0: 0.0,
            _pad1: 0.0,
        };
        let ubuf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("transition_ubuf"),
                contents: bytemuck::bytes_of(&uniforms),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("transition_bg"),
            layout: &self.transition_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view_a),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(view_b),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: ubuf.as_entire_binding(),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("transition_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.transition_pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }

    #[allow(clippy::too_many_arguments)]
    fn encode_color_grade_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        src_view: &wgpu::TextureView,
        lut_view: &wgpu::TextureView,
        dst_view: &wgpu::TextureView,
        grade: &ColorGrade,
        lut_active: bool,
        time_sec: f32,
        opacity: f32,
        width: u32,
        height: u32,
    ) {
        let uniforms = ColorGradeUniforms {
            exposure: grade.exposure,
            contrast: grade.contrast,
            highlights: grade.highlights,
            shadows: grade.shadows,
            whites: grade.whites,
            blacks: grade.blacks,
            temp: grade.temp,
            tint: grade.tint,
            saturation: grade.saturation,
            vibrance: grade.vibrance,
            sharpen: grade.sharpen,
            vignette: grade.vignette,
            film_grain: grade.film_grain,
            lut_intensity: if lut_active { grade.lut_intensity } else { 0.0 },
            time_sec,
            opacity,
            texel_size: [1.0 / width.max(1) as f32, 1.0 / height.max(1) as f32],
            _pad: [0.0, 0.0],
        };
        let ubuf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("color_grade_ubuf"),
                contents: bytemuck::bytes_of(&uniforms),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("color_grade_bg"),
            layout: &self.color_grade_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(src_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(lut_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: ubuf.as_entire_binding(),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("color_grade_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.color_grade_pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }

    fn encode_vfx_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        src_view: &wgpu::TextureView,
        dst_view: &wgpu::TextureView,
        vfx: &VfxInstance,
        time_sec: f32,
        aspect: f32,
    ) {
        let uniforms = VfxUniforms {
            vfx_id: vfx.kind.shader_id(),
            intensity: vfx.intensity,
            param_a: vfx.param_a,
            param_b: vfx.param_b,
            key_r: vfx.chroma_key.key_color[0],
            key_g: vfx.chroma_key.key_color[1],
            key_b: vfx.chroma_key.key_color[2],
            similarity: vfx.chroma_key.similarity,
            smoothness: vfx.chroma_key.smoothness,
            spill: vfx.chroma_key.spill_suppression,
            time_sec,
            aspect,
        };
        let ubuf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("vfx_ubuf"),
                contents: bytemuck::bytes_of(&uniforms),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("vfx_bg"),
            layout: &self.vfx_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(src_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: ubuf.as_entire_binding(),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("vfx_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.vfx_pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }

    #[allow(clippy::too_many_arguments)]
    fn encode_composite_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        bg_view: &wgpu::TextureView,
        fg_view: &wgpu::TextureView,
        dst_view: &wgpu::TextureView,
        transform: &Transform2D,
        mask: &ClipMask,
        aspect: f32,
    ) {
        let inv = build_inverse_transform_matrix(transform, aspect);
        let uniforms = CompositeUniforms {
            inv_transform: inv.to_cols_array_2d(),
            blend_mode: transform.blend_mode.shader_id(),
            opacity: transform.opacity,
            flip_x: u32::from(transform.flip_x),
            flip_y: u32::from(transform.flip_y),
            mask_shape: mask.shape.shader_id(),
            mask_invert: u32::from(mask.invert),
            mask_rotation: mask.rotation_deg.to_radians(),
            mask_feather: mask.feather,
            mask_center: mask.center,
            mask_size: mask.size,
        };
        let ubuf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("composite_ubuf"),
                contents: bytemuck::bytes_of(&uniforms),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("composite_bg"),
            layout: &self.composite_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(bg_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(fg_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: ubuf.as_entire_binding(),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("composite_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.composite_pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }

    fn readback_texture(&self, target: &GpuTexture) -> Result<RgbaFrame, RenderError> {
        let unpadded_bpr = target.width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bpr = unpadded_bpr.div_ceil(align) * align;
        let buf_size = (padded_bpr * target.height) as u64;

        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback_staging"),
            size: buf_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("readback_encoder"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr),
                    rows_per_image: Some(target.height),
                },
            },
            wgpu::Extent3d {
                width: target.width,
                height: target.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));

        let slice = staging.slice(..);
        let (tx, rx) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv()
            .map_err(|e| RenderError::Readback(e.to_string()))?
            .map_err(|e| RenderError::Readback(e.to_string()))?;

        let mapped = slice
            .get_mapped_range()
            .map_err(|e| RenderError::Readback(e.to_string()))?;
        let mut data = Vec::with_capacity((unpadded_bpr * target.height) as usize);
        for row in 0..target.height as usize {
            let start = row * padded_bpr as usize;
            data.extend_from_slice(&mapped[start..start + unpadded_bpr as usize]);
        }
        drop(mapped);
        staging.unmap();

        Ok(RgbaFrame {
            width: target.width,
            height: target.height,
            data,
        })
    }
}

fn obtain_clip_frame(
    project: &Project,
    clip: &Clip,
    time_us: TimeUs,
    source_time_us: TimeUs,
    width: u32,
    height: u32,
    provider: &mut dyn FrameProvider,
) -> RgbaFrame {
    if matches!(clip.kind, ClipKind::Text | ClipKind::Sticker) {
        if let Some(style) = &clip.text {
            let local = (time_us - clip.timeline_start_us).clamp(0, clip.duration_us);
            let progress = if clip.duration_us > 0 {
                (local as f32 / clip.duration_us as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let data = rasterize_text_overlay(style, width, height, progress);
            return RgbaFrame {
                width,
                height,
                data,
            };
        }
    }

    if let Some(media_id) = clip.media_id {
        if let Some(asset) = project.media_pool.get(&media_id) {
            if let Some(decoded) = provider.fetch_frame(asset, source_time_us, width, height) {
                return decoded;
            }
            return RgbaFrame::synthetic_clip(
                width,
                height,
                asset.placeholder_rgba,
                us_to_secs(source_time_us) as f32,
            );
        }
    }

    RgbaFrame::synthetic_clip(
        width,
        height,
        clip.clip_color,
        us_to_secs(source_time_us) as f32,
    )
}

fn create_render_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    label: &str,
) -> GpuTexture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    GpuTexture {
        texture,
        view,
        width,
        height,
    }
}

fn upload_rgba_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    frame: &RgbaFrame,
    label: &str,
) -> GpuTexture {
    let tex = create_render_texture(device, frame.width, frame.height, label);
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &tex.texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &frame.data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(frame.width * 4),
            rows_per_image: Some(frame.height),
        },
        wgpu::Extent3d {
            width: frame.width,
            height: frame.height,
            depth_or_array_layers: 1,
        },
    );
    tex
}

fn upload_lut3d(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    lut: &Lut3D,
) -> (wgpu::Texture, wgpu::TextureView) {
    let size = lut.size;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rustcut_lut3d"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: size,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &lut.data_rgba8,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size * 4),
            rows_per_image: Some(size),
        },
        wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: size,
        },
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn create_fullscreen_pipeline(
    device: &wgpu::Device,
    label: &str,
    wgsl_source: &str,
    bgl: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(wgsl_source.into()),
    });
    if let Some(err) = pollster::block_on(scope.pop()) {
        let info = pollster::block_on(shader.get_compilation_info());
        for msg in &info.messages {
            eprintln!("WGSL [{label}] {:?}: {}", msg.location, msg.message);
        }
        panic!("Shader compilation failed for '{label}': {err}");
    }
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(bgl)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8Unorm,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn build_transition_pipeline(device: &wgpu::Device) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("transition_bgl"),
        entries: &[
            tex2d_entry(0),
            tex2d_entry(1),
            sampler_entry(2),
            uniform_entry(3),
        ],
    });
    let pipeline = create_fullscreen_pipeline(
        device,
        "transition_pipeline",
        include_str!("shaders/transitions.wgsl"),
        &bgl,
    );
    (bgl, pipeline)
}

fn build_color_grade_pipeline(device: &wgpu::Device) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("color_grade_bgl"),
        entries: &[
            tex2d_entry(0),
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            sampler_entry(2),
            uniform_entry(3),
        ],
    });
    let pipeline = create_fullscreen_pipeline(
        device,
        "color_grade_pipeline",
        include_str!("shaders/color_grade.wgsl"),
        &bgl,
    );
    (bgl, pipeline)
}

fn build_vfx_pipeline(device: &wgpu::Device) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("vfx_bgl"),
        entries: &[tex2d_entry(0), sampler_entry(1), uniform_entry(2)],
    });
    let pipeline = create_fullscreen_pipeline(
        device,
        "vfx_pipeline",
        include_str!("shaders/vfx.wgsl"),
        &bgl,
    );
    (bgl, pipeline)
}

fn build_composite_pipeline(device: &wgpu::Device) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("composite_bgl"),
        entries: &[
            tex2d_entry(0),
            tex2d_entry(1),
            sampler_entry(2),
            uniform_entry(3),
        ],
    });
    let pipeline = create_fullscreen_pipeline(
        device,
        "composite_pipeline",
        include_str!("shaders/composite.wgsl"),
        &bgl,
    );
    (bgl, pipeline)
}

fn tex2d_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}
