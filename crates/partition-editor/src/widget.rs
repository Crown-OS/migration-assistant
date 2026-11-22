//! The canvas program: input handling, animation and the two cached layers.

use iced::keyboard::{self, Key, key::Named};
use iced::mouse::{self, Cursor, ScrollDelta};
use iced::widget::canvas::{Action, Event, Geometry, Program};
use iced::{Rectangle, Renderer, Theme, window};

use crate::geometry::ResizeBounds;
use crate::glide::Glide;
use crate::layer::Layer;
use crate::layout::{Scale, over_handle};
use crate::paint::{paint_divider, paint_track};

const PAGE_STEPS: i64 = 10;
const SHIFT_STEPS: i64 = 10;
const PIXELS_PER_SCROLL_STEP: f32 = 24.0;

pub struct PartitionEditor<OnChange> {
    bounds: ResizeBounds,
    allocation: u64,
    on_change: OnChange,
}

#[derive(Default)]
pub struct EditorState {
    dragging: bool,
    focused: bool,
    grab_offset: f32,
    scroll_residue: f32,
    glide: Glide,
    track: Layer<ResizeBounds>,
    divider: Layer<(ResizeBounds, u32, bool)>,
}

impl<OnChange> PartitionEditor<OnChange> {
    pub fn new(bounds: ResizeBounds, allocation: u64, on_change: OnChange) -> Self {
        Self {
            bounds,
            allocation: bounds.snap(allocation),
            on_change,
        }
    }

    fn target_fraction(&self) -> f32 {
        self.bounds.divider_fraction(self.allocation) as f32
    }

    /// Positive scrolls give CrownOS more room.
    fn scroll_steps(state: &mut EditorState, delta: &ScrollDelta) -> i64 {
        let dominant = |x: f32, y: f32| if x.abs() > y.abs() { -x } else { y };
        state.scroll_residue += match *delta {
            ScrollDelta::Lines { x, y } => dominant(x, y),
            ScrollDelta::Pixels { x, y } => dominant(x, y) / PIXELS_PER_SCROLL_STEP,
        };
        let whole = state.scroll_residue.trunc();
        state.scroll_residue -= whole;
        whole as i64
    }

    fn key_target(&self, key: &Key, shift: bool) -> Option<u64> {
        let stride = if shift { SHIFT_STEPS } else { 1 };
        let steps = match key {
            Key::Named(Named::ArrowLeft | Named::ArrowUp) => stride,
            Key::Named(Named::ArrowRight | Named::ArrowDown) => -stride,
            Key::Named(Named::PageUp) => PAGE_STEPS,
            Key::Named(Named::PageDown) => -PAGE_STEPS,
            Key::Named(Named::Home) => return Some(self.bounds.max),
            Key::Named(Named::End) => return Some(self.bounds.min),
            _ => return None,
        };
        Some(self.bounds.stepped(self.allocation, steps))
    }
}

impl<Message, OnChange: Fn(u64) -> Message> PartitionEditor<OnChange> {
    fn blur(state: &mut EditorState) -> Option<Action<Message>> {
        std::mem::take(&mut state.focused).then(Action::request_redraw)
    }

    fn commit(&self, allocation: u64) -> Action<Message> {
        if allocation == self.allocation {
            Action::capture()
        } else {
            Action::publish((self.on_change)(allocation)).and_capture()
        }
    }

