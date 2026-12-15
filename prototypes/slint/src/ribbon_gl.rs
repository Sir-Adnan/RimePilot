//! Window-local offscreen pass. No readback, timers or extra render thread.
//! The CPU binding remains active until the first successful GPU draw.
use crate::{desktop, Dashboard, Motion, Wave};
use glow::{self as gl, HasContext};
use slint::{BorrowedOpenGLTextureBuilder, ComponentHandle, GraphicsAPI, RenderingState};

const VERTEX: &str = "#version 330 core
void main() {
    vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    gl_Position = vec4(p*2.0-1.0,0.0,1.0);
}";

struct Ribbon {
    gl: gl::Context,
    program: gl::Program,
    vao: gl::VertexArray,
    target: gl::Framebuffer,
    texture: gl::Texture,
    frame: gl::UniformLocation,
    tint: gl::UniformLocation,
    last: Option<Wave>,
    draws: u64,
}

// SAFETY: all GL calls, including resource disposal, run synchronously inside
// the same Slint window's rendering notifier with its context current.
impl Ribbon {
    unsafe fn new(gl: gl::Context) -> Result<Self, String> {
        let v = gl.version();
        if v.is_embedded || (v.major, v.minor) < (3, 3) {
            return Err("requires desktop GL 3.3".into());
        }
        let program = gl.create_program()?;
        let compile = || {
            for (kind, source) in [(gl::VERTEX_SHADER, VERTEX), (gl::FRAGMENT_SHADER, include_str!("ribbon.frag"))] {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(shader, source);
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    let info = gl.get_shader_info_log(shader);
                    gl.delete_shader(shader);
                    return Err(info);
                }
                gl.attach_shader(program, shader);
                gl.delete_shader(shader);
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(gl.get_program_info_log(program));
            }
            let frame = gl.get_uniform_location(program, "frame").ok_or("missing frame")?;
            let tint = gl.get_uniform_location(program, "tint").ok_or("missing tint")?;
            let vao = gl.create_vertex_array()?;
            let target = gl.create_framebuffer().inspect_err(|_| gl.delete_vertex_array(vao))?;
            let texture = gl.create_texture().inspect_err(|_| {
                gl.delete_framebuffer(target);
                gl.delete_vertex_array(vao);
            })?;
            Ok((frame, tint, vao, target, texture))
        };
        let (frame, tint, vao, target, texture) = compile().inspect_err(|_| gl.delete_program(program))?;
        Ok(Self { gl, program, vao, target, texture, frame, tint, last: None, draws: 0 })
    }

    unsafe fn resize(&self, w: i32, h: i32) -> bool {
        let gl = &self.gl;
        let old = gl.get_parameter_texture(gl::TEXTURE_BINDING_2D);
        gl.bind_texture(gl::TEXTURE_2D, Some(self.texture));
        for key in [gl::TEXTURE_MIN_FILTER, gl::TEXTURE_MAG_FILTER] {
            gl.tex_parameter_i32(gl::TEXTURE_2D, key, gl::LINEAR as i32);
        }
        for key in [gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T] {
            gl.tex_parameter_i32(gl::TEXTURE_2D, key, gl::CLAMP_TO_EDGE as i32);
        }
        gl.tex_image_2d(
            gl::TEXTURE_2D,
            0,
            gl::RGBA8 as i32,
            w,
            h,
            0,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            gl::PixelUnpackData::Slice(None),
        );
        gl.bind_texture(gl::TEXTURE_2D, old);
        gl.framebuffer_texture_2d(gl::DRAW_FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, Some(self.texture), 0);
        gl.check_framebuffer_status(gl::DRAW_FRAMEBUFFER) == gl::FRAMEBUFFER_COMPLETE && gl.get_error() == gl::NO_ERROR
    }

    unsafe fn update(&mut self, motion: Motion<'_>) -> bool {
        let mut wave = motion.get_wave();
        if wave.w <= 0 || wave.h <= 0 {
            return true;
        }
        wave.w = wave.w.min(4096);
        wave.h = wave.h.min(1080);
        if self.last.as_ref() == Some(&wave) {
            return true;
        }
        let gl = &self.gl;
        let changed = self.last.as_ref().is_none_or(|old| (old.w, old.h) != (wave.w, wave.h));
        let target = gl.get_parameter_framebuffer(gl::DRAW_FRAMEBUFFER_BINDING);
        gl.bind_framebuffer(gl::DRAW_FRAMEBUFFER, Some(self.target));
        if changed && !self.resize(wave.w, wave.h) {
            gl.bind_framebuffer(gl::DRAW_FRAMEBUFFER, target);
            return false;
        }
        let program = gl.get_parameter_program(gl::CURRENT_PROGRAM);
        let vao = gl.get_parameter_vertex_array(gl::VERTEX_ARRAY_BINDING);
        let mut viewport = [0; 4];
        gl.get_parameter_i32_slice(gl::VIEWPORT, &mut viewport);
        let flags = [gl::BLEND, gl::CULL_FACE, gl::SCISSOR_TEST, gl::STENCIL_TEST, gl::DEPTH_TEST];
        let saved = flags.map(|cap| gl.is_enabled(cap));
        for cap in flags {
            gl.disable(cap);
        }
        gl.viewport(0, 0, wave.w, wave.h);
        gl.bind_vertex_array(Some(self.vao));
        gl.use_program(Some(self.program));
        let c = wave.tone;
        gl.uniform_3_f32(Some(&self.frame), wave.w as f32, wave.h as f32, wave.phase.to_radians());
        gl.uniform_3_f32(Some(&self.tint), c.red() as f32 / 255., c.green() as f32 / 255., c.blue() as f32 / 255.);
        gl.draw_arrays(gl::TRIANGLES, 0, 3);
        gl.use_program(program);
        gl.bind_vertex_array(vao);
        gl.viewport(viewport[0], viewport[1], viewport[2], viewport[3]);
        for (cap, on) in flags.into_iter().zip(saved) {
            if on {
                gl.enable(cap);
            }
        }
        gl.bind_framebuffer(gl::DRAW_FRAMEBUFFER, target);
        if changed {
            if gl.get_error() != gl::NO_ERROR {
                return false;
            }
            let size = (wave.w as u32, wave.h as u32);
            motion
                .set_texture(BorrowedOpenGLTextureBuilder::new_gl_2d_rgba_texture(self.texture.0, size.into()).build());
        }
        self.last = Some(wave);
        self.draws += 1;
        true
    }

    unsafe fn release(self) {
        self.gl.delete_framebuffer(self.target);
        self.gl.delete_texture(self.texture);
        self.gl.delete_program(self.program);
        self.gl.delete_vertex_array(self.vao);
    }
}

