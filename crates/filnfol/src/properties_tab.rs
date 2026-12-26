//! The Properties tab: what the selected drive, folder or file is, and how much space it takes.

use std::io;
use std::sync::Arc;

use filnfol_core::details::{self, ItemDetails};
use filnfol_core::drives::{self, DriveDetails};
use filnfol_core::folder_size::FolderTotals;
use filnfol_core::format;
use filnfol_core::icons::{self, IconPixels};
use gpui_kit::component::button::Button;
use gpui_kit::component::description_list::DescriptionList;
use gpui_kit::component::label::Label;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, RenderImage, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, img, rems,
};

use crate::drive_picker::kind_name;
use crate::errors;
use crate::folder_count::FolderCount;
use crate::selection::Selection;

/// Width and height of the Windows icon, in rems.
const ICON_SIZE: f32 = 3.;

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

    /// The size of the selected file, once it is read.
    #[cfg(test)]
    pub fn size(&self) -> Option<u64> {
        match &self.details {
            Details::Item(item) => item.size,
            _ => None,
        }
    }

    /// The count of the selected folder, if there is one.
    #[cfg(test)]
    pub fn count(&self) -> Option<&Entity<FolderCount>> {
        self.count.as_ref()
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
        let size = window.rem_size() * ICON_SIZE * window.scale_factor();
        let size = f32::from(size).round() as u32;
        let pixels = cx.background_spawn(async move { icons::load(&path, size) });
        cx.spawn(async move |this, cx| {
            // Without an icon the tab is still complete.
            let Some(icon) = pixels.await.ok().and_then(render_image) else {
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
            Details::Drive(drive) if drive.file_system.is_empty() => kind_name(drive.kind).into(),
            Details::Drive(drive) => {
                format!("{}, {}", kind_name(drive.kind), drive.file_system).into()
            }
            Details::Item(item) => item.type_name.clone().into(),
            Details::Pending | Details::Failed(_) => SharedString::default(),
        }
    }

    /// Icon, name and type.
    fn render_header(&self, cx: &App) -> impl IntoElement {
        h_flex()
            .gap_3()
            .when(self.show_icon, |this| {
                let slot = div().flex_none().size(rems(ICON_SIZE));
                this.child(slot.children(self.icon.clone().map(|icon| img(icon).size_full())))
            })
            .child(
                v_flex()
                    .min_w_0()
                    .child(
                        Label::new(self.name.clone()).text_lg().font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        div()
                            .min_h_5()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.kind()),
                    ),
            )
    }

    /// The figures of a drive.
    fn render_drive(&self, cx: &App) -> AnyElement {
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
            format!("{free} free of {}", format::short_size(drive.total_bytes()))
        });

        v_flex()
            .gap_4()
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        Progress::new("used-space")
                            .value(used_percent)
                            .accessibility_label("Used space"),
                    )
                    .child(
                        div()
                            .min_h_5()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .children(free),
                    ),
            )
            .child(values([
                ("Capacity", size(DriveDetails::total_bytes)),
                ("Used space", size(DriveDetails::used_bytes)),
                ("Free space", size(DriveDetails::free_bytes)),
            ]))
            .child(values([
                ("Sectors per cluster", number(|drive| drive.sectors_per_cluster.into())),
                ("Bytes per sector", number(|drive| drive.bytes_per_sector.into())),
                ("Bytes per cluster", number(DriveDetails::bytes_per_cluster)),
                ("Total clusters", number(|drive| drive.total_clusters)),
                ("Free clusters", number(|drive| drive.free_clusters)),
            ]))
            .into_any_element()
    }

    /// The figures of a folder or file.
    fn render_item(&self, cx: &mut Context<Self>) -> AnyElement {
        let item = match &self.details {
            Details::Item(item) => Some(item),
            _ => None,
        };
        let short_name =
            item.map(|item| item.short_name.clone().unwrap_or_else(|| "None".to_owned()));
        if !self.selection.is_folder() {
            let size = |bytes: Option<u64>| bytes.map(format::size);
            return values([
                ("Size", item.and_then(|item| size(item.size))),
                ("Size on disk", item.and_then(|item| size(item.size_on_disk))),
                ("MS-DOS name", short_name),
            ])
            .into_any_element();
        }

        let count = self.count.as_ref().map(|count| count.read(cx));
        let totals = count.map(FolderCount::totals);
        let is_counting = count.is_some_and(|count| !count.is_finished());
        let left_out = totals.map(left_out).unwrap_or_default();
        v_flex()
            .gap_4()
            .child(values([
                ("Size", totals.map(|totals| format::size(totals.size))),
                ("Size on disk", totals.map(|totals| format::size(totals.size_on_disk))),
                ("Contains", totals.map(contains)),
                ("MS-DOS name", short_name),
            ]))
            .when(self.count.is_none(), |this| {
                this.child(
                    h_flex().child(
                        Button::new("calculate-size")
                            .outline()
                            .small()
                            .label("Calculate size")
                            .on_click(cx.listener(|this, _, _, cx| this.start_count(cx))),
                    ),
                )
            })
            .when(is_counting, |this| {
                this.child(
                    h_flex()
                        .gap_2()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(Spinner::new().small())
                        .child("Counting…"),
                )
            })
            .children(left_out.into_iter().map(|line| notice(line, cx)))
            .into_any_element()
    }
}