    fn press(
        &self,
        state: &mut EditorState,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Option<Action<Message>> {
        let Some(position) = cursor.position_in(bounds) else {
            return Self::blur(state);
        };
        let scale = Scale::new(self.bounds, bounds.width);
        let divider_x = scale.divider_x(self.allocation);
        state.grab_offset = if over_handle(position.x, divider_x) {
            position.x - divider_x
        } else {
            0.0
        };
        (state.focused, state.dragging) = (true, true);
        Some(self.commit(scale.allocation_under(position.x - state.grab_offset)))
    }

    fn drag(
        &self,
        state: &EditorState,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Option<Action<Message>> {
        let position = cursor.position_from(bounds.position())?;
        let scale = Scale::new(self.bounds, bounds.width);
        Some(self.commit(scale.allocation_under(position.x - state.grab_offset)))
    }
}

impl<Message, OnChange: Fn(u64) -> Message> Program<Message> for PartitionEditor<OnChange> {
    type State = EditorState;

    fn update(
        &self,
        state: &mut EditorState,
        event: &Event,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Option<Action<Message>> {
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => state
                .glide
                .advance(self.target_fraction(), *now)
                .then(Action::request_redraw),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                self.press(state, bounds, cursor)
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.dragging => {
                self.drag(state, bounds, cursor)
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.dragging => {
                (state.dragging, state.grab_offset) = (false, 0.0);
                Some(Action::capture())
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                let steps = Self::scroll_steps(state, delta);
                Some(self.commit(self.bounds.stepped(self.allocation, steps)))
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Tab),
                ..
            }) => Self::blur(state),
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                if state.focused =>
            {
                self.key_target(key, modifiers.shift())
                    .map(|allocation| self.commit(allocation))
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &EditorState,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) -> Vec<Geometry> {
        let size = bounds.size();
        let shown = state.glide.shown(self.target_fraction());
        let divider_x = Scale::new(self.bounds, bounds.width).fraction_x(f64::from(shown));
        vec![
            state.track.draw(renderer, size, self.bounds, |frame| {
                paint_track(frame, &self.bounds)
            }),
            state.divider.draw(
                renderer,
                size,
                (self.bounds, shown.to_bits(), state.focused),
                |frame| paint_divider(frame, &self.bounds, divider_x, state.focused),
            ),
        ]
    }

    fn mouse_interaction(
        &self,
        state: &EditorState,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> mouse::Interaction {
        if state.dragging {
            return mouse::Interaction::Grabbing;
        }
        match cursor.position_in(bounds) {
            Some(position)
                if over_handle(
                    position.x,
                    Scale::new(self.bounds, bounds.width).divider_x(self.allocation),
                ) =>
            {
                mouse::Interaction::Grab
            }
            Some(_) => mouse::Interaction::Pointer,
            None => mouse::Interaction::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use iced::time::{Duration, Instant};
    use iced::{Point, keyboard::Modifiers};
    use migration_util::bytes::GIB;

    use super::*;
    use crate::layout::{BAR_HEIGHT, BAR_TOP, HEIGHT, MIN_INSTALLER_WIDTH};
    use crate::snapshots::{DESIGN, WIDTH, render_rgba, save_png};
    use migration_theme::palette::BACKGROUND;
    use std::path::Path;

    const BAR_Y: f32 = BAR_TOP + BAR_HEIGHT / 2.0;
    const CANVAS: Rectangle = Rectangle {
        x: 0.0,
        y: 0.0,
        width: WIDTH,
        height: HEIGHT,
    };
    const BOUNDS: ResizeBounds = ResizeBounds {
        total: 500 * GIB,
        used: 180 * GIB,
        min: 26 * GIB,
        max: 280 * GIB,
        borrowed: 2 * GIB,
        step: GIB,
    };

    type Editor = PartitionEditor<fn(u64) -> u64>;

    fn editor(allocation: u64) -> Editor {
        PartitionEditor::new(BOUNDS, allocation, |allocation| allocation)
    }

    fn x_for(allocation: u64) -> f32 {
        Scale::new(BOUNDS, WIDTH).divider_x(allocation)
    }

    fn reported(editor: &Editor, state: &mut EditorState, event: Event, x: f32) -> Option<u64> {
        let cursor = Cursor::Available(Point::new(x, BAR_Y));
        editor
            .update(state, &event, CANVAS, cursor)
            .and_then(|action| action.into_inner().0)
    }

    fn press_at(editor: &Editor, state: &mut EditorState, x: f32) -> Option<u64> {
        let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        reported(editor, state, press, x)
    }

    fn move_to(editor: &Editor, state: &mut EditorState, x: f32) -> Option<u64> {
        let position = Point::new(x, BAR_Y);
        reported(
            editor,
            state,
            Event::Mouse(mouse::Event::CursorMoved { position }),
            x,
        )
    }

    #[test]
    fn grabbing_the_handle_off_centre_does_not_make_it_jump() {
        let (editor, mut state) = (editor(100 * GIB), EditorState::default());
        assert_eq!(press_at(&editor, &mut state, x_for(100 * GIB) + 4.0), None);
        assert_eq!(
            move_to(&editor, &mut state, x_for(150 * GIB) + 4.0),
            Some(150 * GIB)
        );
    }

    #[test]
    fn clicking_the_bar_jumps_the_divider_there() {
        let (editor, mut state) = (editor(100 * GIB), EditorState::default());
        assert_eq!(
            press_at(&editor, &mut state, x_for(200 * GIB)),
            Some(200 * GIB)
        );
    }

    #[test]
    fn the_divider_cannot_be_dragged_past_its_limits() {
        let (editor, mut state) = (editor(100 * GIB), EditorState::default());
        press_at(&editor, &mut state, x_for(100 * GIB));
        assert_eq!(move_to(&editor, &mut state, -50.0), Some(BOUNDS.max));
        assert_eq!(move_to(&editor, &mut state, WIDTH + 50.0), Some(BOUNDS.min));
    }

    #[test]
    fn keys_move_the_divider_the_way_they_point() {
        let editor = editor(100 * GIB);
        let named = |key| Key::Named(key);
        assert_eq!(
            editor.key_target(&named(Named::ArrowLeft), false),
            Some(101 * GIB)
        );
        assert_eq!(
            editor.key_target(&named(Named::ArrowRight), false),
            Some(99 * GIB)
        );
        assert_eq!(
            editor.key_target(&named(Named::ArrowLeft), true),
            Some(110 * GIB)
        );
        assert_eq!(
            editor.key_target(&named(Named::PageDown), false),
            Some(90 * GIB)
        );
        assert_eq!(
            editor.key_target(&named(Named::Home), false),
            Some(BOUNDS.max)
        );
        assert_eq!(
            editor.key_target(&named(Named::End), false),
            Some(BOUNDS.min)
        );
        assert_eq!(editor.key_target(&Key::Character("a".into()), false), None);
    }

    fn key_press(named: Named) -> Event {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(named),
            modified_key: Key::Named(named),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: Modifiers::default(),
            text: None,
            repeat: false,
        })
    }

    fn redraws(editor: &Editor, state: &mut EditorState, event: Event, x: f32) -> bool {
        let cursor = Cursor::Available(Point::new(x, BAR_Y));
        editor
            .update(state, &event, CANVAS, cursor)
            .is_some_and(|action| action.into_inner().1 == window::RedrawRequest::NextFrame)
    }

    #[test]
    fn keys_only_act_once_the_bar_has_been_clicked() {
        let (editor, mut state) = (editor(100 * GIB), EditorState::default());
        let key = key_press(Named::ArrowLeft);
        assert_eq!(reported(&editor, &mut state, key.clone(), 0.0), None);
        press_at(&editor, &mut state, x_for(100 * GIB));
        assert_eq!(
            reported(&editor, &mut state, key.clone(), 0.0),
            Some(101 * GIB)
        );
        press_at(&editor, &mut state, WIDTH + 50.0);
        assert_eq!(reported(&editor, &mut state, key, 0.0), None);
    }

    #[test]
    fn tab_moves_focus_away_from_the_bar() {
        let (editor, mut state) = (editor(100 * GIB), EditorState::default());
        press_at(&editor, &mut state, x_for(100 * GIB));
        assert!(redraws(&editor, &mut state, key_press(Named::Tab), 0.0));
        assert_eq!(
            reported(&editor, &mut state, key_press(Named::ArrowLeft), 0.0),
            None
        );
        assert!(!redraws(&editor, &mut state, key_press(Named::Tab), 0.0));
    }

    #[test]
    fn clicking_elsewhere_repaints_the_handle_unfocused() {
        let (editor, mut state) = (editor(100 * GIB), EditorState::default());
        let press = || Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        press_at(&editor, &mut state, x_for(100 * GIB));
        assert!(redraws(&editor, &mut state, press(), WIDTH + 50.0));
        assert!(!redraws(&editor, &mut state, press(), WIDTH + 50.0));
    }

    #[test]
    fn scrolling_up_gives_crownos_more_room() {
        let (editor, mut state) = (editor(100 * GIB), EditorState::default());
        let scroll = |y| {
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: ScrollDelta::Pixels { x: 0.0, y },
            })
        };
        assert_eq!(reported(&editor, &mut state, scroll(12.0), 100.0), None);
        assert_eq!(
            reported(&editor, &mut state, scroll(12.0), 100.0),
            Some(101 * GIB)
        );
        assert_eq!(
            reported(
                &editor,
                &mut state,
                Event::Mouse(mouse::Event::WheelScrolled {
                    delta: ScrollDelta::Lines { x: 0.0, y: -3.0 },
                }),
                100.0
            ),
            Some(97 * GIB)
        );
    }

    #[test]
    fn the_two_sides_of_the_divider_are_painted_differently() {
        let allocation = 137 * GIB;
        if let Some(directory) = std::env::var_os("MIGRATION_ASSISTANT_RENDER_DIR") {
            save_png(
                Path::new(&directory),
                "partition-editor",
                DESIGN,
                allocation,
            );
        }
        let image = render_rgba(DESIGN, allocation);
        let scale = Scale::new(DESIGN, WIDTH);
        let divider_x = scale.divider_x(allocation);
        let pixel_at = |x: f32, y: f32| {
            let index = (y as usize * WIDTH as usize + x as usize) * 4;
            [image[index], image[index + 1], image[index + 2]]
        };
        let pixel = |x: f32| pixel_at(x, BAR_Y);
        let host_used = pixel(scale.used_x() / 2.0);
        let free = pixel(divider_x - 20.0);
        let crownos = pixel(divider_x + 20.0);
        assert_ne!(free, crownos);
        assert_ne!(host_used, crownos);
        assert!(
            crownos[0] > crownos[2] + 100,
            "CrownOS is the accent: {crownos:?}"
        );
        assert_eq!(free, [0x1a, 0x1a, 0x1a]);
        let outside_rounded_end = pixel_at(WIDTH - 1.0, BAR_TOP + 1.0);
        assert_eq!(
            outside_rounded_end,
            BACKGROUND.into_rgba8()[..3],
            "the installer slice stays inside the bar's rounded end"
        );

        let unborrowed = render_rgba(
            ResizeBounds {
                borrowed: 0,
                ..DESIGN
            },
            allocation,
        );
        let installer_row = |image: &[u8]| {
            let row = BAR_Y as usize * WIDTH as usize * 4;
            let end = row + WIDTH as usize * 4;
            image[end - MIN_INSTALLER_WIDTH as usize * 4..end].to_vec()
        };
        assert_ne!(installer_row(&image), installer_row(&unborrowed));
    }

    #[test]
    fn a_new_allocation_eases_the_handle_over_a_few_frames() {
        let start = Instant::now();
        let mut state = EditorState::default();
        let redraw = |editor: &Editor, state: &mut EditorState, now| {
            editor
                .update(
                    state,
                    &Event::Window(window::Event::RedrawRequested(now)),
                    CANVAS,
                    Cursor::Unavailable,
                )
                .map(|action| action.into_inner().1)
        };
        assert!(redraw(&editor(100 * GIB), &mut state, start).is_none());
        assert_eq!(
            redraw(&editor(150 * GIB), &mut state, start),
            Some(window::RedrawRequest::NextFrame)
        );
        assert!(
            redraw(
                &editor(150 * GIB),
                &mut state,
                start + Duration::from_secs(1)
            )
            .is_none()
        );
    }
}
