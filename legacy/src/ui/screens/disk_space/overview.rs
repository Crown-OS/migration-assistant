//! The whole drive at a glance, so the user sees where the change happens among everything
//! else on it.

use std::borrow::Cow;

use crownuikit::config::theme;
use crownuikit::widgets::{Segment, segmented_bar};
use xilem::masonry::properties::types::AsUnit as _;
use xilem::style::Style as _;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row, label};
use xilem::{Color, WidgetView};

use super::legend;
use crate::app::{DiskRegion, Machine};
use crate::ui::state::AppState;
use crate::ui::style::{CAPTION_TEXT, OVERVIEW_BAR_HEIGHT, SPACE_LG, SPACE_SM};
use crate::util::bytes::format_bytes;

/// Regions smaller than this share of the disk are invisible in the bar, so they stay out
/// of the legend too.
const LEGEND_MIN_SHARE: f64 = 0.005;

pub fn view(
    machine: &Machine,
    allocation: u64,
    os_name: &str,
) -> impl WidgetView<AppState> + use<> {
    let theme = theme();
    let regions = machine.disk_regions(allocation);
    let segments: Vec<_> = regions
        .iter()
        .map(|(region, bytes)| Segment::new(*bytes as f64, color(*region)))
        .collect();

    let mut totals: Vec<(DiskRegion, u64)> = Vec::with_capacity(regions.len());
    for (region, bytes) in &regions {
        match totals.iter_mut().find(|(seen, _)| seen == region) {
            Some((_, total)) => *total += bytes,
            None => totals.push((*region, *bytes)),
        }
    }
    let visible = |bytes: u64| bytes as f64 >= machine.disk.size as f64 * LEGEND_MIN_SHARE;
    let entries: Vec<_> = totals
        .into_iter()
        .filter(|(_, bytes)| visible(*bytes))
        .map(|(region, bytes)| {
            legend::entry(name(region, os_name).into_owned(), color(region), bytes)
        })
        .collect();

    flex_col((
        label(format!(
            "Entire drive · {}",
            format_bytes(machine.disk.size)
        ))
        .text_size(CAPTION_TEXT)
        .color(theme.text.muted),
        segmented_bar(segments).height(OVERVIEW_BAR_HEIGHT),
        flex_row(entries)
            .gap(SPACE_LG.px())
            .cross_axis_alignment(CrossAxisAlignment::Center),
    ))
    .gap(SPACE_SM.px())
    .cross_axis_alignment(CrossAxisAlignment::Fill)
}

fn color(region: DiskRegion) -> Color {
    let theme = theme();
    match region {
        DiskRegion::Unallocated => theme.control.track,
        DiskRegion::Esp => theme.status.neutral,
        DiskRegion::OtherPartition => theme.text.disabled,
        DiskRegion::HostKeeps => theme.text.muted,
        DiskRegion::CrownOs => theme.accent.end,
        DiskRegion::Installer => theme.status.warning,
    }
}

fn name(region: DiskRegion, os_name: &str) -> Cow<'_, str> {
    Cow::Borrowed(match region {
        DiskRegion::Unallocated => "Free space",
        DiskRegion::Esp => "EFI partition",
        DiskRegion::OtherPartition => "Other partitions",
        DiskRegion::HostKeeps => return Cow::Borrowed(os_name),
        DiskRegion::CrownOs => "CrownOS",
        DiskRegion::Installer => "Installer (temporary)",
    })
}
