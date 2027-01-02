//! Toast motion: a small pill holding the icon drops out of the top bar and
//! springs open into the card; leaving, it folds back into the pill and shoots
//! off the right edge. Keyframes were read frame by frame off a 30 fps
//! reference and mirrored vertically (the reference rises from a bottom bar).

use std::time::Duration;

pub const EXIT: Duration = Duration::from_millis(266);
pub const SHIFT: Duration = Duration::from_millis(400);

/// `notifications.position`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Position {
    #[default]
    Right,
    Left,
    Center,
}

impl Position {
    pub fn parse(v: &str) -> Self {
        match v {
            "top-left" => Self::Left,
            "top-center" => Self::Center,
            _ => Self::Right,
        }
    }
}

/// The keyframes are written for the top-right corner. Top-left is their mirror
/// image; in the centre the pill comes straight down and leaves straight up.
fn place(mut pose: Pose, at: Position, leaving: bool) -> Pose {
    match at {
        Position::Right => {}
        Position::Left => pose.dx = -pose.dx,
        Position::Center => {
            if leaving {
                // the sideways flight turns into an upward one
                pose.dy -= pose.dx.max(0.0) * 1.3;
            } else if pose.dy < 0.0 {
                pose.dy *= 1.6;
            }
            pose.dx = 0.0;
        }
    }
    pose
}

/// Card relative to its resting rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Size, as a fraction of the card.
    pub sx: f32,
    pub sy: f32,
    /// Centre offset, as a fraction of the card size (+x right, +y down).
    pub dx: f32,
    pub dy: f32,
    pub alpha: f32,
}

pub const REST: Pose = Pose { sx: 1.0, sy: 1.0, dx: 0.0, dy: 0.0, alpha: 1.0 };

const fn p(sx: f32, sy: f32, dx: f32, dy: f32, alpha: f32) -> Pose {
    Pose { sx, sy, dx, dy, alpha }
}

/// (ms, pose)
const ENTER_KEYS: &[(f32, Pose)] = &[
    (0.0, p(0.16, 0.30, 0.36, -0.35, 0.90)),
    (40.0, p(0.46, 0.49, 0.10, -0.26, 0.95)),
    (100.0, p(0.81, 0.76, -0.05, -0.12, 1.0)),
    (133.0, p(1.04, 0.99, -0.02, -0.02, 1.0)),
    (200.0, p(1.09, 1.08, -0.01, 0.04, 1.0)),
    (266.0, p(1.04, 1.04, 0.0, 0.02, 1.0)),
    (333.0, p(1.0, 1.0, 0.0, 0.0, 1.0)),
    (366.0, p(0.985, 0.985, 0.0, 0.0, 1.0)),
    (433.0, REST),
];

const EXIT_KEYS: &[(f32, Pose)] = &[
    (0.0, REST),
    (33.0, p(0.81, 0.81, 0.0, -0.08, 1.0)),
    (66.0, p(0.56, 0.62, 0.0, -0.19, 1.0)),
    (100.0, p(0.37, 0.47, 0.08, -0.27, 1.0)),
    (133.0, p(0.23, 0.36, 0.32, -0.33, 1.0)),
    (166.0, p(0.23, 0.36, 0.50, -0.33, 1.0)),
    (200.0, p(0.23, 0.36, 0.66, -0.33, 0.8)),
    (266.0, p(0.23, 0.36, 0.85, -0.33, 0.0)),
];

fn sample(keys: &[(f32, Pose)], ms: f32) -> Pose {
    let Some(i) = keys.iter().position(|k| k.0 > ms) else { return keys[keys.len() - 1].1 };
    if i == 0 {
        return keys[0].1;
    }
    let ((t0, a), (t1, b)) = (keys[i - 1], keys[i]);
    let u = (ms - t0) / (t1 - t0);
    let l = |a: f32, b: f32| a + (b - a) * u;
    p(l(a.sx, b.sx), l(a.sy, b.sy), l(a.dx, b.dx), l(a.dy, b.dy), l(a.alpha, b.alpha))
}

pub fn enter(age: Duration, at: Position) -> Pose {
    place(sample(ENTER_KEYS, age.as_secs_f32() * 1000.0), at, false)
}

pub fn exit(age: Duration, at: Position) -> Pose {
    place(sample(EXIT_KEYS, age.as_secs_f32() * 1000.0), at, true)
}

/// 0 → 1 with a small overshoot, for cards making room for a new one.
pub fn shift(u: f32) -> f32 {
    let v = u.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.2 * v * v * v + 1.2 * v * v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_mirrors_right_and_centre_stays_centred() {
        for ms in [0, 40, 100, 200] {
            let t = Duration::from_millis(ms);
            for f in [enter, exit] {
                let r = f(t, Position::Right);
                assert_eq!(f(t, Position::Left).dx, -r.dx);
                assert_eq!(f(t, Position::Center).dx, 0.0);
            }
        }
    }
}
