//! Dear ImGui front end, modelled on MiniXBVM: movable windows over a
//! background image (Computer, Schematic, RAM) plus Microcode, Controller and
//! Control Word windows, and a Programmer (assembler) window.

mod assets;
mod card;
mod clock_view;
mod computer_panel;
mod control_word;
mod controller;
mod microcode;
mod programmer;
mod ram;
mod schematic;
mod theme;

use std::{num::NonZeroU32, time::Instant};

use glow::HasContext;
use glutin::{
    config::ConfigTemplateBuilder,
    context::{ContextAttributesBuilder, NotCurrentGlContext, PossiblyCurrentContext},
    display::{GetGlDisplay, GlDisplay},
    surface::{GlSurface, Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface},
};
use imgui::{Condition, Key, Textures, Ui};
use imgui_glow_renderer::Renderer;
use imgui_winit_support::{HiDpiMode, WinitPlatform};
use raw_window_handle::HasWindowHandle;
use winit::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::EventLoop,
    window::{Window, WindowAttributes},
};

use crate::emulator::Emulator;
use assets::{Assets, Fonts};

const TITLE: &str = "SAP-1 Emulator";
const WINDOW_SIZE: [u32; 2] = [1440, 900];

/// Number base used by the RAM inspector columns.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Base {
    Bin,
    Oct,
    Hex,
    Dec,
    Ascii,
}

impl Base {
    pub fn label(self) -> &'static str {
        match self {
            Base::Bin => "Bin",
            Base::Oct => "Oct",
            Base::Hex => "Hex",
            Base::Dec => "Dec",
            Base::Ascii => "Asc",
        }
    }

    /// Next base on click; ASCII only makes sense for data.
    pub fn next(self, allow_ascii: bool) -> Self {
        match self {
            Base::Bin => Base::Oct,
            Base::Oct => Base::Hex,
            Base::Hex => Base::Dec,
            Base::Dec if allow_ascii => Base::Ascii,
            Base::Dec | Base::Ascii => Base::Bin,
        }
    }

    pub fn format(self, value: usize, bits: usize) -> String {
        match self {
            Base::Bin => format!("{value:0bits$b}"),
            Base::Oct => format!("{value:0w$o}", w = bits.div_ceil(3)),
            Base::Hex => format!("{value:0w$X}", w = bits.div_ceil(4)),
            Base::Dec => format!("{value}"),
            Base::Ascii => match char::from_u32(value as u32) {
                Some(c) if c.is_ascii_graphic() || c == ' ' => format!("'{c}'"),
                _ => ".".to_string(),
            },
        }
    }
}

/// Which windows are shown.
pub struct Visible {
    pub computer: bool,
    pub schematic: bool,
    pub ram: bool,
    pub microcode: bool,
    pub controller: bool,
    pub control_word: bool,
    pub programmer: bool,
    pub about: bool,
}

pub struct GuiState {
    pub visible: Visible,
    pub programmer: programmer::Programmer,
    pub addr_base: Base,
    pub data_base: Base,
    /// Bring the RAM window to the front on the next frame ("Inspect").
    pub focus_ram: bool,
    /// Last microcode address scrolled to, to follow the current one.
    pub last_rom_address: Option<usize>,
    pub quit: bool,
}

impl GuiState {
    fn new(program: &[u8]) -> Self {
        Self {
            programmer: programmer::Programmer::new(program),
            visible: Visible {
                computer: true,
                schematic: true,
                ram: true,
                microcode: true,
                controller: true,
                control_word: true,
                programmer: true,
                about: false,
            },
            addr_base: Base::Bin,
            data_base: Base::Bin,
            focus_ram: false,
            last_rom_address: None,
            quit: false,
        }
    }
}

/// Everything a window needs to draw itself.
pub struct Frame<'a> {
    pub ui: &'a Ui,
    pub emu: &'a mut Emulator,
    pub state: &'a mut GuiState,
    pub assets: &'a Assets,
    pub fonts: &'a Fonts,
}

#[derive(Clone, Copy)]
pub enum Win {
    Computer,
    Controller,
    Schematic,
    Ram,
    ControlWord,
    Microcode,
    Programmer,
}

