//! The masonry widget: input handling, animation and accessibility.

use crownuikit::animation::{Clock, Spring};
use xilem::masonry::accesskit::{Action, Node, Role};
use xilem::masonry::core::keyboard::{Key, NamedKey};
use xilem::masonry::core::{
    AccessCtx, AccessEvent, BoxConstraints, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, PaintCtx,
    PointerButton, PointerButtonEvent, PointerEvent, PointerScrollEvent, PointerUpdate,
    PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, ScrollDelta, TextEvent, Update, UpdateCtx,
    Widget, WidgetMut,
};
use xilem::masonry::kurbo::{Point, Size};
use xilem::masonry::vello::Scene;

use super::geometry::ResizeBounds;
use super::paint::{self, HEIGHT, Look};
use crate::util::bytes::{GIB, format_bytes};

const PAGE_STEPS: i64 = 10;
const SHIFT_STEPS: i64 = 10;
const PIXELS_PER_SCROLL_STEP: f64 = 24.0;

pub struct PartitionEditor {
    bounds: ResizeBounds,
    allocation: u64,
    divider: Spring,
    emphasis: Spring,
    clock: Clock,
    grab_offset: f64,
    dragging: bool,
    handle_hovered: bool,
    scroll_residue: f64,
}

impl PartitionEditor {
    pub fn new(bounds: ResizeBounds, allocation: u64) -> Self {
        let allocation = bounds.snap(allocation);
        Self {
            bounds,
            allocation,
            divider: Spring::new(bounds.divider_fraction(allocation) as f32),
            emphasis: Spring::new(0.0),
            clock: Clock::new(),
            grab_offset: 0.0,
            dragging: false,
            handle_hovered: false,
            scroll_residue: 0.0,
        }
    }

    pub fn set_bounds(this: &mut WidgetMut<'_, Self>, bounds: ResizeBounds) {
        this.widget.bounds = bounds;
        let allocation = this.widget.allocation;
        Self::set_allocation(this, allocation);
        this.ctx.request_paint_only();
    }

    pub fn set_allocation(this: &mut WidgetMut<'_, Self>, allocation: u64) {
        let allocation = this.widget.bounds.snap(allocation);
        this.widget.allocation = allocation;
        if this.widget.retarget() {
            this.ctx.request_anim_frame();
        }
    }

    /// Points the divider spring at the current allocation; true when it has to move.
    fn retarget(&mut self) -> bool {
        let target = self.bounds.divider_fraction(self.allocation) as f32;
        let moved = (self.divider.target - target).abs() > f32::EPSILON;
        if moved {
            self.divider.set_target(target);
            self.clock.reset();
        }
        moved
    }

    fn commit(&mut self, ctx: &mut EventCtx<'_>, allocation: u64) {
        if allocation == self.allocation {
            return;
        }
        self.allocation = allocation;
        if self.retarget() {
            ctx.request_anim_frame();
        }
        ctx.submit_action::<u64>(allocation);
    }

    fn set_handle_state(&mut self, ctx: &mut EventCtx<'_>, dragging: bool, hovered: bool) {
        if (self.dragging, self.handle_hovered) == (dragging, hovered) {
            return;
        }
        (self.dragging, self.handle_hovered) = (dragging, hovered);
        self.emphasis
            .set_target(if dragging || hovered { 1.0 } else { 0.0 });
        self.clock.reset();
        ctx.request_anim_frame();
    }

    fn divider_x(&self, size: Size) -> f64 {
        paint::track(size).x(self.bounds.divider_fraction(self.allocation))
    }

    fn allocation_under(&self, size: Size, x: f64) -> u64 {
        let track = paint::track(size);
        self.bounds
            .allocation_at(track.fraction(x - self.grab_offset))
    }

    /// Positive scrolls give CrownOS more room.
    fn scroll_steps(&mut self, delta: &ScrollDelta) -> i64 {
        let dominant = |x: f64, y: f64| if x.abs() > y.abs() { -x } else { y };
        self.scroll_residue += match delta {
            ScrollDelta::LineDelta(x, y) => dominant(f64::from(*x), f64::from(*y)),
            ScrollDelta::PageDelta(x, y) => {
                dominant(f64::from(*x), f64::from(*y)) * PAGE_STEPS as f64
            }
            ScrollDelta::PixelDelta(position) => {
                dominant(position.x, position.y) / PIXELS_PER_SCROLL_STEP
            }
        };
        let whole = self.scroll_residue.trunc();
        self.scroll_residue -= whole;
        whole as i64
    }

    fn key_target(&self, key: &Key, shift: bool) -> Option<u64> {
        let stride = if shift { SHIFT_STEPS } else { 1 };
        let steps = match key {
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => stride,
            Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => -stride,
            Key::Named(NamedKey::PageUp) => PAGE_STEPS,
            Key::Named(NamedKey::PageDown) => -PAGE_STEPS,
            Key::Named(NamedKey::Home) => return Some(self.bounds.max),
            Key::Named(NamedKey::End) => return Some(self.bounds.min),
            _ => return None,
        };
        Some(self.bounds.stepped(self.allocation, steps))
    }
}

