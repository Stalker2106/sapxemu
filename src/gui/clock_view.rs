//! Clock drawings for the Computer window: the clock waveform and the
//! transport icons (drawn as shapes, so they are centred and crisp at any
//! scale).

use imgui::{DrawListMut, Ui};

use super::theme::{Rgba, DIM, GRAY, WHITE};

/// Below this frequency the waveform follows each edge; from it up, edges
/// come faster than frames and the view would flicker, so it is triggered.
pub const TRIGGER_HZ: f64 = 8.0;

/// Half-periods shown: 16 up to 4 Hz, then 8 more per octave (64 at 256 Hz),
/// so the wave compresses as the clock speeds up.
pub fn waveform_halves(frequency: f64) -> usize {
    (16.0 + 8.0 * (frequency / 4.0).log2().max(0.0)).round().min(64.0) as usize
}

/// Square wave of the last `halves` half-periods.
///
/// Edge by edge: the current half-period (at the right) in `color`, older
/// ones in gray; before the first edge the line is low and dim.
///
/// Triggered (`triggered`), like an oscilloscope: the wave is drawn aligned
/// on a rising edge, all in `color`, so it stands still at any frequency.
pub fn draw_waveform(
    draw: &DrawListMut,
    min: [f32; 2],
    max: [f32; 2],
    edges: u64,
    high: bool,
    color: Rgba,
    halves: usize,
    triggered: bool,
) {
    if triggered {
        // Ends on a low half-period, so the rising edges fall at fixed places.
        let halves = halves & !1;
        let seg_w = (max[0] - min[0]) / halves as f32;
        let (y_hi, y_lo) = (min[1] + 2.0, max[1] - 2.0);
        for i in 0..halves {
            let x0 = min[0] + i as f32 * seg_w;
            let y = if i % 2 == 0 { y_hi } else { y_lo };
            draw.add_line([x0, y_hi], [x0, y_lo], color).thickness(1.5).build();
            draw.add_line([x0, y], [x0 + seg_w, y], color).thickness(1.5).build();
        }
        return;
    }
    let seg_w = (max[0] - min[0]) / halves as f32;
    let (y_hi, y_lo) = (min[1] + 2.0, max[1] - 2.0);
    let level_y = |h: bool| if h { y_hi } else { y_lo };
    for i in 0..halves {
        // `back` half-periods before the current one.
        let back = (halves - 1 - i) as u64;
        let (x0, x1) = (min[0] + i as f32 * seg_w, min[0] + (i + 1) as f32 * seg_w);
        if back > edges {
            // Before the first edge the clock was low.
            draw.add_line([x0, y_lo], [x1, y_lo], DIM).thickness(1.5).build();
            continue;
        }
        let level = high ^ (back % 2 == 1);
        let current = back == 0;
        let (c, t) = if current { (color, 2.5) } else { (GRAY, 1.5) };
        let y = level_y(level);
        draw.add_line([x0, y], [x1, y], c).thickness(t).build();
        // Edge at the start of the segment (none before power-on).
        if back < edges {
            draw.add_line([x0, y_hi], [x0, y_lo], c).thickness(t).build();
        }
    }
}

#[derive(Clone, Copy)]
pub enum Icon {
    Play,
    Pause,
    StepBack,
    StepForward,
    Reset,
}

fn draw_icon(draw: &DrawListMut, center: [f32; 2], s: f32, icon: Icon, color: Rgba) {
    let [cx, cy] = center;
    let triangle = |tip: f32, base: f32| {
        draw.add_triangle([base, cy - s], [base, cy + s], [tip, cy], color).filled(true).build();
    };
    let bar = |x0: f32, x1: f32| {
        draw.add_rect([x0, cy - s], [x1, cy + s], color).filled(true).build();
    };
    match icon {
        Icon::Play => triangle(cx + s, cx - s * 0.75),
        Icon::Pause => {
            bar(cx - s * 0.8, cx - s * 0.25);
            bar(cx + s * 0.25, cx + s * 0.8);
        }
        Icon::StepForward => {
            triangle(cx + s * 0.45, cx - s);
            bar(cx + s * 0.55, cx + s);
        }
        Icon::StepBack => {
            bar(cx - s, cx - s * 0.55);
            triangle(cx - s * 0.45, cx + s);
        }
        Icon::Reset => {
            // Three-quarter circle, arrow head at its end.
            let r = s * 0.85;
            let (start, end) = (-0.35 * std::f32::consts::PI, 1.2 * std::f32::consts::PI);
            let points: Vec<[f32; 2]> = (0..=24)
                .map(|i| {
                    let a = start + (end - start) * i as f32 / 24.0;
                    [cx + r * a.cos(), cy - r * a.sin()]
                })
                .collect();
            draw.add_polyline(points, color).thickness(2.5).build();
            // Head at the end of the arc, pointing along it (counter-clockwise, ⟲).
            let (x, y) = (cx + r * end.cos(), cy - r * end.sin());
            let (dx, dy) = (-end.sin(), -end.cos());
            let h = s * 0.6;
            draw.add_triangle(
                [x + dx * h, y + dy * h],
                [x - dy * h * 0.9, y + dx * h * 0.9],
                [x + dy * h * 0.9, y - dx * h * 0.9],
                color,
            )
            .filled(true)
            .build();
        }
    }
}

/// A button with a drawn icon; disabled buttons are dimmed and never fire.
pub fn icon_button(ui: &Ui, id: &str, icon: Icon, size: [f32; 2], enabled: bool, tooltip: &str) -> bool {
    let clicked = {
        let _disabled = ui.begin_disabled(!enabled);
        ui.button_with_size(format!("##{id}"), size)
    };
    let (min, max) = (ui.item_rect_min(), ui.item_rect_max());
    let center = [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0];
    draw_icon(&ui.get_window_draw_list(), center, size[1] * 0.27, icon, if enabled { WHITE } else { DIM });
    if ui.is_item_hovered_with_flags(imgui::ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        ui.tooltip_text(tooltip);
    }
    clicked && enabled
}