// A failed allocation disables the pass for the lifetime of this context.
// Recreating the native surface is the only event that retries setup.
#[derive(Default)]
struct Surface {
    ribbon: Option<Ribbon>,
    failed: bool,
}

impl Surface {
    unsafe fn render(&mut self, ui: &Dashboard, api: &GraphicsAPI<'_>) -> Result<(), String> {
        if self.failed
            || ui.get_analysis()
            || ui.get_page() != 0
            || ui.get_quick()
            || ui.get_game_covered()
            || ui.get_paused()
        {
            return Ok(());
        }
        let GraphicsAPI::NativeOpenGL { get_proc_address } = api else {
            return Ok(());
        };
        let pass = match &mut self.ribbon {
            Some(pass) => pass,
            slot @ None => slot.insert(Ribbon::new(gl::Context::from_loader_function_cstr(get_proc_address))?),
        };
        if !pass.update(ui.global::<Motion>()) {
            return Err("offscreen drawing failed".into());
        }
        Ok(())
    }

    unsafe fn reset(&mut self, ui: Option<&Dashboard>, probe: bool) {
        if let Some(pass) = self.ribbon.take() {
            if let Some(ui) = ui {
                ui.global::<Motion>().set_texture(Default::default());
            }
            if probe && pass.draws > 0 {
                eprintln!("wave: GL {}", pass.draws);
            }
            pass.release();
        }
        self.failed = false;
    }
}

pub fn attach(ui: &Dashboard, probe: bool, enabled: bool) {
    let weak = ui.as_weak();
    let mut pacing = probe.then(desktop::measure_pacing);
    let mut surface = Surface::default();
    // Start the reveal after a frame has actually been painted. Startup
    // compilation and DPI negotiation may outlast a fixed timer.
    let mut first_frame = true;
    let registered = ui.window().set_rendering_notifier(move |state, api| {
        if first_frame && matches!(state, RenderingState::AfterRendering) {
            first_frame = false;
            let dashboard = weak.clone();
            slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                if let Some(ui) = dashboard.upgrade() {
                    ui.set_launched(true);
                }
            });
        }
        // SAFETY: Slint owns the current GL context for the duration of this callback.
        unsafe {
            match state {
                RenderingState::BeforeRendering if enabled => {
                    if let Some(ui) = weak.upgrade() {
                        if let Err(err) = surface.render(&ui, api) {
                            surface.reset(Some(&ui), probe);
                            surface.failed = true;
                            eprintln!("Wave fallback: {err}");
                        }
                    }
                }
                RenderingState::RenderingTeardown => surface.reset(weak.upgrade().as_ref(), probe),
                _ => (),
            }
        }
        if let Some(measure) = pacing.as_mut() {
            measure(state);
        }
    });
    if registered.is_err() {
        ui.set_launched(true);
    }
}
