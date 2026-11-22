//! Mounts the app's window view in a headless harness, renders it, and dumps its layout.

use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result};
use crownuikit::config::Theme;
use crownuikit::layouts::wizard::wizard;
use crownuikit::util::inter_font;
use masonry_testing::{TestHarness, TestHarnessParams, WrapperWidget};
use serde_json::{Value, json};
use xilem::masonry::core::{NewWidget, Property, Widget, WidgetRef};
use xilem::masonry::kurbo::Size;
use xilem::masonry::parley::fontique::GenericFamily;
use xilem::masonry::properties::{
    Background, BorderColor, BorderWidth, ContentColor, CornerRadius, Padding,
};
use xilem::masonry::theme::default_property_set;
use xilem::masonry::widgets::{Label, SizedBox, TextArea};
use xilem::{Color, WindowView, Xilem};

use crate::APP_NAME;
use crate::lines::LineBreaker;
use crate::ui::state::{AppState, Screen};
use crate::ui::{footer, screens};

/// What winit opens when the app asks only for a minimum size.
pub const WINDOW: Size = Size::new(800.0, 600.0);
const SETTLE_MS: u64 = 2_000;
/// `xilem::window`'s default base colour; the app does not ask for a transparent window.
const WINDOW_BASE: Color = Color::BLACK;

fn window(state: &mut AppState) -> impl Iterator<Item = WindowView<AppState>> + use<> {
    let frame = wizard(
        Screen::STEPS,
        state.screen.rail_index(),
        screens::body(state),
        footer::footer(state),
    );
    std::iter::once(xilem::window(state.window_id, APP_NAME, frame))
}

pub fn capture(state: AppState, output: &Path, stem: &str) -> Result<()> {
    let facts = facts(&state);
    let (_driver, windows) = Xilem::new(state, window).into_driver_and_windows(|_| Ok(()));
    let root = windows
        .into_iter()
        .next()
        .context("the app built no window")?
        .root_widget;

    let mut params = TestHarnessParams::default();
    params.window_size = WINDOW;
    params.background_color = WINDOW_BASE;
    let mut harness = TestHarness::create_with(
        default_property_set(),
        NewWidget::new(WrapperWidget::new(NewWidget::new(SizedBox::empty()))),
        params,
    );
    harness.edit_root_widget(|mut wrapper| {
        let (fonts, _) = wrapper.ctx.text_contexts();
        let inter: Vec<_> = fonts
            .collection
            .register_fonts(inter_font(), None)
            .into_iter()
            .map(|(family, _)| family)
            .collect();
        fonts
            .collection
            .set_fallbacks(*b"Latn", inter.iter().copied());
        fonts
            .collection
            .set_generic_families(GenericFamily::SystemUi, inter.iter().copied());
        WrapperWidget::set_child_pod(&mut wrapper, root.to_pod());
    });
    harness.animate_ms(SETTLE_MS);

    harness
        .render()
        .save(output.join(format!("{stem}.png")))
        .context("saving the render")?;
    let mut breaker = LineBreaker::new();
    let layout = describe(&harness, &mut breaker, harness.root_widget().as_dyn());
    fs::write(
        output.join(format!("{stem}.json")),
        serde_json::to_string_pretty(&json!({ "facts": facts, "layout": layout }))?,
    )?;
    Ok(())
}

/// What the layout cannot say: the numbers behind the custom-painted widgets.
fn facts(state: &AppState) -> Value {
    let machine = state.machine.as_ref().map(|machine| {
        json!({
            "total": machine.host.size,
            "used": machine.host_used(),
            "min": machine.min_allocation(),
            "max": machine.max_allocation(),
            "borrowed": machine.staging_bytes(),
            "disk": machine.disk.size,
            "regions": machine
                .disk_regions(state.allocation)
                .into_iter()
                .map(|(region, bytes)| json!([format!("{region:?}"), bytes]))
                .collect::<Vec<_>>(),
        })
    });
    json!({
        "screen": format!("{:?}", state.screen),
        "rail_index": state.screen.rail_index(),
        "allocation": state.allocation,
        "active_preset": state.active_preset().map(|preset| preset.label()),
        "progress": state.progress.fraction,
        "machine": machine,
    })
}

fn describe(
    harness: &TestHarness<WrapperWidget>,
    breaker: &mut LineBreaker,
    widget: WidgetRef<'_, dyn Widget>,
) -> Value {
    let access = harness.access_node(widget.id());
    let ctx = widget.ctx();
    let origin = ctx.window_origin();
    let size = ctx.size();
    let text = widget
        .downcast::<Label>()
        .map(|label| label.inner().text().to_string())
        .or_else(|| {
            widget
                .downcast::<TextArea<false>>()
                .map(|area| area.inner().text().to_string())
        })
        .or_else(|| {
            widget
                .downcast::<TextArea<true>>()
                .map(|area| area.inner().text().to_string())
        });
    let children: Vec<_> = widget
        .children()
        .into_iter()
        .map(|child| describe(harness, breaker, child))
        .collect();
    json!({
        "type": widget.short_type_name(),
        "x": origin.x, "y": origin.y, "w": size.width, "h": size.height,
        "baseline": ctx.baseline_offset(),
        "lines": text.as_deref().map(|text| breaker.lines(text, size.width)),
        "text": text,
        "color": own_prop::<ContentColor>(&widget).map(|prop| hex(prop.color)),
        "background": own_prop::<Background>(&widget).map(|prop| match prop {
            Background::Color(color) => hex(color),
            gradient => format!("{gradient:?}"),
        }),
        "a11y_label": access.as_ref().and_then(|node| node.label()),
        "disabled": access.as_ref().map(|node| node.is_disabled()),
        "border": own_prop::<BorderColor>(&widget).map(|prop| hex(prop.color)),
        "border_width": own_prop::<BorderWidth>(&widget).map(|prop| prop.width),
        "radius": own_prop::<CornerRadius>(&widget).map(|prop| prop.radius),
        "padding": own_prop::<Padding>(&widget)
            .map(|prop| [prop.top, prop.right, prop.bottom, prop.left]),
        "children": children,
    })
}

fn own_prop<P: Property + Clone>(widget: &WidgetRef<'_, dyn Widget>) -> Option<P> {
    widget
        .contains_prop::<P>()
        .then(|| widget.get_prop::<P>().clone())
}

fn hex(color: Color) -> String {
    let rgba = color.to_rgba8();
    format!("{:02X}{:02X}{:02X}{:02X}", rgba.r, rgba.g, rgba.b, rgba.a)
}

pub fn write_palette(path: &Path, theme: &Theme) -> Result<()> {
    fs::write(path, format!("{theme:#?}")).context("writing the palette")
}