/// Default position and size of each window, from the size of the main
/// window (applied the first time a window appears).
pub fn layout(ui: &Ui, win: Win) -> ([f32; 2], [f32; 2]) {
    const GAP: f32 = 8.0;
    const TOP: f32 = 30.0;
    const LEFT_W: f32 = 300.0;
    const RIGHT_W: f32 = 388.0;
    const TOP_H: f32 = 430.0;
    const CONTROL_WORD_H: f32 = 64.0;
    let [w, h] = ui.io().display_size;
    let mid_x = GAP + LEFT_W + GAP;
    let mid_w = (w - mid_x - GAP - RIGHT_W - GAP).max(300.0);
    let bottom_y = TOP + TOP_H + GAP;
    let control_word_y = h - GAP - CONTROL_WORD_H;
    let right_x = w - GAP - RIGHT_W;
    let right_split = TOP + (h - TOP) * 0.45;
    match win {
        Win::Computer => ([GAP, TOP], [LEFT_W, TOP_H]),
        Win::Controller => ([GAP, bottom_y], [LEFT_W, h - GAP - bottom_y]),
        Win::Schematic => ([mid_x, TOP], [mid_w, TOP_H]),
        Win::Ram => ([mid_x, bottom_y], [mid_w, control_word_y - GAP - bottom_y]),
        Win::ControlWord => ([mid_x, control_word_y], [mid_w, CONTROL_WORD_H]),
        // Right column: microcode above, programmer below.
        Win::Microcode => ([right_x, TOP], [RIGHT_W, right_split - GAP - TOP]),
        Win::Programmer => ([right_x, right_split], [RIGHT_W, h - GAP - right_split]),
    }
}

fn keyboard(ui: &Ui, emu: &mut Emulator) {
    if ui.io().want_text_input {
        return;
    }
    if ui.is_key_pressed(Key::Space) {
        emu.toggle_running();
    }
    if ui.is_key_pressed(Key::RightArrow) {
        emu.step();
    }
    if ui.is_key_pressed(Key::LeftArrow) {
        emu.step_back();
    }
    if ui.is_key_pressed(Key::UpArrow) {
        emu.clock.faster();
    }
    if ui.is_key_pressed(Key::DownArrow) {
        emu.clock.slower();
    }
    if ui.is_key_pressed_no_repeat(Key::R) {
        emu.reset();
    }
}

fn menu_bar(f: &mut Frame) {
    let ui = f.ui;
    let Some(_bar) = ui.begin_main_menu_bar() else { return };
    if let Some(_menu) = ui.begin_menu("File") {
        if ui.menu_item_config("Reset").shortcut("R").build() {
            f.emu.reset();
        }
        if ui.menu_item("Quit") {
            f.state.quit = true;
        }
    }
    if let Some(_menu) = ui.begin_menu("View") {
        let v = &mut f.state.visible;
        for (name, flag) in [
            ("Computer", &mut v.computer),
            ("Schematic", &mut v.schematic),
            ("RAM", &mut v.ram),
            ("Microcode", &mut v.microcode),
            ("Controller", &mut v.controller),
            ("Control Word", &mut v.control_word),
            ("Programmer", &mut v.programmer),
        ] {
            if ui.menu_item_config(name).selected(*flag).build() {
                *flag = !*flag;
            }
        }
    }
    if let Some(_menu) = ui.begin_menu("Help") {
        if ui.menu_item("About") {
            f.state.visible.about = true;
        }
    }
}

fn about(f: &mut Frame) {
    let mut open = f.state.visible.about;
    if !open {
        return;
    }
    let ui = f.ui;
    let logo = f.assets.logo;
    ui.window("About")
        .opened(&mut open)
        .always_auto_resize(true)
        .position([520.0, 300.0], Condition::Appearing)
        .build(|| {
            imgui::Image::new(logo.id, logo.size).build(ui);
            ui.text("SAP-1 emulator (Ben Eater's 8-bit breadboard computer).");
            ui.text("Interface after MiniXBVM.");
            ui.separator();
            for (key, what) in [
                ("Space", "Run / pause the clock"),
                ("Right", "Step one clock edge forward"),
                ("Left", "Step one clock edge back"),
                ("Up / Down", "Faster / slower clock"),
                ("R", "Reset (reload the program)"),
            ] {
                ui.text_colored(theme::SKY_BLUE, format!("{key:<10}"));
                ui.same_line();
                ui.text(what);
            }
        });
    f.state.visible.about = open;
}

