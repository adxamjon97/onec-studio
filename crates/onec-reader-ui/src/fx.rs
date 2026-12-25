//! GL effects of the window: the backdrop (space, soft lights) and liquid-glass panes.
//!
//! Both are egui paint callbacks of the glow backend. The backdrop is rendered into a texture when the scene
//! changes and drawn as one quad. A glass pane copies what is already in the framebuffer behind it, blurs it
//! through a pyramid of half-resolution levels and composites it with a lens edge, tint, rim, border and shadow.
//! Colours are gamma-space sRGB and the output is premultiplied, as in egui_glow.
use eframe::{egui, egui_glow, glow};
use glow::HasContext as _;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// Cheap to clone; GL objects are created lazily inside the first paint callback.
#[derive(Clone, Default)]
pub struct Fx(Arc<Mutex<State>>);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Light {
    pub pos: [f32; 2],   // 0..1 of the backdrop rect, origin top-left
    pub radius: f32,     // in heights of the backdrop rect
    pub color: [f32; 3], // sRGB 0..1
    pub strength: f32,   // 0 = off
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Scene {
    pub top: [f32; 3], // base vertical gradient, sRGB 0..1
    pub bottom: [f32; 3],
    pub lights: [Light; 4], // large soft colour fields ("nebula")
    pub ribbons: f32,       // 0..1 strength of aurora ribbons (flowing bands of light); 0 = none
    pub ribbon_a: [f32; 3], // ribbon colours, sRGB 0..1
    pub ribbon_b: [f32; 3],
    pub holo: f32, // 0..1 iridescent (thin-film, hue-shifting) sheen on the lights and ribbons
    pub flow: f32, // phase of motion; the app changes it only while something animates (no idle loop)
    pub vignette: f32, // 0..1 darkening toward the corners
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Glass {
    pub blur: f32,        // blur radius in points (about 6..48)
    pub tint: [f32; 4],   // laid over the blurred backdrop: sRGB rgb + opacity (not premultiplied)
    pub saturation: f32,  // of the backdrop seen through the glass; 1 = unchanged
    pub brightness: f32,  // added to the backdrop, -0.2..0.2
    pub refraction: f32,  // lens displacement at the edge, in points; 0 = plain frosted glass
    pub bevel: f32,       // width of the refracting edge band, in points
    pub dispersion: f32,  // 0..1 chromatic split of the refraction
    pub rim: f32,         // 0..1 specular highlight along the edge
    pub rim_holo: f32,    // 0..1 how iridescent the rim is (0 = white light)
    pub light: [f32; 2],  // direction the light comes from, e.g. [-0.6, -0.8] = from top-left
    pub border: [f32; 4], // hairline just inside the edge: sRGB rgb + opacity; opacity 0 = none
    pub shadow: f32,      // 0..1 opacity of a soft neutral drop shadow outside the pane
    pub shadow_blur: f32, // in points
    pub shadow_y: f32,    // in points (downwards)
    pub opacity: f32,     // of the whole pane (fade animations), 0..1
}

impl Default for Light {
    fn default() -> Self {
        Self {
            pos: [0.5, 0.5],
            radius: 0.5,
            color: [1.0; 3],
            strength: 0.0,
        }
    }
}

impl Default for Scene {
    /// Teal and violet lights with a calm aurora on deep blue.
    fn default() -> Self {
        let light = |x, y, radius, color, strength| Light {
            pos: [x, y],
            radius,
            color,
            strength,
        };
        Self {
            top: [0.020, 0.027, 0.063],
            bottom: [0.027, 0.016, 0.051],
            lights: [
                light(0.16, 0.12, 0.80, [0.05, 0.75, 0.70], 0.46),
                light(0.86, 0.22, 0.85, [0.48, 0.25, 0.95], 0.50),
                light(0.62, 1.02, 0.75, [0.10, 0.35, 0.90], 0.42),
                light(0.34, 0.70, 0.40, [0.85, 0.25, 0.65], 0.20),
            ],
            ribbons: 0.55,
            ribbon_a: [0.10, 0.90, 0.75],
            ribbon_b: [0.55, 0.35, 1.00],
            holo: 0.15,
            flow: 0.0,
            vignette: 0.45,
        }
    }
}

impl Default for Glass {
    /// Dark glass for panels: wide blur, a clear lens edge, light from the top-left.
    fn default() -> Self {
        Self {
            blur: 20.0,
            tint: [0.06, 0.07, 0.11, 0.42],
            saturation: 1.35,
            brightness: 0.015,
            refraction: 16.0,
            bevel: 14.0,
            dispersion: 0.35,
            rim: 0.55,
            rim_holo: 0.35,
            light: [-0.6, -0.8],
            border: [1.0, 1.0, 1.0, 0.10],
            shadow: 0.35,
            shadow_blur: 28.0,
            shadow_y: 10.0,
            opacity: 1.0,
        }
    }
}

#[derive(Default)]
struct State {
    failed: bool,   // set-up or a pass failed: nothing is painted any more
    error: String,  // why
    about: String,  // GL and shader versions, once known
    gl: Option<Gl>, // GL objects, made in the first callback
}

impl Fx {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// False once GL set-up failed (old driver, shader error): the caller then paints flat fills itself.
    pub fn available(&self) -> bool {
        !self.state().failed
    }

    /// The backdrop over `rect` (normally the whole window). Call before anything else is painted.
    pub fn backdrop(&self, painter: &egui::Painter, rect: egui::Rect, scene: &Scene) {
        if !self.available() || !rect.is_positive() {
            return;
        }
        let (fx, scene) = (self.clone(), *scene);
        let callback = egui_glow::CallbackFn::new(move |info, painter| {
            fx.paint(painter, "backdrop", |gl, g, target| unsafe {
                g.backdrop(gl, &info, target, &scene)
            });
        });
        painter.add(egui::PaintCallback {
            rect,
            callback: Arc::new(callback),
        });
    }

    /// A liquid-glass pane: blurs and refracts what is already painted under `rect`, lays tint, rim and border.
    /// The content of the pane is painted by the caller afterwards with ordinary egui calls.
    #[allow(clippy::neg_cmp_op_on_partial_ord)] // `!(x > 0.0)` on purpose: a NaN opacity draws nothing too
    pub fn glass(&self, painter: &egui::Painter, rect: egui::Rect, radius: f32, glass: &Glass) {
        let mut glass = *glass;
        glass.opacity = (glass.opacity * painter.opacity()).min(1.0); // a callback is not faded by egui itself
        if !self.available() || !rect.is_positive() || !(glass.opacity > 0.0) {
            return;
        }
        let fx = self.clone();
        let callback = egui_glow::CallbackFn::new(move |info, painter| {
            // egui has already applied the transform of the layer to the rect; sizes in points follow its scale.
            let scale = info.viewport.width() / rect.width();
            fx.paint(painter, "glass", |gl, g, target| unsafe {
                g.glass(gl, &info, target, radius, &glass, scale)
            });
        });
        painter.add(egui::PaintCallback {
            rect,
            callback: Arc::new(callback),
        });
    }

    /// Deletes the GL objects (called from eframe::App::on_exit).
    pub fn destroy(&self, gl: &glow::Context) {
        if let Some(g) = self.state().gl.take() {
            unsafe { g.destroy(gl) };
        }
    }

    /// Diagnostics for the status line and tests: GL version, shader version, last error.
    pub fn info(&self) -> String {
        let st = self.state();
        let about = if st.about.is_empty() {
            "GL not started yet"
        } else {
            &st.about
        };
        if st.error.is_empty() {
            format!("fx: {about}")
        } else {
            format!("fx: {about}; off: {}", st.error)
        }
    }

    /// Runs one callback: makes the GL objects on first use, lets `work` paint into `target` (the framebuffer
    /// egui paints to) and puts back the state that egui's `prepare_painting` does not restore.
    fn paint(
        &self,
        painter: &egui_glow::Painter,
        what: &str,
        work: impl FnOnce(&glow::Context, &mut Gl, Option<glow::Framebuffer>) -> Result<(), String>,
    ) {
        let mut st = self.state();
        if st.failed {
            return;
        }
        let gl: &glow::Context = painter.gl();
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            let target = gl.get_parameter_framebuffer(glow::FRAMEBUFFER_BINDING);
            let texture = gl.get_parameter_texture(glow::TEXTURE_BINDING_2D);
            let buffer = gl.get_parameter_buffer(glow::ARRAY_BUFFER_BINDING);
            let mut done = Ok(());
            if st.gl.is_none() {
                match Gl::new(gl) {
                    Ok((g, about)) => (st.gl, st.about) = (Some(g), about),
                    Err(e) => done = Err(e),
                }
            }
            if let (Ok(()), Some(g)) = (&done, st.gl.as_mut()) {
                let read = if g.read_binding {
                    gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING)
                } else {
                    None
                };
                g.begin(gl);
                done = work(gl, g, target);
                g.end(gl);
                gl.bind_framebuffer(glow::FRAMEBUFFER, target);
                if g.read_binding {
                    gl.bind_framebuffer(glow::READ_FRAMEBUFFER, read);
                }
            }
            gl.bind_texture(glow::TEXTURE_2D, texture);
            gl.bind_buffer(glow::ARRAY_BUFFER, buffer);
            if cfg!(debug_assertions) && done.is_ok() {
                // egui checks (and clears) the error flag right after the callback, so look before it does.
                let code = gl.get_error();
                if code != glow::NO_ERROR {
                    done = Err(format!("GL error 0x{code:X}"));
                }
            }
            if let Err(e) = done {
                st.failed = true;
                st.error = format!("{what}: {e}");
                eprintln!("fx: effects are off: {}", st.error);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// Shaders. One source serves GLSL 1.20, 1.40, ES 1.00 and ES 3.00 through the same shim as egui's own shaders.
// Every pass is a quad that fills the viewport, and all positions come from gl_FragCoord: no varyings.

const VERT: &str = r#"
#if NEW_SHADER_INTERFACE
in vec2 a_pos;
#else
attribute vec2 a_pos;
#endif
void main() { gl_Position = vec4(a_pos, 0.0, 1.0); }
"#;

const FRAG_HEAD: &str = r#"
#ifdef GL_ES
precision highp float;
#endif
#if NEW_SHADER_INTERFACE
out vec4 f_color;
#define FRAG f_color
#define TEX texture
#else
#define FRAG gl_FragColor
#define TEX texture2D
#endif
uniform sampler2D u_tex;
uniform vec2 u_texel; // 1 / size of u_tex
uniform vec4 u_clamp; // centres of the first and the last valid texel of u_tex
// Interleaved gradient noise of +-0.5 of an 8-bit step. Every pass adds it before its result is rounded to
// 8 bits, otherwise dark gradients band (and a blur would bring the bands back).
float dither() {
    return (fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) - 0.5) / 255.0;
}
// Bilinear tap at `p` (in texels). The pyramid textures are shared by all panes and larger than the region
// one pane uses, so the edge clamp is done here and not by the wrap mode.
vec3 tap(vec2 p) { return TEX(u_tex, clamp(p, u_clamp.xy, u_clamp.zw) * u_texel).rgb; }
// Thin-film colours: a hue for a phase.
vec3 irid(float t) { return 0.5 + 0.5 * cos(6.2832 * (t + vec3(0.0, 0.33, 0.67))); }
"#;

/// Programs, in the order of `FRAG_MAIN`.
const BACK: usize = 0;
const COPY: usize = 1;
const DOWN: usize = 2;
const UP: usize = 3;
const GLASS: usize = 4;

const FRAG_MAIN: [&str; 5] = [
    // BACK: gradient, four soft lights, aurora ribbons, iridescence, vignette.
    r#"
uniform vec2 u_size;     // of the target, px
uniform vec3 u_top;
uniform vec3 u_bottom;
uniform vec4 u_lpos[4];  // x, y (0..1, origin top-left), radius (heights), strength
uniform vec4 u_lcol[4];
uniform vec4 u_wave;     // ribbons, holo, flow, vignette
uniform vec3 u_riba;
uniform vec3 u_ribb;
// Light of one ribbon at `q`: a curved line with a thin core and a veil that fades slowly to one side.
float ribbon(vec2 q, float y, float ph) {
    float fl = u_wave.z;
    float s = q.y - y - 0.10 * sin(1.9 * q.x + ph + fl) - 0.045 * sin(4.3 * q.x - 1.7 * ph - 0.7 * fl);
    float veil = exp(-abs(s) * (s > 0.0 ? 24.0 : 5.0));
    return (0.85 * veil + 0.15 * exp(-260.0 * s * s)) * (0.55 + 0.45 * sin(1.3 * q.x + 2.0 * ph + 0.5 * fl));
}
void main() {
    vec2 uv = gl_FragCoord.xy / u_size;
    uv.y = 1.0 - uv.y;
    float aspect = u_size.x / u_size.y;
    vec2 p = vec2(uv.x * aspect, uv.y); // in heights, so that lights stay round
    vec3 glow = vec3(0.0);
    for (int i = 0; i < 4; i++) {
        vec2 d = (p - u_lpos[i].xy * vec2(aspect, 1.0)) / max(u_lpos[i].z, 0.001);
        glow += u_lcol[i].rgb * (u_lpos[i].w * exp(-2.2 * dot(d, d)));
    }
    if (u_wave.x > 0.0) {
        vec2 q = vec2(0.94 * p.x + 0.34 * p.y, 0.94 * p.y - 0.34 * p.x); // ribbons run across at a slant
        glow += 0.7 * u_wave.x * (mix(u_riba, u_ribb, 0.1) * ribbon(q, 0.16, 0.0)
            + mix(u_riba, u_ribb, 0.5) * ribbon(q, 0.40, 2.1) + mix(u_riba, u_ribb, 0.9) * ribbon(q, 0.62, 4.4));
    }
    if (u_wave.y > 0.0) {
        // Keep the brightness of the light, replace its hue by one that drifts across the window.
        vec3 hue = irid(0.45 * p.x + 0.30 * p.y + 0.15 * sin(2.3 * p.x - 1.1 * p.y + u_wave.z));
        glow = mix(glow, max(glow.r, max(glow.g, glow.b)) * (0.25 + 0.95 * hue), u_wave.y);
    }
    vec3 col = mix(u_top, u_bottom, smoothstep(0.0, 1.0, uv.y));
    col = 1.0 - (1.0 - col) * (1.0 - clamp(glow, 0.0, 1.0)); // "screen": lights add up but never clip
    vec2 v = uv - 0.5;
    col *= 1.0 - u_wave.w * smoothstep(0.10, 0.70, dot(v, v));
    FRAG = vec4(col + dither(), 1.0);
}
"#,
    // COPY: the cached backdrop 1:1 (u_clamp.xy = window position of its corner).
    r#"
void main() { FRAG = vec4(TEX(u_tex, (gl_FragCoord.xy - u_clamp.xy) * u_texel).rgb, 1.0); }
"#,
    // DOWN: half resolution through a separable [1 3 4 4 3 1]/16 filter made of 3x3 bilinear taps. Its notches at
    // the new Nyquist frequency keep the blur steady when the content moves by a pixel.
    r#"
void main() {
    vec2 c = gl_FragCoord.xy * 2.0; // the corner shared by the four source texels under this texel
    vec3 edge = tap(c + vec2(-1.75, 0.0)) + tap(c + vec2(1.75, 0.0)) + tap(c + vec2(0.0, -1.75)) + tap(c + vec2(0.0, 1.75));
    vec3 corner = tap(c + vec2(-1.75, -1.75)) + tap(c + vec2(1.75, -1.75)) + tap(c + vec2(-1.75, 1.75)) + tap(c + vec2(1.75, 1.75));
    FRAG = vec4(0.25 * tap(c) + 0.125 * edge + 0.0625 * corner + dither(), 1.0);
}
"#,
    // UP: double resolution with a cubic B-spline (4 bilinear taps). u_alpha < 1 blends over the target.
    r#"
uniform float u_alpha;
void main() {
    vec2 c = gl_FragCoord.xy * 0.5;    // this texel in source texels: a quarter away from a source centre
    vec2 s = sign(0.5 - fract(c));     // towards the farther source texels
    vec2 a = c - 0.7582 * s;
    vec2 b = c + 0.3531 * s;
    vec3 v = 0.1009 * tap(a) + 0.2168 * (tap(vec2(a.x, b.y)) + tap(vec2(b.x, a.y))) + 0.4655 * tap(b);
    FRAG = vec4(v + dither(), u_alpha);
}
"#,
    // GLASS: the pane over the blurred backdrop (pyramid level 1) plus its shadow, premultiplied.
    r#"
uniform vec4 u_rect;   // centre and half size of the pane, window px (origin bottom-left)
uniform vec4 u_shape;  // corner radius, corner radius of the lens, bevel, refraction (px)
uniform vec4 u_look;   // dispersion, saturation, brightness, opacity
uniform vec4 u_tint;
uniform vec4 u_border;
uniform vec4 u_rim;    // rim, rim_holo, direction to the light (window axes)
uniform vec4 u_shadow; // opacity, blur, offset along y (window axes), px per point
uniform sampler2D u_sharp; // level 0: the framebuffer as it was behind the pane
uniform vec2 u_stexel;
uniform vec4 u_sclamp;
// What is seen `off` px away: the blurred backdrop and, by `clear`, the sharp one. A lens edge that bends only
// a blurred picture cannot be seen at all; the sharp share is what makes the edge read as curved glass.
vec3 see(vec2 off, float clear) {
    vec3 soft = tap(gl_FragCoord.xy * 0.5 + off * 0.5);
    if (clear <= 0.0) return soft;
    return mix(soft, TEX(u_sharp, clamp(gl_FragCoord.xy + off, u_sclamp.xy, u_sclamp.zw) * u_stexel).rgb, clear);
}
float box(vec2 p, float r) {
    vec2 q = abs(p) - u_rect.zw + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}
void main() {
    vec2 p = gl_FragCoord.xy - u_rect.xy;
    float d = box(p, u_shape.x);
    float cover = clamp(0.5 - d, 0.0, 1.0);
    vec3 col = vec3(0.0);
    if (cover > 0.0) {
        // The lens is a rounder box inside the pane: its normal stays smooth across the whole bevel.
        vec2 q = abs(p) - u_rect.zw + u_shape.y;
        vec2 g = max(q, 0.0);
        vec2 n = (g.x + g.y > 0.0 ? normalize(g) : step(q.yx, q.xy)) * sign(p);
        float e = clamp(1.0 + (length(g) + min(max(q.x, q.y), 0.0) - u_shape.y) / u_shape.z, 0.0, 1.0);
        // The bevel bends little at its inner end and ever more towards the edge.
        // Positive refraction shows the edge what lies further inside, squeezed (a convex lens).
        vec2 bend = -u_shape.w * e * e * n;
        float clear = min(abs(u_shape.w) * 0.25, 1.0) * 0.6 * e;
        if (u_look.x > 0.0 && e > 0.0) {
            float split = 0.4 * u_look.x;
            col = vec3(see(bend * (1.0 - split), clear).r, see(bend, clear).g, see(bend * (1.0 + split), clear).b);
        } else {
            col = see(bend, clear);
        }
        col = mix(vec3(dot(col, vec3(0.2126, 0.7152, 0.0722))), col, u_look.y) + u_look.z;
        col = mix(col, u_tint.rgb, u_tint.a);
        float depth = -d; // px inside the edge
        col = mix(col, u_border.rgb, u_border.a * clamp(1.5 - depth, 0.0, 1.0));
        // Rim: a crisp line along the edge and a faint glow over the bevel, bright where the edge faces the
        // light, weaker on the opposite side.
        float f = dot(n, u_rim.zw);
        float lit = max(f, 0.0) * sqrt(max(f, 0.0)) + 0.45 * f * f * max(-f, 0.0) + 0.05;
        float line = 1.0 - smoothstep(0.0, 1.5 * u_shadow.w, depth);
        vec3 rim = mix(vec3(1.0), 0.35 + 0.9 * irid(0.30 * n.x - 0.22 * n.y + 0.0016 * (p.x + p.y) / u_shadow.w), u_rim.y);
        col += rim * (u_rim.x * lit * (line + 0.22 * e * e));
        col = clamp(col, 0.0, 1.0) + dither();
    }
    // The shadow lies outside the shape only, so the pane never darkens its own backdrop.
    float shade = u_shadow.x * (1.0 - smoothstep(-u_shadow.y, u_shadow.y, box(p - vec2(0.0, u_shadow.z), u_shape.x)));
    FRAG = vec4(col * cover, cover + (1.0 - cover) * shade) * u_look.w;
}
"#,
];

// ---------------------------------------------------------------------------------------------------------

/// Deepest blur level: blurs up to a sigma of about 130 px.
const MAX_LEVEL: usize = 7;
/// Largest side of the cached backdrop; a bigger rect is drawn magnified.
const MAX_BACK: i32 = 4096;
/// Cap (px) of the margins around a pane: the shadow that is drawn and the surroundings that are captured.
const MAX_REACH: f32 = 4096.0;

/// Variance (px²) of the blur that `n` pyramid levels make, measured on the impulse response of the passes
/// above; one level (magnified back) is the least blur there is.
fn level_var(n: usize) -> f32 {
    if n < 2 {
        2.5
    } else {
        1.0279 * 4f32.powi(n as i32) - 1.617
    }
}

/// A rect in points as a box of window pixels `[x0, y0, x1, y1)` with the origin at the bottom-left (GL).
fn px_box(r: egui::Rect, ppp: f32, height: i32) -> [i32; 4] {
    let px = |v: f32| (v * ppp).round().clamp(-1e6, 1e6) as i32;
    [
        px(r.min.x),
        height - px(r.max.y),
        px(r.max.x),
        height - px(r.min.y),
    ]
}

fn grow(b: [i32; 4], by: i32) -> [i32; 4] {
    [b[0] - by, b[1] - by, b[2] + by, b[3] + by]
}

fn cut(a: [i32; 4], b: [i32; 4]) -> [i32; 4] {
    [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ]
}

fn empty(b: [i32; 4]) -> bool {
    b[2] <= b[0] || b[3] <= b[1]
}

struct Program {
    id: glow::Program,
    uniforms: HashMap<&'static str, Option<glow::UniformLocation>>,
}

impl Program {
    unsafe fn new(
        gl: &glow::Context,
        version: egui_glow::ShaderVersion,
        frag_main: &str,
    ) -> Result<Self, String> {
        let head = format!(
            "{}#define NEW_SHADER_INTERFACE {}\n",
            version.version_declaration(),
            version.is_new_shader_interface() as i32
        );
        let id = gl.create_program()?;
        for (kind, body) in [
            (glow::VERTEX_SHADER, VERT.to_owned()),
            (glow::FRAGMENT_SHADER, format!("{FRAG_HEAD}{frag_main}")),
        ] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, &format!("{head}{body}"));
            gl.compile_shader(shader);
            let log = if gl.get_shader_compile_status(shader) {
                None
            } else {
                Some(gl.get_shader_info_log(shader))
            };
            gl.attach_shader(id, shader);
            gl.delete_shader(shader); // stays alive while attached
            if let Some(log) = log {
                gl.delete_program(id);
                return Err(format!("shader: {log}"));
            }
        }
        gl.bind_attrib_location(id, 0, "a_pos");
        gl.link_program(id);
        if !gl.get_program_link_status(id) {
            let log = gl.get_program_info_log(id);
            gl.delete_program(id);
            return Err(format!("program: {log}"));
        }
        Ok(Self {
            id,
            uniforms: HashMap::new(),
        })
    }

    /// Sets a float uniform of the program in use: 1..4 values are a scalar or a vector, more are a `vec4` array.
    unsafe fn set(&mut self, gl: &glow::Context, name: &'static str, v: &[f32]) {
        let id = self.id;
        let at = self
            .uniforms
            .entry(name)
            .or_insert_with(|| gl.get_uniform_location(id, name))
            .as_ref();
        match *v {
            [x] => gl.uniform_1_f32(at, x),
            [x, y] => gl.uniform_2_f32(at, x, y),
            [x, y, z] => gl.uniform_3_f32(at, x, y, z),
            [x, y, z, w] => gl.uniform_4_f32(at, x, y, z, w),
            _ => gl.uniform_4_f32_slice(at, v),
        }
    }
}

/// A texture that can be rendered to.
struct Target {
    texture: glow::Texture,
    fbo: glow::Framebuffer,
    w: i32,
    h: i32,
}

impl Target {
    unsafe fn delete(&self, gl: &glow::Context) {
        gl.delete_framebuffer(self.fbo);
        gl.delete_texture(self.texture);
    }
}

struct Gl {
    quad: glow::Buffer,
    vao: Option<glow::VertexArray>, // None: no vertex array objects, the attribute state is global
    programs: Vec<Program>,
    format: i32,                           // internal format of the textures
    read_binding: bool,                    // the context has a separate read-framebuffer binding
    pyramid: Vec<Target>, // blur levels; 0 = the copy of the framebuffer, i = 1/2^i of it
    back: Option<(Target, Option<Scene>)>, // the cached backdrop and the scene it shows
}

impl Gl {
    unsafe fn new(gl: &glow::Context) -> Result<(Self, String), String> {
        let version = gl.version();
        let has = |name: &str| gl.supported_extensions().contains(name);
        let glsl = egui_glow::ShaderVersion::get(gl);
        let about = format!(
            "OpenGL {} ({}), GLSL {glsl:?}",
            gl.get_parameter_string(glow::VERSION),
            gl.get_parameter_string(glow::RENDERER)
        );
        // glow panics on functions the driver does not have, so ask before the first framebuffer call.
        let desktop3 = version.major >= 3 || has("GL_ARB_framebuffer_object");
        if !(desktop3 || version.is_embedded) {
            return Err(format!("no framebuffer objects in {about}"));
        }
        // A multisampled framebuffer cannot be copied into a texture directly; flat fills are the honest fallback.
        if gl.get_parameter_i32(glow::SAMPLE_BUFFERS) > 0 {
            return Err(
                "the window is multisampled (set NativeOptions::multisampling to 0)".into(),
            );
        }
        let mut programs = Vec::new();
        for main in FRAG_MAIN {
            match Program::new(gl, glsl, main) {
                Ok(p) => programs.push(p),
                Err(e) => {
                    programs.iter().for_each(|p| gl.delete_program(p.id));
                    return Err(e);
                }
            }
        }
        let quad = gl.create_buffer()?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(quad));
        let corners: Vec<u8> = [-1.0f32, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0]
            .iter()
            .flat_map(|v| v.to_ne_bytes())
            .collect();
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &corners, glow::STATIC_DRAW);
        let vao = if version.major >= 3
            || has("GL_ARB_vertex_array_object")
            || has("GL_OES_vertex_array_object")
        {
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 0, 0);
            Some(vao)
        } else {
            None
        };
        let format = if glsl == egui_glow::ShaderVersion::Es100 {
            glow::RGBA
        } else {
            glow::RGBA8
        } as i32;
        let read_binding = desktop3 || version.major >= 3;
        Ok((
            Self {
                quad,
                vao,
                programs,
                format,
                read_binding,
                pyramid: Vec::new(),
                back: None,
            },
            about,
        ))
    }

    unsafe fn destroy(&self, gl: &glow::Context) {
        self.programs.iter().for_each(|p| gl.delete_program(p.id));
        self.pyramid
            .iter()
            .chain(self.back.iter().map(|(t, _)| t))
            .for_each(|t| t.delete(gl));
        gl.delete_buffer(self.quad);
        if let Some(vao) = self.vao {
            gl.delete_vertex_array(vao);
        }
    }

    /// Vertex state for the passes of one callback; egui binds its own again in `prepare_painting`.
    unsafe fn begin(&self, gl: &glow::Context) {
        if let Some(vao) = self.vao {
            gl.bind_vertex_array(Some(vao));
        } else {
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.quad));
            (1..8).for_each(|i| gl.disable_vertex_attrib_array(i)); // egui's arrays are longer than the quad
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 0, 0);
        }
    }

    unsafe fn end(&self, gl: &glow::Context) {
        if self.vao.is_none() {
            gl.disable_vertex_attrib_array(0);
        }
    }

    unsafe fn target(&self, gl: &glow::Context, w: i32, h: i32) -> Result<Target, String> {
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        for (name, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
        }
        let no_pixels = glow::PixelUnpackData::Slice(None);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            self.format,
            w,
            h,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            no_pixels,
        );
        let target = Target {
            texture,
            fbo: gl.create_framebuffer()?,
            w,
            h,
        };
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(texture),
            0,
        );
        if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
            target.delete(gl);
            return Err(format!("framebuffer {w}x{h} is incomplete"));
        }
        Ok(target)
    }

    /// Makes the pyramid cover a `w`x`h` framebuffer down to level `n`. Textures only grow, in steps of 64:
    /// no allocation in the steady state and few while the window is being resized.
    unsafe fn fit(&mut self, gl: &glow::Context, w: i32, h: i32, n: usize) -> Result<(), String> {
        for i in 0..=n {
            let side = |v: i32| (((v + (1 << i) - 1) >> i) + 63) & !63;
            let (mut w, mut h) = (side(w), side(h));
            if let Some(old) = self.pyramid.get(i) {
                if old.w >= w && old.h >= h {
                    continue;
                }
                (w, h) = (w.max(old.w), h.max(old.h));
            }
            let level = self.target(gl, w, h)?;
            if i < self.pyramid.len() {
                std::mem::replace(&mut self.pyramid[i], level).delete(gl);
            } else {
                self.pyramid.push(level);
            }
        }
        Ok(())
    }

    /// One blur pass: region `to` of level `dst` from region `from` of level `src`.
    #[allow(clippy::too_many_arguments)] // one GL draw call: its inputs, kept flat
    unsafe fn pass(
        &mut self,
        gl: &glow::Context,
        program: usize,
        src: usize,
        dst: usize,
        from: [i32; 4],
        to: [i32; 4],
        alpha: f32,
    ) {
        let (source, p) = (&self.pyramid[src], &mut self.programs[program]);
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.pyramid[dst].fbo));
        gl.viewport(to[0], to[1], to[2] - to[0], to[3] - to[1]);
        gl.bind_texture(glow::TEXTURE_2D, Some(source.texture));
        gl.use_program(Some(p.id));
        p.set(
            gl,
            "u_texel",
            &[1.0 / source.w as f32, 1.0 / source.h as f32],
        );
        p.set(
            gl,
            "u_clamp",
            &[
                from[0] as f32 + 0.5,
                from[1] as f32 + 0.5,
                from[2] as f32 - 0.5,
                from[3] as f32 - 0.5,
            ],
        );
        if program == UP {
            p.set(gl, "u_alpha", &[alpha]);
        }
        if alpha < 1.0 {
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        } else {
            gl.disable(glow::BLEND);
        }
        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
    }

    unsafe fn backdrop(
        &mut self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        target: Option<glow::Framebuffer>,
        scene: &Scene,
    ) -> Result<(), String> {
        let [sw, sh] = info.screen_size_px.map(|v| v as i32);
        let rect = px_box(info.viewport, info.pixels_per_point, sh);
        let (w, h) = (rect[2] - rect[0], rect[3] - rect[1]);
        let quad = cut(
            cut(rect, px_box(info.clip_rect, info.pixels_per_point, sh)),
            [0, 0, sw, sh],
        );
        if empty(quad) {
            return Ok(());
        }
        let size = (w.min(MAX_BACK), h.min(MAX_BACK));
        if self.back.as_ref().is_none_or(|(t, _)| (t.w, t.h) != size) {
            if let Some((old, _)) = self.back.take() {
                old.delete(gl);
            }
            self.back = Some((self.target(gl, size.0, size.1)?, None));
        }
        let Some((cache, shown)) = self.back.as_mut() else {
            return Ok(());
        };
        gl.disable(glow::BLEND);
        if *shown != Some(*scene) {
            gl.disable(glow::SCISSOR_TEST);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(cache.fbo));
            gl.viewport(0, 0, cache.w, cache.h);
            let p = &mut self.programs[BACK];
            gl.use_program(Some(p.id));
            p.set(gl, "u_size", &[cache.w as f32, cache.h as f32]);
            p.set(gl, "u_top", &scene.top);
            p.set(gl, "u_bottom", &scene.bottom);
            let l = &scene.lights;
            p.set(
                gl,
                "u_lpos",
                &l.map(|l| [l.pos[0], l.pos[1], l.radius, l.strength])
                    .concat(),
            );
            p.set(
                gl,
                "u_lcol",
                &l.map(|l| [l.color[0], l.color[1], l.color[2], 0.0])
                    .concat(),
            );
            p.set(
                gl,
                "u_wave",
                &[scene.ribbons, scene.holo, scene.flow, scene.vignette],
            );
            p.set(gl, "u_riba", &scene.ribbon_a);
            p.set(gl, "u_ribb", &scene.ribbon_b);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            *shown = Some(*scene);
        }
        gl.bind_framebuffer(glow::FRAMEBUFFER, target);
        gl.enable(glow::SCISSOR_TEST); // still the clip rect egui has set
        gl.viewport(quad[0], quad[1], quad[2] - quad[0], quad[3] - quad[1]);
        gl.bind_texture(glow::TEXTURE_2D, Some(cache.texture));
        let p = &mut self.programs[COPY];
        gl.use_program(Some(p.id));
        p.set(gl, "u_texel", &[1.0 / w as f32, 1.0 / h as f32]);
        p.set(gl, "u_clamp", &[rect[0] as f32, rect[1] as f32, 0.0, 0.0]);
        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        Ok(())
    }

    #[allow(clippy::manual_clamp)] // max().min() turns NaN into a bound; clamp() would pass NaN on to the GPU
    unsafe fn glass(
        &mut self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        target: Option<glow::Framebuffer>,
        radius: f32,
        glass: &Glass,
        scale: f32,
    ) -> Result<(), String> {
        let [sw, sh] = info.screen_size_px.map(|v| v as i32);
        let screen = [0, 0, sw, sh];
        let k = info.pixels_per_point * scale; // px per point of the caller
        let pane = px_box(info.viewport, info.pixels_per_point, sh);
        // What is drawn: the pane and its shadow, inside the clip rect and the window.
        // `max` then `min` also turns NaN into 0; without the cap an absurd value overflows the pixel maths below.
        let shadow = if glass.shadow > 0.0 {
            (glass.shadow_blur.max(0.0) + glass.shadow_y.abs()) * k
        } else {
            0.0
        };
        let shadow = shadow.max(0.0).min(MAX_REACH);
        let quad = cut(
            cut(
                grow(pane, shadow.ceil() as i32 + 1),
                px_box(info.clip_rect, info.pixels_per_point, sh),
            ),
            screen,
        );
        if empty(quad) {
            return Ok(());
        }
        // The blur radius is a Gaussian sigma. Levels double it; the last up-pass is blended in for the rest.
        let blur = (glass.blur.max(0.0) * k).min(level_var(MAX_LEVEL).sqrt()); // more than that is not blurred anyway
        let n = (2..MAX_LEVEL)
            .find(|&n| level_var(n) >= blur * blur)
            .unwrap_or(MAX_LEVEL);
        let part =
            ((blur * blur - level_var(n - 1)) / (level_var(n) - level_var(n - 1))).clamp(0.0, 1.0);
        self.fit(gl, sw, sh, n)?;
        let mut region = [[0; 4]; MAX_LEVEL + 1];
        let seen = cut(pane, quad);
        if !empty(seen) {
            // Level i is aligned to the window (its texel = 2^i window pixels), not to the pane: the blur of
            // still content does not change when the pane moves. The margin is what the blur and the lens reach.
            // The lens looks outside the pane only when the refraction is negative (see `bend` in the shader).
            let lens =
                (-glass.refraction).max(0.0) * (1.0 + 0.4 * glass.dispersion.clamp(0.0, 1.0)) * k;
            let reach = (3.0 * blur + lens).max(0.0).min(MAX_REACH);
            region[0] = cut(grow(seen, reach.ceil() as i32 + 2), screen);
            for i in 1..=n {
                let r = region[i - 1];
                region[i] = [r[0] >> 1, r[1] >> 1, (r[2] + 1) >> 1, (r[3] + 1) >> 1];
            }
            let r = region[0];
            gl.disable(glow::SCISSOR_TEST);
            gl.bind_framebuffer(glow::FRAMEBUFFER, target);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.pyramid[0].texture));
            gl.copy_tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                r[0],
                r[1],
                r[0],
                r[1],
                r[2] - r[0],
                r[3] - r[1],
            );
            for i in 1..=n {
                self.pass(gl, DOWN, i - 1, i, region[i - 1], region[i], 1.0);
            }
            for i in (1..n).rev() {
                self.pass(
                    gl,
                    UP,
                    i + 1,
                    i,
                    region[i + 1],
                    region[i],
                    if i == n - 1 { part } else { 1.0 },
                );
            }
        }
        let half = [
            (pane[2] - pane[0]) as f32 / 2.0,
            (pane[3] - pane[1]) as f32 / 2.0,
        ];
        let limit = half[0].min(half[1]);
        let corner = (radius * k).clamp(0.0, limit);
        let bevel = (glass.bevel * k).min(limit).max(0.001);
        let light = glass.light[0].hypot(glass.light[1]).max(1e-6);
        gl.bind_framebuffer(glow::FRAMEBUFFER, target);
        gl.enable(glow::SCISSOR_TEST); // still the clip rect egui has set
        gl.viewport(quad[0], quad[1], quad[2] - quad[0], quad[3] - quad[1]);
        gl.enable(glow::BLEND);
        gl.blend_func_separate(
            glow::ONE,
            glow::ONE_MINUS_SRC_ALPHA,
            glow::ONE_MINUS_DST_ALPHA,
            glow::ONE,
        );
        let (sharp, blurred, p) = (
            &self.pyramid[0],
            &self.pyramid[1],
            &mut self.programs[GLASS],
        );
        gl.active_texture(glow::TEXTURE1);
        let unit1 = gl.get_parameter_texture(glow::TEXTURE_BINDING_2D);
        gl.bind_texture(glow::TEXTURE_2D, Some(sharp.texture));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(blurred.texture));
        gl.use_program(Some(p.id));
        let at = p
            .uniforms
            .entry("u_sharp")
            .or_insert_with(|| gl.get_uniform_location(p.id, "u_sharp"))
            .as_ref();
        gl.uniform_1_i32(at, 1);
        let r = region[0].map(|v| v as f32);
        p.set(
            gl,
            "u_stexel",
            &[1.0 / sharp.w as f32, 1.0 / sharp.h as f32],
        );
        p.set(
            gl,
            "u_sclamp",
            &[r[0] + 0.5, r[1] + 0.5, r[2] - 0.5, r[3] - 0.5],
        );
        let r = region[1].map(|v| v as f32);
        p.set(
            gl,
            "u_texel",
            &[1.0 / blurred.w as f32, 1.0 / blurred.h as f32],
        );
        p.set(
            gl,
            "u_clamp",
            &[r[0] + 0.5, r[1] + 0.5, r[2] - 0.5, r[3] - 0.5],
        );
        p.set(
            gl,
            "u_rect",
            &[
                (pane[0] + pane[2]) as f32 / 2.0,
                (pane[1] + pane[3]) as f32 / 2.0,
                half[0],
                half[1],
            ],
        );
        let cap = |v: f32| v.max(-MAX_REACH).min(MAX_REACH); // an infinite uniform would turn the pane into NaN
        p.set(
            gl,
            "u_shape",
            &[
                corner,
                corner.max(bevel).min(limit),
                bevel,
                cap(glass.refraction * k),
            ],
        );
        p.set(
            gl,
            "u_look",
            &[
                glass.dispersion.clamp(0.0, 1.0),
                glass.saturation,
                glass.brightness,
                glass.opacity,
            ],
        );
        p.set(gl, "u_tint", &glass.tint);
        p.set(gl, "u_border", &glass.border);
        p.set(
            gl,
            "u_rim",
            &[
                glass.rim,
                glass.rim_holo,
                glass.light[0] / light,
                -glass.light[1] / light,
            ],
        );
        p.set(
            gl,
            "u_shadow",
            &[
                glass.shadow.clamp(0.0, 1.0),
                cap(glass.shadow_blur * k).max(0.5),
                cap(-glass.shadow_y * k),
                k,
            ],
        );
        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, unit1);
        gl.active_texture(glow::TEXTURE0);
        Ok(())
    }
}