impl Render for PropertiesTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match (&self.details, &self.selection) {
            (Details::Failed(reason), _) => notice(reason.clone(), cx).into_any_element(),
            (_, Selection::Drive(_)) => self.render_drive(cx),
            (_, Selection::Item { .. }) => self.render_item(cx),
        };
        div()
            .id("properties")
            .size_full()
            .overflow_y_scroll()
            .child(v_flex().p_4().gap_4().child(self.render_header(cx)).child(body))
    }
}

/// A list of names and values. The values can be selected and copied.
fn values<const N: usize>(rows: [(&'static str, Option<String>); N]) -> DescriptionList {
    rows.into_iter().fold(
        DescriptionList::horizontal().bordered(false).columns(1).label_width(rems(9.)),
        |list, (name, value)| {
            let value = Label::new(value.unwrap_or_default()).id(name).selectable(true).text_sm();
            list.item(name, value.into_any_element(), 1)
        },
    )
}

/// A line about something that went wrong.
pub fn notice(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    h_flex()
        .items_start()
        .gap_2()
        .text_sm()
        .child(
            Icon::new(IconName::TriangleAlert)
                .small()
                .flex_none()
                .mt_0p5()
                .text_color(cx.theme().warning),
        )
        .child(div().min_w_0().child(text.into()))
}

/// Counted files and folders, such as `2,092 files, 114 folders`.
fn contains(totals: FolderTotals) -> String {
    format!("{}, {}", counted(totals.files, "file"), counted(totals.folders, "folder"))
}

/// A number with its noun, such as `1 file` or `2,092 files`.
fn counted(number: u64, noun: &str) -> String {
    let plural = if number == 1 { "" } else { "s" };
    format!("{} {noun}{plural}", format::number(number))
}

/// What the totals do not include, one line per reason.
fn left_out(totals: FolderTotals) -> Vec<String> {
    let mut lines = Vec::new();
    if totals.unreadable_folders > 0 {
        let folders = counted(totals.unreadable_folders, "folder");
        lines.push(format!("Not included: {folders} that could not be opened."));
    }
    if totals.online_only_folders > 0 {
        let folders = counted(totals.online_only_folders, "folder");
        lines.push(format!("Not included: the contents of {folders} available only online."));
    }
    lines
}

/// Turns icon pixels into an image for the window.
fn render_image(icon: IconPixels) -> Option<Arc<RenderImage>> {
    // The buffer type says RGBA, but the renderer expects the bytes in BGRA order.
    let buffer = image::RgbaImage::from_raw(icon.width, icon.height, icon.bgra)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers agree with their nouns.
    #[test]
    fn contains_uses_the_right_plural() {
        let totals = FolderTotals { files: 1, folders: 0, ..Default::default() };
        assert_eq!(contains(totals), "1 file, 0 folders");
    }

    /// Only what was left out is mentioned.
    #[test]
    fn left_out_lists_reasons() {
        assert!(left_out(FolderTotals::default()).is_empty());
        let totals =
            FolderTotals { unreadable_folders: 1, online_only_folders: 2, ..Default::default() };
        assert_eq!(
            left_out(totals),
            [
                "Not included: 1 folder that could not be opened.",
                "Not included: the contents of 2 folders available only online.",
            ]
        );
    }
}
