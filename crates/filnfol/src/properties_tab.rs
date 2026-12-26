//! The Properties tab: what the selected drive, folder or file is, and how much space it takes.

use std::io;
use std::sync::Arc;

use filnfol_core::details::{self, ItemDetails};
use filnfol_core::drives::{self, DriveDetails};
use filnfol_core::folder_size::FolderTotals;
use filnfol_core::format;
use gpui_kit::base::Progress;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Div, Entity, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, RenderImage,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, fill, img,
    point, px, size,
};

use crate::errors;
use crate::folder_count::FolderCount;
use crate::look::{self, Look};
use crate::selection::Selection;
use crate::strings::{self, properties as text};
use crate::windows_icon;

/// Width and height of the Windows icon.
const ICON_SIZE: Pixels = px(48.);

/// Height of a line with a name and a value.
const LINE_HEIGHT: Pixels = px(24.);

/// Width of a block in the bar of used space, with the gap after it.
const BLOCK_WIDTH: Pixels = px(12.);

/// What has been read about the selection.
enum Details {
    /// Nothing yet.
    Pending,
    /// A drive.
    Drive(DriveDetails),
    /// A folder or file.
    Item(ItemDetails),
    /// It could not be read, for this reason.
    Failed(SharedString),
}

/// The Properties tab.
pub struct PropertiesTab {
    /// What is shown.
    selection: Selection,
    /// Its name.
    name: SharedString,
    /// What is known about it.
    details: Details,
    /// Its Windows icon.
    icon: Option<Arc<RenderImage>>,
    /// The count of the selected folder.
    count: Option<Entity<FolderCount>>,
    /// Number of the latest selection, to recognize late answers for an earlier one.
    generation: u64,
    /// Whether to show the Windows icon.
    show_icon: bool,
    /// Whether to count a folder as soon as it is selected.
    calculate_folder_sizes: bool,
}

impl PropertiesTab {
    /// An empty tab that waits for its first selection.
    pub fn new(show_icon: bool, calculate_folder_sizes: bool) -> Self {
        Self {
            selection: Selection::Drive('C'),
            name: SharedString::default(),
            details: Details::Pending,
            icon: None,
            count: None,
            generation: 0,
            show_icon,
            calculate_folder_sizes,
        }
    }

    /// Shows something else, or reads the same thing again.
    pub fn show(
        &mut self,
        selection: Selection,
        name: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.generation += 1;
        self.name = name;
        self.details = Details::Pending;
        // Dropping the old count stops it.
        self.count = None;
        if let Some(icon) = self.icon.take() {
            cx.drop_image(icon, Some(window));
        }
        self.selection = selection;
        self.read_details(cx);
        self.read_icon(window, cx);
        if self.calculate_folder_sizes {
            self.start_count(cx);
        }
        cx.notify();
    }

    /// Changes the name when a drive turns out to have a better one.
    pub fn set_name(&mut self, name: SharedString, cx: &mut Context<Self>) {
        self.name = name;
        cx.notify();
    }

    /// Shows or hides the Windows icon.
    pub fn set_show_icon(&mut self, show: bool, cx: &mut Context<Self>) {
        self.show_icon = show;
        cx.notify();
    }

    /// Turns counting on or off, also for the current selection.
    pub fn set_calculate_folder_sizes(&mut self, calculate: bool, cx: &mut Context<Self>) {
        self.calculate_folder_sizes = calculate;
        self.count = None;
        if calculate {
            self.start_count(cx);
        }
        cx.notify();
    }

    /// Counts the selected folder. Does nothing for a drive or file.
    fn start_count(&mut self, cx: &mut Context<Self>) {
        if self.selection.is_folder() {
            let folder = self.selection.path();
            let count = cx.new(|cx| FolderCount::new(folder, cx));
            cx.observe(&count, |_, _, cx| cx.notify()).detach();
            self.count = Some(count);
            cx.notify();
        }
    }