impl Widget for PartitionEditor {
    type Action = u64;

    fn accepts_focus(&self) -> bool {
        true
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        if ctx.is_disabled() {
            return;
        }
        let size = ctx.size();
        match event {
            PointerEvent::Down(PointerButtonEvent {
                button: Some(PointerButton::Primary),
                state,
                ..
            }) => {
                ctx.request_focus();
                ctx.capture_pointer();
                let x = ctx.local_position(state.position).x;
                let divider_x = self.divider_x(size);
                self.grab_offset = if paint::over_handle(x, divider_x) {
                    x - divider_x
                } else {
                    0.0
                };
                self.set_handle_state(ctx, true, true);
                let allocation = self.allocation_under(size, x);
                self.commit(ctx, allocation);
            }
            PointerEvent::Move(PointerUpdate { current, .. }) => {
                let x = ctx.local_position(current.position).x;
                if self.dragging {
                    let allocation = self.allocation_under(size, x);
                    self.commit(ctx, allocation);
                } else {
                    let hovered = paint::over_handle(x, self.divider_x(size));
                    self.set_handle_state(ctx, false, hovered);
                }
            }
            PointerEvent::Up(PointerButtonEvent {
                button: Some(PointerButton::Primary),
                ..
            }) => {
                if ctx.is_active() {
                    ctx.release_pointer();
                }
                self.grab_offset = 0.0;
                let hovered = self.handle_hovered;
                self.set_handle_state(ctx, false, hovered);
            }
            PointerEvent::Scroll(PointerScrollEvent { delta, .. }) => {
                let steps = self.scroll_steps(delta);
                if steps != 0 {
                    let allocation = self.bounds.stepped(self.allocation, steps);
                    self.commit(ctx, allocation);
                }
            }
            _ => {}
        }
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        if ctx.is_disabled() || !ctx.is_focus_target() {
            return;
        }
        let TextEvent::Keyboard(key_event) = event else {
            return;
        };
        if key_event.state.is_up() {
            return;
        }
        if let Some(allocation) = self.key_target(&key_event.key, key_event.modifiers.shift()) {
            self.commit(ctx, allocation);
        }
    }

