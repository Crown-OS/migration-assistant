//! A short ease-out from where the handle is shown to where it should be.

use iced::time::{Duration, Instant};

const DURATION: Duration = Duration::from_millis(160);

#[derive(Debug, Default, Clone, Copy)]
pub struct Glide {
    shown: Option<f32>,
    from: f32,
    target: f32,
    started: Option<Instant>,
}

impl Glide {
    pub fn shown(&self, target: f32) -> f32 {
        self.shown.unwrap_or(target)
    }

    /// Moves towards `target` as of `now`; true while there is still ground to cover.
    pub fn advance(&mut self, target: f32, now: Instant) -> bool {
        let Some(shown) = self.shown else {
            (self.shown, self.target) = (Some(target), target);
            return false;
        };
        if target != self.target {
            (self.from, self.target, self.started) = (shown, target, Some(now));
        }
        let Some(started) = self.started else {
            return false;
        };
        let progress =
            now.saturating_duration_since(started).as_secs_f32() / DURATION.as_secs_f32();
        if progress >= 1.0 {
            (self.shown, self.started) = (Some(target), None);
            return false;
        }
        self.shown = Some(self.from + (target - self.from) * ease_out(progress));
        true
    }
}

fn ease_out(progress: f32) -> f32 {
    1.0 - (1.0 - progress).powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_frame_shows_the_target_without_moving() {
        let mut glide = Glide::default();
        assert!(!glide.advance(0.5, Instant::now()));
        assert_eq!(glide.shown(0.9), 0.5);
    }

    #[test]
    fn a_new_target_eases_out_and_settles() {
        let start = Instant::now();
        let mut glide = Glide::default();
        glide.advance(0.0, start);
        assert!(glide.advance(1.0, start));
        assert!(glide.advance(1.0, start + DURATION / 2));
        let halfway = glide.shown(1.0);
        assert!(halfway > 0.5 && halfway < 1.0);
        assert!(!glide.advance(1.0, start + DURATION));
        assert_eq!(glide.shown(0.0), 1.0);
    }
}
