//! What a finger means, from where it is and when.

use std::time::{Duration, Instant};

use kuiwi_ui::{Input, Way};

/// How far a finger may slip and still tap, in pixels.
pub const SLOP: f32 = 28.0;
/// How long a still finger takes to become a hold.
const HOLD: Duration = Duration::from_millis(500);

/// What a finger did between touching and lifting.
pub fn finger(from: (f32, f32), to: (f32, f32)) -> Input {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    if dx.abs().max(dy.abs()) < SLOP {
        return Input::Tap { x: from.0, y: from.1 };
    }
    let way = match (dx.abs() > dy.abs(), dx > 0.0, dy > 0.0) {
        (true, true, _) => Way::Right,
        (true, false, _) => Way::Left,
        (false, _, true) => Way::Down,
        (false, _, false) => Way::Up,
    };
    Input::Swipe { way, from, to }
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    from: (f32, f32),
    now: (f32, f32),
    since: Instant,
    moved: bool,
    held: bool,
    /// It has gone somewhere nobody has been told about.
    news: bool,
}

/// Follows one finger, or two together.
#[derive(Debug, Default)]
pub struct Gestures {
    finger: Option<Finger>,
    /// Where two fingers were first, and are now.
    two: Option<[[(f32, f32); 2]; 2]>,
}

impl Gestures {
    pub fn is_down(&self) -> bool {
        self.finger.is_some() || self.two.is_some()
    }

    pub fn down(&mut self, at: (f32, f32), now: Instant) {
        self.finger = Some(Finger { from: at, now: at, since: now, moved: false, held: false, news: false });
    }

    pub fn moved(&mut self, at: (f32, f32)) {
        if let Some(finger) = &mut self.finger {
            finger.now = at;
            finger.moved |= (at.0 - finger.from.0).hypot(at.1 - finger.from.1) > SLOP;
            finger.news = true;
        }
    }

    /// Two fingers are on the screen, so neither of them taps or swipes.
    pub fn two(&mut self, a: (f32, f32), b: (f32, f32)) {
        self.finger = None;
        let first = self.two.map_or([a, b], |[first, _]| first);
        self.two = Some([first, [a, b]]);
    }

    /// One of them has lifted.
    pub fn apart(&mut self) -> Option<Input> {
        let [[a, b], [now_a, now_b]] = self.two.take()?;
        let middle = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        // Fingers side by side are never closer than this.
        let far = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1).max(60.0);
        let (from, to, by) = (middle(a, b), middle(now_a, now_b), far(now_a, now_b) / far(a, b));
        let moved = (from.0 - to.0).hypot(from.1 - to.1) > SLOP;
        (moved || !(0.92..1.08).contains(&by)).then_some(Input::Pinch { from, to, by })
    }

    pub fn up(&mut self) -> Vec<Input> {
        match self.finger.take() {
            Some(Finger { held: true, now: (x, y), .. }) => vec![Input::Drag { x, y }, Input::Drop],
            Some(finger) => vec![self::finger(finger.from, finger.now)],
            None => Vec::new(),
        }
    }

    /// Forgets the finger, as when the screen goes to sleep under it.
    pub fn clear(&mut self) {
        self.finger = None;
        self.two = None;
    }

    /// Where a finger that is still down has got to. Asked once for each time the screen is drawn, so a slow screen
    /// does not fall behind.
    pub fn progress(&mut self, now: Instant) -> Option<Input> {
        let finger = self.finger.as_mut()?;
        if !finger.moved && !finger.held && now.duration_since(finger.since) >= HOLD {
            finger.held = true;
            return Some(Input::Hold { x: finger.from.0, y: finger.from.1 });
        }
        if !std::mem::take(&mut finger.news) {
            return None;
        }
        let (x, y) = finger.now;
        match (finger.held, finger.moved) {
            (true, _) => Some(Input::Drag { x, y }),
            (_, true) => Some(Input::Move { from: finger.from, to: finger.now }),
            _ => None,
        }
    }

    /// When to ask again although nothing has moved.
    pub fn due(&self, now: Instant) -> Option<Duration> {
        let finger = self.finger.filter(|finger| !finger.moved && !finger.held)?;
        Some(HOLD.saturating_sub(now.duration_since(finger.since)))
    }
}

#[cfg(test)]
mod tests {
    use super::{Gestures, HOLD};
    use kuiwi_ui::{Input, Way};
    use std::time::Instant;

    #[test]
    fn a_finger_taps_swipes_or_holds() {
        let (mut gestures, start) = (Gestures::default(), Instant::now());
        gestures.down((100.0, 100.0), start);
        gestures.moved((110.0, 95.0));
        assert_eq!(gestures.progress(start), None, "too small to matter");
        assert_eq!(gestures.up(), [Input::Tap { x: 100.0, y: 100.0 }]);

        gestures.down((100.0, 100.0), start);
        gestures.moved((300.0, 120.0));
        let (from, to) = ((100.0, 100.0), (300.0, 120.0));
        assert_eq!(gestures.progress(start + HOLD), Some(Input::Move { from, to }), "moving is not holding");
        assert_eq!(gestures.progress(start + HOLD), None, "nothing new");
        assert_eq!(gestures.up(), [Input::Swipe { way: Way::Right, from, to }]);

        gestures.down((100.0, 100.0), start);
        assert_eq!(gestures.due(start), Some(HOLD));
        assert_eq!(gestures.progress(start + HOLD), Some(Input::Hold { x: 100.0, y: 100.0 }));
        gestures.moved((300.0, 120.0));
        assert_eq!(gestures.progress(start + HOLD), Some(Input::Drag { x: 300.0, y: 120.0 }));
        assert_eq!(gestures.up(), [Input::Drag { x: 300.0, y: 120.0 }, Input::Drop]);
        assert_eq!(gestures.up(), []);
    }

    #[test]
    fn two_fingers_pinch_and_do_not_tap() {
        let (mut gestures, start) = (Gestures::default(), Instant::now());
        gestures.down((100.0, 500.0), start);
        gestures.two((100.0, 500.0), (300.0, 500.0));
        gestures.two((50.0, 500.0), (450.0, 500.0));
        assert_eq!(gestures.progress(start + HOLD), None);
        assert_eq!(gestures.apart(), Some(Input::Pinch { from: (200.0, 500.0), to: (250.0, 500.0), by: 2.0 }));
        assert_eq!((gestures.up(), gestures.apart()), (vec![], None));
        gestures.two((100.0, 500.0), (300.0, 500.0));
        gestures.two((103.0, 502.0), (301.0, 500.0));
        assert_eq!(gestures.apart(), None, "resting fingers mean nothing");
    }
}