    fn on_access_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &AccessEvent,
    ) {
        let steps = match event.action {
            Action::Increment => 1,
            Action::Decrement => -1,
            _ => return,
        };
        let allocation = self.bounds.stepped(self.allocation, steps);
        self.commit(ctx, allocation);
    }

    fn on_anim_frame(
        &mut self,
        ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        _interval: u64,
    ) {
        let dt = self.clock.tick();
        self.divider.step(dt);
        self.emphasis.step(dt);
        ctx.request_paint_only();
        if self.divider.at_rest() && self.emphasis.at_rest() {
            self.divider.snap_to_target();
            self.emphasis.snap_to_target();
            self.clock.reset();
        } else {
            ctx.request_anim_frame();
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::HoveredChanged(false) if !self.dragging => {
                self.handle_hovered = false;
                self.emphasis.set_target(0.0);
                self.clock.reset();
                ctx.request_anim_frame();
            }
            Update::FocusChanged(_) | Update::HoveredChanged(_) | Update::ActiveChanged(_) => {
                ctx.request_render();
            }
            _ => {}
        }
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn layout(
        &mut self,
        _ctx: &mut LayoutCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        bc: &BoxConstraints,
    ) -> Size {
        Size::new(paint::width_for(bc.max().width), HEIGHT)
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, scene: &mut Scene) {
        let look = Look {
            divider: f64::from(self.divider.position).clamp(0.0, 1.0),
            emphasis: f64::from(self.emphasis.position).clamp(0.0, 1.0),
            focused: ctx.is_focus_target(),
        };
        paint::paint(scene, ctx.size(), &self.bounds, look);
    }

    fn get_cursor(&self, ctx: &QueryCtx<'_>, pos: Point) -> CursorIcon {
        if self.dragging || paint::over_handle(pos.x, self.divider_x(ctx.size())) {
            CursorIcon::EwResize
        } else {
            CursorIcon::Pointer
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Slider
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        let gib = |bytes: u64| bytes as f64 / GIB as f64;
        node.set_label("Space for CrownOS");
        node.set_value(format!("{} for CrownOS", format_bytes(self.allocation)));
        node.set_numeric_value(gib(self.allocation));
        node.set_min_numeric_value(gib(self.bounds.min));
        node.set_max_numeric_value(gib(self.bounds.max));
        node.set_numeric_value_step(gib(self.bounds.step));
        node.add_action(Action::Increment);
        node.add_action(Action::Decrement);
        node.add_action(Action::Focus);
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

#[cfg(test)]
mod tests {
    use masonry_testing::{TestHarness, TestHarnessParams};
    use xilem::masonry::core::{DefaultProperties, NewWidget};

    use super::*;
    use crate::ui::widgets::partition_editor::paint::{BAR_HEIGHT, BAR_TOP};

    const WIDTH: f64 = 640.0;
    const BAR_Y: f64 = BAR_TOP + BAR_HEIGHT / 2.0;
    const BOUNDS: ResizeBounds = ResizeBounds {
        total: 500 * GIB,
        used: 180 * GIB,
        min: 26 * GIB,
        max: 280 * GIB,
        borrowed: 2 * GIB,
        step: GIB,
    };

    fn harness(allocation: u64) -> TestHarness<PartitionEditor> {
        let mut params = TestHarnessParams::default();
        params.window_size = Size::new(WIDTH, HEIGHT);
        TestHarness::create_with(
            DefaultProperties::new(),
            NewWidget::new(PartitionEditor::new(BOUNDS, allocation)),
            params,
        )
    }

    fn x_for(allocation: u64) -> f64 {
        paint::track(Size::new(WIDTH, HEIGHT)).x(BOUNDS.divider_fraction(allocation))
    }

    fn last_reported(harness: &mut TestHarness<PartitionEditor>) -> Option<u64> {
        std::iter::from_fn(|| harness.pop_action::<u64>())
            .last()
            .map(|(allocation, _)| allocation)
    }

    fn press_at(harness: &mut TestHarness<PartitionEditor>, x: f64) {
        harness.mouse_move(Point::new(x, BAR_Y));
        harness.mouse_button_press(PointerButton::Primary);
    }

    #[test]
    fn grabbing_the_handle_off_centre_does_not_make_it_jump() {
        let mut harness = harness(100 * GIB);
        press_at(&mut harness, x_for(100 * GIB) + 4.0);
        assert_eq!(last_reported(&mut harness), None);

        harness.mouse_move(Point::new(x_for(150 * GIB) + 4.0, BAR_Y));
        assert_eq!(last_reported(&mut harness), Some(150 * GIB));
        harness.mouse_button_release(PointerButton::Primary);
    }

    #[test]
    fn clicking_the_bar_jumps_the_divider_there() {
        let mut harness = harness(100 * GIB);
        press_at(&mut harness, x_for(200 * GIB));
        assert_eq!(last_reported(&mut harness), Some(200 * GIB));
    }

    #[test]
    fn the_divider_cannot_be_dragged_past_its_limits() {
        let mut harness = harness(100 * GIB);
        press_at(&mut harness, x_for(100 * GIB));
        harness.mouse_move(Point::new(0.0, BAR_Y));
        assert_eq!(last_reported(&mut harness), Some(BOUNDS.max));
        harness.mouse_move(Point::new(WIDTH, BAR_Y));
        assert_eq!(last_reported(&mut harness), Some(BOUNDS.min));
    }

    #[test]
    fn keys_move_the_divider_the_way_they_point() {
        let editor = PartitionEditor::new(BOUNDS, 100 * GIB);
        let named = |key| Key::Named(key);
        assert_eq!(
            editor.key_target(&named(NamedKey::ArrowLeft), false),
            Some(101 * GIB)
        );
        assert_eq!(
            editor.key_target(&named(NamedKey::ArrowRight), false),
            Some(99 * GIB)
        );
        assert_eq!(
            editor.key_target(&named(NamedKey::ArrowLeft), true),
            Some(110 * GIB)
        );
        assert_eq!(
            editor.key_target(&named(NamedKey::PageDown), false),
            Some(90 * GIB)
        );
        assert_eq!(
            editor.key_target(&named(NamedKey::Home), false),
            Some(BOUNDS.max)
        );
        assert_eq!(
            editor.key_target(&named(NamedKey::End), false),
            Some(BOUNDS.min)
        );
        assert_eq!(editor.key_target(&Key::Character("a".into()), false), None);
    }

    #[test]
    fn the_two_sides_of_the_divider_are_painted_differently() {
        let mut harness = harness(100 * GIB);
        let image = harness.render();
        if let Some(directory) = std::env::var_os("MIGRATION_ASSISTANT_RENDER_DIR") {
            let path = std::path::Path::new(&directory).join("partition_editor.png");
            image.save(path).expect("render saved");
        }
        let pixel = |x: f64| image.get_pixel(x as u32, BAR_Y as u32).0;
        let host_used = pixel(x_for(BOUNDS.total) + 6.0);
        let crownos = pixel((x_for(100 * GIB) + x_for(BOUNDS.borrowed)) / 2.0);
        let installer = pixel(x_for(1) - 3.0);
        assert_ne!(host_used, crownos);
        assert_ne!(crownos, installer);
    }
}
