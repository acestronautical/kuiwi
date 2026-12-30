//! What a step such as "tap:100,200" means. The desktop version and the demo are told what to do in these.

use anyhow::{Result, bail};
use kuiwi_ui::{Input, Key};

use crate::gestures::finger;

pub fn numbers(rest: &str) -> Vec<f32> {
    rest.split(',').filter_map(|n| n.parse().ok()).collect()
}

/// Nothing for a step that is not a hand on the device.
pub fn inputs(step: &str) -> Result<Option<Vec<Input>>> {
    let (what, rest) = step.split_once(':').unwrap_or((step, ""));
    let input = match (what, &numbers(rest)[..]) {
        ("tap", [x, y]) => Input::Tap { x: *x, y: *y },
        ("swipe", [x, y, to_x, to_y]) => finger((*x, *y), (*to_x, *to_y)),
        ("move", [x, y, to_x, to_y]) => Input::Move { from: (*x, *y), to: (*to_x, *to_y) },
        ("hold", [x, y]) => Input::Hold { x: *x, y: *y },
        ("drag", [x, y]) => Input::Drag { x: *x, y: *y },
        ("drop", _) => Input::Drop,
        ("pinch", [x, y, to_x, to_y, by]) => Input::Pinch { from: (*x, *y), to: (*to_x, *to_y), by: *by },
        ("scroll", _) => Input::Scroll(rest == "down"),
        ("key", _) => Input::Key(match rest {
            "enter" => Key::Enter,
            "backspace" => Key::Backspace,
            _ => bail!("unknown key {rest:?}"),
        }),
        ("type", _) => return Ok(Some(rest.chars().map(|letter| Input::Key(Key::Char(letter))).collect())),
        // Whichever way the page buttons are set.
        ("next", _) => Input::Scroll(true),
        ("back", _) => Input::Scroll(false),
        ("upper", _) => Input::Forward,
        ("lower", _) => Input::Back,
        ("power", _) if rest.is_empty() => Input::Power,
        _ => return Ok(None),
    };
    Ok(Some(vec![input]))
}
