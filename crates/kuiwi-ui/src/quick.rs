//! Quick Actions: the panel that comes down from the top of any screen.

use crate::canvas::{Align, BLACK, Canvas, LIGHT, Rect, WHITE, bold, plain};
use crate::device::BRIGHTEST;
use crate::state::Settings;
use crate::{Lights, Status, icons};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Nothing,
    Close,
    Airplane,
    Dark,
    Settings,
    /// When the screen turns warm by itself.
    Night,
    Set(Lights),
    AutoBrightness,
    /// Along the brightness slider: where it starts, and its length.
    Brightness(f32, f32),
    Warmth(f32, f32),
}

/// The step at a place along a slider.
pub fn step(x: f32, start: f32, length: f32) -> u8 {
    (((x - start) / length).clamp(0.0, 1.0) * f32::from(BRIGHTEST)).round() as u8
}

fn slider(c: &mut Canvas, y: f32, name: &str, now: u8) -> (f32, f32) {
    let w = c.width();
    c.text(67.0, y - 114.0, name, plain(36.0), Align::Left);
    icons::minus(c, 85.0, y);
    icons::plus(c, w - 84.0, y);
    let (start, length) = (145.0, w - 288.0);
    let x = start + f32::from(now) / f32::from(BRIGHTEST) * length;
    c.fill(Rect::new(start, y - 2.0, length, 4.0), BLACK);
    c.panel(Rect::new(start, y - 7.0, (x - start).max(14.0), 14.0), 7.0, 7.0, BLACK, BLACK);
    c.dot(x, y, 35.0, BLACK);
    c.dot(x, y, 33.0, WHITE);
    c.text(x, y - 54.0, &now.to_string(), plain(29.0), Align::Center);
    (start, length)
}

pub fn draw(c: &mut Canvas, settings: &Settings, status: &Status) -> Vec<(Rect, Action)> {
    let w = c.width();
    let lights = status.lights;
    let sliders = [lights.brightness, lights.warmth].iter().flatten().count() as f32;
    let bottom = 430.0 + sliders * 254.0 + if sliders > 0.0 { 60.0 } else { 20.0 } + 48.0;
    let mut touch = vec![
        (Rect::new(0.0, 0.0, w, c.height()), Action::Close),
        (Rect::new(0.0, 0.0, w, bottom), Action::Nothing),
        (Rect::new(0.0, bottom - 90.0, w, 130.0), Action::Close),
    ];
    c.fill(Rect::new(0.0, 0.0, w, bottom), WHITE);
    c.fill(Rect::new(0.0, bottom, w, 9.0), BLACK);
    icons::handle(c, w / 2.0, bottom - 40.0);

    c.text(36.0, 70.0, &status.time, bold(38.0), Align::Left);
    c.text(36.0, 122.0, &status.clock.date(), plain(34.0), Align::Left);
    icons::battery(c, w - 36.0, 52.0, status.battery, status.charging);
    c.text(w - 108.0, 64.0, &format!("{}%", status.battery), plain(34.0), Align::Right);
    if let Some(level) = status.cover_battery {
        c.text(w - 36.0, 122.0, &format!("Cover: {level}%"), plain(34.0), Align::Right);
    }

    type Icon = fn(&mut Canvas, f32, f32, u8);
    let circles: [(&str, bool, Icon, Action); 3] = [
        (if status.airplane { "Airplane Mode On" } else { "Airplane Mode Off" }, status.airplane, |c, x, y, ink| icons::airplane(c, x, y, 28.0, ink), Action::Airplane),
        ("Dark Mode", settings.dark, icons::moon, Action::Dark),
        ("All Settings", false, icons::gear, Action::Settings),
    ];
    for (n, (name, on, icon, action)) in circles.into_iter().enumerate() {
        let x = w * (0.168 + 0.332 * n as f32);
        c.dot(x, 244.0, 51.0, BLACK);
        if !on {
            c.dot(x, 244.0, 48.0, WHITE);
        }
        icon(c, x, 244.0, if on { WHITE } else { BLACK });
        c.text(x, 352.0, name, plain(34.0), Align::Center);
        touch.push((Rect::new(x - w * 0.16, 175.0, w * 0.32, 200.0), action));
    }
    c.fill(Rect::new(0.0, 418.0, w, 4.0), LIGHT);

    let mut auto_place = None;
    let mut y = 607.0;
    let mut row = |c: &mut Canvas, name: &str, now: u8, set: &dyn Fn(u8) -> Lights, slide: fn(f32, f32) -> Action| {
        let (start, length) = slider(c, y, name, now);
        touch.push((Rect::new(start - 30.0, y - 55.0, length + 60.0, 110.0), slide(start, length)));
        touch.push((Rect::new(0.0, y - 65.0, 115.0, 130.0), Action::Set(set(now.saturating_sub(1)))));
        touch.push((Rect::new(w - 115.0, y - 65.0, 115.0, 130.0), Action::Set(set((now + 1).min(BRIGHTEST)))));
        y += 254.0;
    };
    if let Some(now) = lights.brightness {
        row(c, "Brightness", now, &|step| lights.at(step), Action::Brightness);
    }
    if let (Some(_), Some(auto)) = (lights.brightness, lights.auto) {
        let y = 607.0 - 114.0;
        icons::switch(c, Rect::new(w - 133.0, y - 38.0, 97.0, 52.0), auto);
        let wide = c.text(w - 160.0, y, "Auto", plain(36.0), Align::Right);
        auto_place = Some(Rect::new(w - 220.0 - wide, y - 60.0, wide + 220.0, 95.0));
    }
    if let Some(now) = lights.warmth {
        row(c, "Warmth", now, &|step| Lights { warmth: Some(step), ..lights }, Action::Warmth);
        let y = y - 254.0 - 114.0;
        icons::chevron(c, w - 88.0, y - 12.0, 20.0);
        let wide = c.text(w - 152.0, y, if settings.night.on { "Schedule: On" } else { "Schedule: Off" }, plain(36.0), Align::Right);
        touch.push((Rect::new(w - 200.0 - wide, y - 60.0, wide + 200.0, 95.0), Action::Night));
    }
    touch.extend(auto_place.map(|place| (place, Action::AutoBrightness)));
    touch
}