fn draw(f: &mut Frame) {
    // Background image stretched over the whole window, as in MiniXBVM.
    let size = f.ui.io().display_size;
    f.ui.get_background_draw_list().add_image(f.assets.background.id, [0.0, 0.0], size).build();
    keyboard(f.ui, f.emu);
    menu_bar(f);
    computer_panel::draw(f);
    schematic::draw(f);
    ram::draw(f);
    microcode::draw(f);
    controller::draw(f);
    control_word::draw(f);
    programmer::draw(f);
    about(f);
}

fn create_window(event_loop: &EventLoop<()>) -> (Window, Surface<WindowSurface>, PossiblyCurrentContext) {
    let attributes = WindowAttributes::default()
        .with_title(TITLE)
        .with_inner_size(LogicalSize::new(WINDOW_SIZE[0], WINDOW_SIZE[1]));
    let (window, config) = glutin_winit::DisplayBuilder::new()
        .with_window_attributes(Some(attributes))
        .build(event_loop, ConfigTemplateBuilder::new(), |mut configs| configs.next().unwrap())
        .expect("failed to create the OpenGL window");
    let window = window.unwrap();
    let handle = window.window_handle().unwrap().as_raw();
    let context = unsafe {
        config
            .display()
            .create_context(&config, &ContextAttributesBuilder::new().build(Some(handle)))
            .expect("failed to create the OpenGL context")
    };
    let size = window.inner_size();
    let surface_attributes = SurfaceAttributesBuilder::<WindowSurface>::new().with_srgb(Some(true)).build(
        handle,
        NonZeroU32::new(size.width.max(1)).unwrap(),
        NonZeroU32::new(size.height.max(1)).unwrap(),
    );
    let surface = unsafe {
        config
            .display()
            .create_window_surface(&config, &surface_attributes)
            .expect("failed to create the OpenGL surface")
    };
    let context = context.make_current(&surface).expect("failed to make the OpenGL context current");
    // Vsync; not fatal if the driver refuses.
    let _ = surface.set_swap_interval(&context, SwapInterval::Wait(NonZeroU32::new(1).unwrap()));
    (window, surface, context)
}

pub fn run(mut emu: Emulator) {
    let event_loop = EventLoop::new().expect("failed to create the event loop");
    let (window, surface, context) = create_window(&event_loop);

    let mut imgui = imgui::Context::create();
    imgui.set_ini_filename(None);
    let mut platform = WinitPlatform::new(&mut imgui);
    platform.attach_window(imgui.io_mut(), &window, HiDpiMode::Default);
    let fonts = Fonts::load(&mut imgui, platform.hidpi_factor() as f32);
    theme::apply_style(imgui.style_mut());

    let gl = unsafe { glow::Context::from_loader_function_cstr(|s| context.display().get_proc_address(s).cast()) };
    let mut textures = Textures::<glow::Texture>::default();
    let mut renderer = Renderer::new(&gl, &mut imgui, &mut textures, true).expect("failed to create the renderer");
    let assets = Assets::load(&gl, &mut textures);

    let mut state = GuiState::new(emu.program());
    let mut last_frame = Instant::now();

    #[allow(deprecated)]
    event_loop
        .run(move |event, target| match event {
            Event::NewEvents(_) => {
                let now = Instant::now();
                imgui.io_mut().update_delta_time(now - last_frame);
                last_frame = now;
            }
            Event::AboutToWait => {
                emu.update();
                platform.prepare_frame(imgui.io_mut(), &window).expect("prepare_frame");
                window.request_redraw();
            }
            Event::WindowEvent { event: WindowEvent::RedrawRequested, .. } => {
                unsafe {
                    gl.clear_color(0.0, 0.0, 0.0, 1.0);
                    gl.clear(glow::COLOR_BUFFER_BIT);
                }
                let ui = imgui.frame();
                draw(&mut Frame { ui, emu: &mut emu, state: &mut state, assets: &assets, fonts: &fonts });
                if state.quit {
                    target.exit();
                }
                platform.prepare_render(ui, &window);
                renderer.render(&gl, &textures, imgui.render()).expect("render");
                surface.swap_buffers(&context).expect("swap_buffers");
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => target.exit(),
            Event::WindowEvent { event: WindowEvent::Resized(size), .. } => {
                if size.width > 0 && size.height > 0 {
                    surface.resize(&context, NonZeroU32::new(size.width).unwrap(), NonZeroU32::new(size.height).unwrap());
                }
                platform.handle_event(imgui.io_mut(), &window, &event);
            }
            Event::LoopExiting => renderer.destroy(&gl),
            event => platform.handle_event(imgui.io_mut(), &window, &event),
        })
        .expect("event loop error");
}