    /// Reads the details in the background.
    fn read_details(&mut self, cx: &mut Context<Self>) {
        let generation = self.generation;
        let selection = self.selection.clone();
        let details = cx.background_spawn(async move {
            match &selection {
                Selection::Drive(letter) => drives::details(*letter).map(Details::Drive),
                Selection::Item { path, .. } => details::details(path).map(Details::Item),
            }
        });
        cx.spawn(async move |this, cx| {
            let details: io::Result<Details> = details.await;
            this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.details =
                        details.unwrap_or_else(|error| Details::Failed(errors::message(&error)));
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Loads the Windows icon in the background, at the resolution of the screen.
    fn read_icon(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let generation = self.generation;
        let path = self.selection.path();
        let size = f32::from(ICON_SIZE * window.scale_factor()).round() as u32;
        let icon = cx.background_spawn(async move { windows_icon::load(&path, size) });
        cx.spawn(async move |this, cx| {
            // Without an icon the tab is still complete.
            let Some(icon) = icon.await else {
                return;
            };
            this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.icon = Some(icon);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The type of a folder or file, or the kind of a drive with its file system.
    fn kind(&self) -> SharedString {
        match &self.details {
            Details::Drive(drive) if drive.file_system.is_empty() => {
                strings::drive_kind(drive.kind).into()
            }
            Details::Drive(drive) => {
                format!("{}, {}", strings::drive_kind(drive.kind), drive.file_system).into()
            }
            Details::Item(item) => item.type_name.clone().into(),
            Details::Pending | Details::Failed(_) => SharedString::default(),
        }
    }

    /// Name, type and icon in their frame, which is the same on all tabs.
    pub fn render_header(&self, window: &Window, cx: &App) -> Div {
        Look::new(window, cx)
            .etched()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap_4()
            .h(px(72.))
            .px_4()
            .child(
                v_flex()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(18.))
                            .line_height(px(23.))
                            .font_weight(FontWeight::BOLD)
                            .child(self.name.clone()),
                    )
                    .child(div().h(px(18.)).line_height(px(18.)).truncate().child(self.kind())),
            )
            .when(self.show_icon, |this| {
                let slot = div().flex_none().size(ICON_SIZE);
                this.child(slot.children(self.icon.clone().map(|icon| img(icon).size_full())))
            })
    }

    /// The figures of a drive.
    fn render_drive(&self, look: Look) -> AnyElement {
        let drive = match &self.details {
            Details::Drive(drive) => Some(drive),
            _ => None,
        };
        let size = |value: fn(&DriveDetails) -> u64| drive.map(|drive| format::size(value(drive)));
        let number =
            |value: fn(&DriveDetails) -> u64| drive.map(|drive| format::number(value(drive)));
        let used_percent = drive.map_or(0., |drive| {
            100. * drive.used_bytes() as f32 / drive.total_bytes().max(1) as f32
        });
        let free = drive.map(|drive| {
            let free = format::short_size(drive.free_bytes());
            strings::free_of_total(&free, &format::short_size(drive.total_bytes()))
        });

        v_flex()
            .gap_2()
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        Progress::new("used-space")
                            .value(used_percent)
                            .accessibility_label(text::USED_SPACE)
                            .h(px(20.))
                            .p(px(3.))
                            .bg(look.well)
                            .rounded(look::RADIUS)
                            .shadow(look.sunken())
                            .child(blocks(used_percent / 100., look)),
                    )
                    .child(div().h(LINE_HEIGHT).line_height(LINE_HEIGHT).children(free)),
            )
            .child(values(
                look,
                [
                    (text::CAPACITY, size(DriveDetails::total_bytes)),
                    (text::USED_SPACE, size(DriveDetails::used_bytes)),
                    (text::FREE_SPACE, size(DriveDetails::free_bytes)),
                ],
            ))
            .child(values(
                look,
                [
                    (text::SECTORS_PER_CLUSTER, number(|drive| drive.sectors_per_cluster.into())),
                    (text::BYTES_PER_SECTOR, number(|drive| drive.bytes_per_sector.into())),
                    (text::BYTES_PER_CLUSTER, number(DriveDetails::bytes_per_cluster)),
                    (text::TOTAL_CLUSTERS, number(|drive| drive.total_clusters)),
                    (text::FREE_CLUSTERS, number(|drive| drive.free_clusters)),
                ],
            ))
            .into_any_element()
    }

    /// The figures of a folder or file.
    fn render_item(&self, look: Look, cx: &mut Context<Self>) -> AnyElement {
        let item = match &self.details {
            Details::Item(item) => Some(item),
            _ => None,
        };
        let short_name = item
            .map(|item| item.short_name.clone().unwrap_or_else(|| text::NO_SHORT_NAME.to_owned()));
        if !self.selection.is_folder() {
            let size = |bytes: Option<u64>| bytes.map(format::size);
            return values(
                look,
                [
                    (text::SIZE, item.and_then(|item| size(item.size))),
                    (text::SIZE_ON_DISK, item.and_then(|item| size(item.size_on_disk))),
                    (text::SHORT_NAME, short_name),
                ],
            )
            .into_any_element();
        }

        let count = self.count.as_ref().map(|count| count.read(cx));
        let totals = count.map(FolderCount::totals);
        let is_counting = count.is_some_and(|count| !count.is_finished());
        let left_out = totals.map(left_out).unwrap_or_default();
        v_flex()
            .gap_3()
            .child(values(
                look,
                [
                    (text::SIZE, totals.map(|totals| format::size(totals.size))),
                    (text::SIZE_ON_DISK, totals.map(|totals| format::size(totals.size_on_disk))),
                    (
                        text::CONTAINS,
                        totals
                            .map(|totals| strings::files_and_folders(totals.files, totals.folders)),
                    ),
                    (text::SHORT_NAME, short_name),
                ],
            ))
            .when(self.count.is_none(), |this| {
                this.child(
                    h_flex().child(
                        look.button("calculate-size", text::CALCULATE_SIZE)
                            .on_click(cx.listener(|this, _, _, cx| this.start_count(cx))),
                    ),
                )
            })
            .when(is_counting, |this| this.child(div().text_color(look.dim).child(text::COUNTING)))
            .children(left_out.into_iter().map(|line| notice(line, cx)))
            .into_any_element()
    }
}

impl Render for PropertiesTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::new(window, cx);
        let body = match (&self.details, &self.selection) {
            (Details::Failed(reason), _) => notice(reason.clone(), cx).into_any_element(),
            (_, Selection::Drive(_)) => self.render_drive(look),
            (_, Selection::Item { .. }) => self.render_item(look, cx),
        };
        div()
            .id("properties")
            .size_full()
            .overflow_y_scroll()
            .child(div().py_3().px_4().child(body))
    }
}

