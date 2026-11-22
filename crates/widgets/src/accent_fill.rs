use iced::gradient::Linear;
use iced::{Background, Gradient, Radians};
use migration_theme::accent;

/// The accent gradient, from its start colour to its end colour along `direction`
/// (`Radians(FRAC_PI_2)` runs left to right), with every stop scaled by `opacity`.
pub fn accent_gradient(direction: Radians, opacity: f32) -> Background {
    let current = accent();
    Gradient::Linear(
        Linear::new(direction)
            .add_stop(0.0, current.start.scale_alpha(opacity))
            .add_stop(1.0, current.end.scale_alpha(opacity)),
    )
    .into()
}
