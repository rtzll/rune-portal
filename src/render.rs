use crate::World;
use rune::compose::{Compositor, DeviceKey, Frame};
use rune::wgpu as gpu;

#[derive(Default)]
pub struct Scene {
    gpu: Option<Resources>,
    active: bool,
    reported: bool,
    energy: f32,
    contact: f32,
    pull: [f32; 2],
    stretch: [[f32; 2]; 2],
    entry: Option<usize>,
}
struct Resources {
    key: DeviceKey,
    format: gpu::TextureFormat,
    vertices: gpu::Buffer,
    pipeline: gpu::RenderPipeline,
}
impl Resources {
    fn new(f: &Frame<'_, World>) -> Self {
        let vertices = f.device.create_buffer(&gpu::BufferDescriptor {
            label: Some("Portal pair"),
            size: 4 * 16 * 4,
            usage: gpu::BufferUsages::VERTEX | gpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shader = f.device.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("Portal light"),
            source: gpu::ShaderSource::Wgsl(include_str!("portal.wgsl").into()),
        });
        let pipeline=f.device.create_render_pipeline(&gpu::RenderPipelineDescriptor{
            label:Some("Portals"),layout:None,vertex:gpu::VertexState{
                module:&shader,entry_point:Some("vs"),buffers:&[Some(gpu::VertexBufferLayout {
                    array_stride:64,step_mode:gpu::VertexStepMode::Instance,
                    attributes:&gpu::vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4,3=>Float32x4],
                })],compilation_options:Default::default(),
            },
            fragment:Some(gpu::FragmentState{module:&shader,entry_point:Some("fs"),
                targets:&[Some(gpu::ColorTargetState{format:f.format,blend:Some(gpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),write_mask:gpu::ColorWrites::ALL})],
                compilation_options:Default::default()}),
            primitive:Default::default(),depth_stencil:None,multisample:Default::default(),multiview_mask:None,cache:None,
        });
        Self {
            key: f.device_key(),
            format: f.format,
            vertices,
            pipeline,
        }
    }
}
impl Compositor<World> for Scene {
    fn animating(&self) -> bool {
        self.active
    }
    fn release_gpu(&mut self) {
        self.gpu = None;
    }
    fn render(&mut self, f: &mut Frame<'_, World>) {
        if self
            .gpu
            .as_ref()
            .is_none_or(|r| r.key != f.device_key() || r.format != f.format)
        {
            self.gpu = Some(Resources::new(f));
        }
        let r = self.gpu.as_ref().unwrap();
        let s = &f.rt.state;
        let (w, h) = f.rt.window_viewport();
        let (ox, oy) = s.origin();
        let crossing = s.visible_crossing();
        if s.showcase.is_none() {
            self.reported = false;
        }
        if !self.reported
            && s.showcase.is_some()
            && let Some(c) = crossing
            && c.progress >= 0.49
        {
            let frame = s.screens[s.viewport].frame;
            let visible = [c.remaining(), c.emerging()]
                .into_iter()
                .filter(|r| frame.contains(r.x + r.w * 0.5, r.y + r.h * 0.5))
                .count();
            eprintln!(
                "Finder preview: surface {} {w}x{h} points, {visible} visible slices",
                s.viewport
            );
            self.reported = true;
        }
        let gates = crossing.map_or(s.gates, |c| c.visible_gates(s.gates));
        let dt = (f.dt as f32).clamp(0., 0.06);
        let target = match crossing {
            Some(c) if c.ready => 1.,
            Some(_) => 0.48,
            None => 0.,
        };
        let contact = crossing.map_or(0., |c| {
            let p = (c.entered.w / c.source.w).clamp(0., 1.);
            4. * p * (1. - p)
        });
        self.contact += (contact - self.contact) * (1. - (-dt * 28.).exp());
        self.energy += (target - self.energy) * (1. - (-dt * 20.).exp());
        self.active = s.active() || (self.energy - target).abs() > 0.007;
        let linear = f.format.is_srgb()
            || matches!(
                f.format,
                gpu::TextureFormat::Rgba16Float | gpu::TextureFormat::Rgba32Float
            );
        // Retain the last direction while the edge light fades.
        if let Some(c) = crossing {
            self.entry = Some(c.entry);
        }
        if let Some((time, i)) = s.sent
            && s.clock - time < 0.65
        {
            self.entry = Some(i);
        }
        let pair: [[_; 16]; 2] = std::array::from_fn(|i| {
            let g = gates[i];
            let base = s.gates[i];
            let offsets = [g.y - base.y, g.half - base.half];
            for (value, desired) in self.stretch[i].iter_mut().zip(offsets) {
                *value += (desired - *value) * (1. - (-dt * 23.).exp());
                self.active |= (*value - desired).abs() > 0.25;
            }
            let age = ((s.clock - s.fired[i]) as f32).max(0.);
            let entry = self.entry == Some(i);
            let delay = if entry { 0. } else { 0.055 };
            let since_send = s
                .sent
                .map_or(10., |(time, _)| (s.clock - time) as f32 - delay);
            let pulse = if age < since_send || since_send < 0. {
                age
            } else {
                since_send
            };
            let kick = if (0.0..0.5).contains(&since_send) {
                (since_send * 24.).sin()
                    * (-since_send * 10.).exp()
                    * if entry { -0.20 } else { 0.36 }
            } else {
                0.
            };
            // Reverse the ambient flow gradually, even if a drag changes
            // direction in a single frame. A burst keeps its own direction.
            let inward = entry && ((self.energy > 0.005 && age > 0.65) || since_send < 0.65);
            let pull = if inward { 1. } else { 0. };
            self.pull[i] += (pull - self.pull[i]) * (1. - (-dt * 12.).exp());
            self.active |= (pull - self.pull[i]).abs() > 0.01;
            let opening = 1. - (-age * 18.).exp() * (age * 17.).cos();
            let intensity = self.energy + (-age * 9.).exp() * 1.25;

            [
                g.x - ox,
                base.y - oy + self.stretch[i][0],
                (24. + intensity * 6.) * opening.max(0.16) * (1. + kick),
                (base.half + self.stretch[i][1]) * opening.max(0.045),
                w,
                h,
                s.clock as f32,
                i as f32,
                intensity,
                linear as u8 as f32,
                self.contact,
                if inward { -1. } else { 1. },
                pulse.min(1.),
                self.pull[i],
                0.,
                0.,
            ]
        });
        // A shared position gets one two-tone outline. At a collision the
        // two buttons can resolve to different valid positions.
        let mut instances = [[0.; 16]; 4];
        instances[..2].copy_from_slice(&pair);
        if s.film.is_some() {
            let scale = crate::film::ring_scale(s.clock);
            for gate in &mut instances[..2] {
                gate[2] *= scale.sqrt();
                gate[3] *= scale;
            }
        }
        let mut count = 2;
        if let Some(aim) = &s.aim {
            let shared =
                matches!(aim.preview,[Some(a),Some(b)] if a.x==b.x && a.y==b.y && a.half==b.half);
            for (i, gate) in aim.preview.iter().enumerate() {
                let Some(g) = gate else { continue };
                if shared && i == 1 {
                    break;
                }
                instances[count] = [
                    g.x - ox,
                    g.y - oy,
                    24.,
                    g.half,
                    w,
                    h,
                    s.clock as f32,
                    i as f32,
                    if shared { -2. } else { -1. },
                    linear as u8 as f32,
                    0.,
                    0.,
                    0.,
                    0.,
                    0.,
                    0.,
                ];
                count += 1;
            }
        }
        let ranges = f.ui.prepare_lists(
            f.device,
            f.queue,
            &mut f.rt.text.atlas,
            &[&f.rt.instances],
            f.size,
        );
        f.ui.encode_layers(f.encoder);
        f.queue
            .write_buffer(&r.vertices, 0, bytemuck::cast_slice(&instances[..count]));
        let mut pass = f.encoder.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("Desktop"),
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view: f.target,
                depth_slice: None,
                resolve_target: None,
                ops: gpu::Operations {
                    load: gpu::LoadOp::Clear(gpu::Color::TRANSPARENT),
                    store: gpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let mut ui = ranges[0].clone();
        if s.film.is_some() {
            ui.end = ui.end.saturating_sub(1);
        }
        f.ui.draw_range(&mut pass, f.format, ui.clone());
        pass.set_pipeline(&r.pipeline);
        pass.set_vertex_buffer(0, r.vertices.slice(..));
        // Each gate has 44 orbiting motes and a short-lived second batch
        // on placement or transfer. The placement guides use only the rim.
        let flash = instances[..2].iter().any(|gate| gate[12] < 0.65);
        let quads = if flash { 89 } else { 45 };
        let placed = if s.film.is_some() {
            if instances[0][3] < 1. {
                0
            } else {
                s.fired.iter().filter(|&&at| s.clock >= at).count() as u32
            }
        } else {
            2
        };
        pass.draw(0..6 * quads, 0..placed);
        if count > 2 {
            pass.draw(0..6, 2..count as u32);
        }
        if s.film.is_some() {
            f.ui.draw_range(&mut pass, f.format, ui.end..ranges[0].end);
        }
    }
}