/// A list of names and values. The values can be selected and copied.
fn values<const N: usize>(look: Look, rows: [(&'static str, Option<String>); N]) -> Div {
    v_flex().line_height(LINE_HEIGHT).children(rows.map(|(name, value)| {
        h_flex()
            .items_start()
            .min_h(LINE_HEIGHT)
            .child(div().flex_none().w(px(136.)).text_color(look.dim).child(name))
            .child(
                div().flex_1().min_w_0().child(
                    Label::new(value.unwrap_or_default())
                        .id(name)
                        .line_height(LINE_HEIGHT)
                        .selectable(true),
                ),
            )
    }))
}

/// The blocks that fill `part` of a bar, which is between 0 and 1. All blocks are whole.
fn blocks(part: f32, look: Look) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let gap = px(2.);
            let count = ((bounds.size.width + gap) / BLOCK_WIDTH).round().max(1.);
            let width = (bounds.size.width + gap) / count;
            for ix in 0..(count * part).round() as usize {
                let left = window.pixel_snap(bounds.left() + width * ix as f32);
                let right = window.pixel_snap(bounds.left() + width * (ix + 1) as f32) - gap;
                let block =
                    Bounds::new(point(left, bounds.top()), size(right - left, bounds.size.height));
                window.paint_quad(fill(block, look.bar));
            }
        },
    )
    .size_full()
}

/// A line about something that went wrong.
pub fn notice(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    h_flex()
        .items_start()
        .gap_2()
        .child(
            Icon::new(IconName::TriangleAlert)
                .small()
                .flex_none()
                .mt_0p5()
                .text_color(cx.theme().warning),
        )
        .child(div().min_w_0().child(text.into()))
}

/// What the totals do not include, one line per reason.
fn left_out(totals: FolderTotals) -> Vec<String> {
    let mut lines = Vec::new();
    if totals.unreadable_folders > 0 {
        lines.push(strings::unreadable_folders(totals.unreadable_folders));
    }
    if totals.online_only_folders > 0 {
        lines.push(strings::online_only_folders(totals.online_only_folders));
    }
    lines
}

#[cfg(test)]
#[path = "tests/properties_tab_tests.rs"]
mod tests;
