//! OpenGL bridge for the music-light pass. Compile lazily on the paint thread.
use eframe::{
    egui_glow,
    glow::{self as gl, HasContext},
};
use egui::{Color32, Rect};
use std::{cell::RefCell, sync::Arc};

// Stable Studio IDs are persisted in preferences. Never substitute the UI index.
const SHOWS: [u8; 24] = [
    8, 13, 16, 17, 19, 20, 25, 1, 5, 9, 22, 23, 11, 32, 18, 21, 15, 29, 38, 27, 26, 14, 34, 12,
];
const VERT: &str = "#version 330 core
smooth out vec2 _vs2fs_location0;
void main(){
    vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    _vs2fs_location0 = vec2(p.x,1.0-p.y);
    gl_Position=vec4(p*2.0-1.0,0.,1.);
}";
const FRAG: &str = include_str!("music_light.frag");

struct Pipeline {
    program: gl::Program,
    vao: gl::VertexArray,
    loc: [Option<gl::UniformLocation>; 5],
}

thread_local! {
    static CACHE: RefCell<Option<(usize,Result<Pipeline,String>)>> = const { RefCell::new(None) };
}

fn compile(g: &gl::Context) -> Result<Pipeline, String> {
    // SAFETY: invoked only inside the current glow painter context. All shader
    // sources are compiled in, and no buffer or client memory is bound.
    unsafe {
        let program = g.create_program()?;
        for (stage, src) in [(gl::VERTEX_SHADER, VERT), (gl::FRAGMENT_SHADER, FRAG)] {
            let shader = g
                .create_shader(stage)
                .inspect_err(|_| g.delete_program(program))?;
            g.shader_source(shader, src);
            g.compile_shader(shader);
            if !g.get_shader_compile_status(shader) {
                let error = g.get_shader_info_log(shader);
                g.delete_shader(shader);
                g.delete_program(program);
                return Err(error);
            }
            g.attach_shader(program, shader);
            g.delete_shader(shader);
        }
        g.link_program(program);
        if !g.get_program_link_status(program) {
            let error = g.get_program_info_log(program);
            g.delete_program(program);
            return Err(error);
        }
        let vao = g
            .create_vertex_array()
            .inspect_err(|_| g.delete_program(program))?;
        let loc = std::array::from_fn(|i| {
            g.get_uniform_location(program, &format!("_vs2fs_location{}", i + 1))
        });
        Ok(Pipeline { program, vao, loc })
    }
}

pub fn release(g: &gl::Context) {
    CACHE.with_borrow_mut(|cache| {
        if let Some((id, Ok(p))) = cache.take()
            && id == std::ptr::from_ref(g) as usize
        {
            // SAFETY: on_exit still owns the context that allocated both objects.
            unsafe {
                g.delete_vertex_array(p.vao);
                g.delete_program(p.program);
            }
        }
    })
}

fn energy(samples: &[f32], intensity: f32) -> f32 {
    let power = samples
        .iter()
        .filter(|v| v.is_finite())
        .map(|v| v * v)
        .sum::<f32>();
    ((power / samples.len().max(1) as f32).sqrt() * intensity).clamp(0., 1.)
}

pub(super) fn paint(
    ui: &egui::Ui,
    mut rect: Rect,
    cfg: crate::addons::VisualConfig,
    input: &[f32],
    art: Option<&[[u8; 3]]>,
    accent: Color32,
) -> bool {
    let Some(&show) = SHOWS.get(cfg.style.wrapping_sub(16) as usize) else {
        return false;
    };
    if !rect.is_positive() || CACHE.with_borrow(|c| matches!(c, Some((_, Err(_))))) {
        return false;
    }
    if show == 5 {
        rect = Rect::from_center_size(
            rect.center(),
            egui::Vec2::splat(rect.width().min(rect.height()) * 0.9),
        );
    }
    let bands = &input[64..64 + (input[18] as usize).min(128)];
    let lo = bands.len() / 6;
    let hi = bands.len() / 2;
    let bass = energy(&bands[..lo], cfg.intensity);
    let mid = energy(&bands[lo..hi], cfg.intensity);
    let high = energy(&bands[hi..], cfg.intensity);
    let pulse = (input[17] * cfg.intensity).clamp(0., 1.);
    let time = input[4];
    let colors = art.filter(|_| cfg.artwork_colors).unwrap_or_default();
    let rgb = |c: Color32| [c.r(), c.g(), c.b()].map(|v| v as f32 / 255.);
    let color = |index: usize, fallback| {
        colors
            .get(index)
            .map(|c| c.map(|v| v as f32 / 255.))
            .unwrap_or(fallback)
    };
    let a = color(0, rgb(accent));
    let b = color(1, rgb(ui.visuals().selection.bg_fill));
    let ctx = ui.ctx().clone();
    ui.painter().add(egui::PaintCallback {
        rect,
        callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
            let g = painter.gl().as_ref();
            let id = std::ptr::from_ref(g) as usize;
            CACHE.with_borrow_mut(|cache| {
                if cache.as_ref().is_none_or(|(owner, _)| *owner != id) {
                    let p = compile(g);
                    if let Err(e) = &p {
                        eprintln!("Studio shader: {e}");
                        ctx.request_repaint();
                    }
                    *cache = Some((id, p));
                }
                let Some((_, Ok(p))) = cache else { return };
                let size = info.viewport_in_pixels();
                let l = &p.loc;
                // SAFETY: egui sets viewport, clipping and premultiplied blending.
                // The screen triangle uses only vertex IDs. Restore both bindings.
                unsafe {
                    let program = g.get_parameter_program(gl::CURRENT_PROGRAM);
                    let vao = g.get_parameter_vertex_array(gl::VERTEX_ARRAY_BINDING);
                    g.use_program(Some(p.program));
                    g.bind_vertex_array(Some(p.vao));
                    g.uniform_2_f32(
                        l[0].as_ref(),
                        size.width_px.max(1) as f32,
                        size.height_px.max(1) as f32,
                    );
                    g.uniform_4_f32(l[1].as_ref(), a[0], a[1], a[2], time);
                    g.uniform_4_f32(l[2].as_ref(), b[0], b[1], b[2], 1.);
                    g.uniform_4_f32(l[3].as_ref(), bass, mid, high, pulse);
                    g.uniform_2_f32(l[4].as_ref(), show as f32, cfg.brightness.clamp(0.2, 1.));
                    g.draw_arrays(gl::TRIANGLES, 0, 3);
                    g.bind_vertex_array(vao);
                    g.use_program(program);
                }
            });
        })),
    });
    true
}

#[test]
fn studio_routes_and_energy() {
    let mut ids = SHOWS;
    ids.sort_unstable();
    assert!(ids.windows(2).all(|pair| pair[0] != pair[1]));
    assert_eq!(energy(&[], 1.), 0.);
    assert_eq!(energy(&[0.5; 8], 1.), 0.5);
    assert_eq!(energy(&[0.8; 8], 2.), 1.);
}
