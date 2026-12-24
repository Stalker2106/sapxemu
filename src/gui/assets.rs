//! Images and fonts from MiniXBVM, embedded in the binary.

use glow::HasContext;
use imgui::{FontConfig, FontGlyphRanges, FontId, FontSource, TextureId, Textures};

pub const ICON_ERASE: &str = "\u{f4c5}";

#[derive(Clone, Copy)]
pub struct Tex {
    pub id: TextureId,
    pub size: [f32; 2],
}

pub struct Assets {
    pub background: Tex,
    pub logo: Tex,
}

pub struct Fonts {
    pub segment: FontId,
    pub icons: FontId,
}

fn upload(gl: &glow::Context, textures: &mut Textures<glow::Texture>, bytes: &[u8], scale: f32) -> Tex {
    let image = image::load_from_memory(bytes).expect("embedded image").to_rgba8();
    let (width, height) = image.dimensions();
    unsafe {
        let texture = gl.create_texture().expect("GL texture");
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as _);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as _);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as _);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as _);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::SRGB8_ALPHA8 as _,
            width as _,
            height as _,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            Some(image.as_raw()),
        );
        Tex { id: textures.insert(texture), size: [width as f32 * scale, height as f32 * scale] }
    }
}

impl Assets {
    pub fn load(gl: &glow::Context, textures: &mut Textures<glow::Texture>) -> Self {
        macro_rules! img {
            ($file:literal, $scale:expr) => {
                upload(gl, textures, include_bytes!(concat!("../../assets/img/", $file)), $scale)
            };
        }
        Self {
            background: img!("background.jpg", 1.0),
            logo: img!("logo.png", 0.5),
        }
    }
}

static TEXT_RANGES: [u32; 9] = [0x0020, 0x00FF, 0x2010, 0x2027, 0x2190, 0x22FF, 0x2500, 0x25FF, 0];
static ICON_RANGES: [u32; 3] = [0xf100, 0xf4cd, 0];

impl Fonts {
    /// Load FiraMono (default), Segment and Ionicons, rasterised at the
    /// window's pixel density so text stays sharp on HiDPI screens.
    pub fn load(ctx: &mut imgui::Context, hidpi: f32) -> Self {
        let fonts = ctx.fonts();
        let ttf = |data: &'static [u8], size: f32, ranges: &'static [u32]| FontSource::TtfData {
            data,
            size_pixels: size * hidpi,
            config: Some(FontConfig {
                glyph_ranges: FontGlyphRanges::from_slice(ranges),
                oversample_h: 2,
                ..FontConfig::default()
            }),
        };
        fonts.add_font(&[ttf(include_bytes!("../../assets/font/FiraMono.ttf"), 15.0, &TEXT_RANGES)]);
        let segment = fonts.add_font(&[ttf(include_bytes!("../../assets/font/Segment.ttf"), 64.0, &TEXT_RANGES)]);
        let icons = fonts.add_font(&[ttf(include_bytes!("../../assets/font/Ionicons.ttf"), 22.0, &ICON_RANGES)]);
        ctx.io_mut().font_global_scale = 1.0 / hidpi;
        Self { segment, icons }
    }
}
