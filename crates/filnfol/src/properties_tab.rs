//! The Properties tab: what the selected drive, folder or file is, and how much space it takes.

use std::io;
use std::sync::Arc;

use filnfol_core::details::{self, ItemDetails};
use filnfol_core::drives::{self, DriveDetails};
use filnfol_core::folder_size::FolderTotals;
use filnfol_core::format;
use gpui_kit::base::Progress;
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Div, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, RenderImage,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, fill, img, px,
    size,
};

use crate::errors;
use crate::folder_count::FolderCount;
use crate::icons;
use crate::look::{self, Look};
use crate::selection::Selection;
use crate::strings::{self, copied, properties as text};
use crate::windows_icon;

/// Width and height of the Windows icon.
const ICON_SIZE: Pixels = px(48.);

/// Height of a line with a name and a value.
const LINE_HEIGHT: Pixels = px(24.);

/// A name and its value, which is `None` while it is not known.
type Row = (&'static str, Option<String>);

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
    /// The drive a folder or file is on, with its letter.
    drive: Option<(char, DriveDetails)>,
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
            drive: None,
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
        self.read_drive(cx);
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

    /// Reads the space of the drive a folder or file is on. Until then, what was known is shown.
    fn read_drive(&mut self, cx: &mut Context<Self>) {
        let letter = self.selection.item_path().and_then(drives::letter_of);
        self.drive.take_if(|(known, _)| Some(*known) != letter);
        let Some(letter) = letter else {
            return;
        };
        let generation = self.generation;
        let drive = cx.background_spawn(async move { drives::details(letter) });
        cx.spawn(async move |this, cx| {
            let drive = drive.await.ok();
            this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.drive = drive.map(|drive| (letter, drive));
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

    /// Everything the tab tells about the selection, for copying. What is not known is left out.
    pub fn copied_rows(&self, cx: &App) -> Vec<(&'static str, String)> {
        let kind = Some(self.kind().to_string()).filter(|kind| !kind.is_empty());
        let mut rows = vec![
            (copied::NAME, Some(self.name.to_string())),
            (copied::PATH, Some(self.selection.path().to_string_lossy().into_owned())),
            (copied::TYPE, kind),
        ];
        if self.selection.item_path().is_none() {
            rows.extend(self.drive_space_rows());
            rows.extend(self.cluster_rows());
        } else {
            let is_counting = self.is_counting(cx);
            rows.extend(self.space_rows(cx).into_iter().map(|(name, value)| {
                (
                    name,
                    value.map(|value| if is_counting { strings::not_final(&value) } else { value }),
                )
            }));
            rows.extend(self.short_name_row());
        }
        rows.into_iter().filter_map(|(name, value)| Some((name, value?))).collect()
    }

    /// What the figures of the selected folder do not include, one line per reason.
    pub fn left_out(&self, cx: &App) -> Vec<String> {
        self.totals(cx).map(left_out).unwrap_or_default()
    }

    /// The drive, if one is selected and it has been read.
    fn drive_details(&self) -> Option<&DriveDetails> {
        match &self.details {
            Details::Drive(drive) => Some(drive),
            _ => None,
        }
    }

    /// The folder or file, if one is selected and it has been read.
    fn item_details(&self) -> Option<&ItemDetails> {
        match &self.details {
            Details::Item(item) => Some(item),
            _ => None,
        }
    }

    /// The totals of the selected folder so far, if it was or is being counted.
    fn totals(&self, cx: &App) -> Option<FolderTotals> {
        self.count.as_ref().map(|count| count.read(cx).totals())
    }

    /// Whether the totals can still change.
    fn is_counting(&self, cx: &App) -> bool {
        self.count.as_ref().is_some_and(|count| !count.read(cx).is_finished())
    }

    /// The space of a drive.
    fn drive_space_rows(&self) -> [Row; 3] {
        let drive = self.drive_details();
        let size = |value: fn(&DriveDetails) -> u64| drive.map(|drive| format::size(value(drive)));
        [
            (text::CAPACITY, size(DriveDetails::total_bytes)),
            (text::USED_SPACE, size(DriveDetails::used_bytes)),
            (text::FREE_SPACE, size(DriveDetails::free_bytes)),
        ]
    }

    /// The cluster figures of a drive.
    fn cluster_rows(&self) -> [Row; 5] {
        let drive = self.drive_details();
        let number =
            |value: fn(&DriveDetails) -> u64| drive.map(|drive| format::number(value(drive)));
        [
            (text::SECTORS_PER_CLUSTER, number(|drive| drive.sectors_per_cluster.into())),
            (text::BYTES_PER_SECTOR, number(|drive| drive.bytes_per_sector.into())),
            (text::BYTES_PER_CLUSTER, number(DriveDetails::bytes_per_cluster)),
            (text::TOTAL_CLUSTERS, number(|drive| drive.total_clusters)),
            (text::FREE_CLUSTERS, number(|drive| drive.free_clusters)),
        ]
    }

    /// The space a folder or file takes on disk, as far as it is known.
    fn size_on_disk(&self, cx: &App) -> Option<u64> {
        if self.selection.is_folder() {
            self.totals(cx).map(|totals| totals.size_on_disk)
        } else {
            self.item_details()?.size_on_disk
        }
    }

    /// The figures of a folder or file.
    fn space_rows(&self, cx: &App) -> Vec<Row> {
        let totals = self.totals(cx);
        let size = if self.selection.is_folder() {
            totals.map(|totals| totals.size)
        } else {
            self.item_details().and_then(|item| item.size)
        };
        let size_on_disk = self.size_on_disk(cx);
        let mut rows = vec![
            (text::SIZE, size.map(format::size)),
            (text::SIZE_ON_DISK, size_on_disk.map(format::size)),
            (text::SHARE_OF_DRIVE, self.share(size_on_disk)),
        ];
        if self.selection.is_folder() {
            let contents =
                totals.map(|totals| strings::files_and_folders(totals.files, totals.folders));
            rows.push((text::CONTAINS, contents));
        }
        rows
    }

    /// The MS-DOS name. Many drives store none, so the row is there only when it says something.
    fn short_name_row(&self) -> Option<Row> {
        let name = self.item_details()?.short_name.clone()?;
        Some((text::SHORT_NAME, Some(name)))
    }

    /// What a folder or file of this size takes of its drive.
    fn share(&self, size: Option<u64>) -> Option<String> {
        let (_, drive) = self.drive.as_ref()?;
        let (used, total) = (drive.used_bytes(), drive.total_bytes());
        let size = size?.min(used);
        Some(strings::share(format::percent(size, total), format::percent(size, used)))
    }

    /// The figures of a drive.
    fn render_drive(&self, look: Look) -> AnyElement {
        let drive = self.drive_details();
        let (used, total) = drive.map_or((0, 0), |drive| (drive.used_bytes(), drive.total_bytes()));
        let used_part = part(used, total);

        v_flex()
            .gap_2()
            .child(space_bar(
                text::USED_SPACE,
                used_part,
                vec![(used_part, look.bar)],
                drive.map_or_else(Vec::new, |_| {
                    vec![(look.bar, text::USED_SPACE.into()), (look.well, text::FREE_SPACE.into())]
                }),
                look,
            ))
            .child(values(look, self.drive_space_rows()))
            .child(values(look, self.cluster_rows()))
            .into_any_element()
    }

    /// The space of the whole drive, with what the folder or file takes of it.
    ///
    /// `size` is `None` while it is not known.
    fn render_share(&self, size: Option<u64>, look: Look) -> Div {
        let drive = self.drive.as_ref().map(|(_, drive)| drive);
        let (used, total) = drive.map_or((0, 0), |drive| (drive.used_bytes(), drive.total_bytes()));
        // Files with several hard links count each time, so a folder can seem larger than that.
        let size = drive.and(size).map(|size| size.min(used));
        let item_part = part(size.unwrap_or(0), total);
        let this = if self.selection.is_folder() { text::THIS_FOLDER } else { text::THIS_FILE };
        let mut legend: Vec<(Hsla, SharedString)> = Vec::new();
        if drive.is_some() {
            if size.is_some() {
                legend.push((look.bar, this.into()));
                legend.push((look.bar_rest, text::OTHER_FILES.into()));
            } else {
                legend.push((look.bar_rest, text::USED_SPACE.into()));
            }
            legend.push((look.well, text::FREE_SPACE.into()));
        }
        space_bar(
            text::SHARE_OF_DRIVE,
            item_part,
            vec![(part(used, total), look.bar_rest), (item_part, look.bar)],
            legend,
            look,
        )
    }

    /// The figures of a folder or file.
    fn render_item(&self, look: Look, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .gap_2()
            .child(self.render_share(self.size_on_disk(cx), look))
            .child(values(look, self.space_rows(cx).into_iter().chain(self.short_name_row())))
            .when(self.selection.is_folder() && self.count.is_none(), |this| {
                this.child(
                    h_flex().child(
                        look.button("calculate-size", text::CALCULATE_SIZE)
                            .on_click(cx.listener(|this, _, _, cx| this.start_count(cx))),
                    ),
                )
            })
            .when(self.is_counting(cx), |this| {
                this.child(div().text_color(look.dim).child(text::COUNTING))
            })
            .children(self.left_out(cx).into_iter().map(notice))
            .into_any_element()
    }
}

impl Render for PropertiesTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::new(window, cx);
        let body = match (&self.details, &self.selection) {
            (Details::Failed(reason), _) => notice(reason.clone()).into_any_element(),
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
fn values(look: Look, rows: impl IntoIterator<Item = Row>) -> Div {
    v_flex().line_height(LINE_HEIGHT).children(rows.into_iter().map(|(name, value)| {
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

/// How much `bytes` is of `total`, between 0 and 1.
fn part(bytes: u64, total: u64) -> f32 {
    (bytes as f64 / total.max(1) as f64).min(1.) as f32
}

/// A bar that stands for a whole drive, and a line below it that explains its colors.
///
/// `value` is what screen readers read. All `fills` start at the left, and later ones cover
/// earlier ones.
fn space_bar(
    label: &'static str,
    value: f32,
    fills: Vec<(f32, Hsla)>,
    legend: Vec<(Hsla, SharedString)>,
    look: Look,
) -> Div {
    let bar = canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            // Anything that takes space stays visible, however little it is.
            let smallest = look.line() * 2.;
            for (part, color) in fills.into_iter().filter(|(part, _)| *part > 0.) {
                let width = window.pixel_snap(bounds.size.width * part).max(smallest);
                let area = Bounds::new(bounds.origin, size(width, bounds.size.height));
                window.paint_quad(fill(area, color));
            }
        },
    );
    let legend = legend.into_iter().map(|(color, text)| {
        h_flex()
            .flex_none()
            .gap_1p5()
            .child(
                div()
                    .flex_none()
                    .size(px(10.))
                    .bg(color)
                    .border(look.line())
                    .border_color(look.dots),
            )
            .child(text)
    });
    v_flex()
        .gap_1()
        .child(
            Progress::new("space")
                .value(value * 100.)
                .accessibility_label(label)
                .h(px(20.))
                .p(px(3.))
                .bg(look.well)
                .rounded(look::RADIUS)
                .shadow(look.sunken())
                .child(bar.size_full()),
        )
        .child(h_flex().h(LINE_HEIGHT).line_height(LINE_HEIGHT).gap_5().children(legend))
}

/// A line about something that went wrong.
pub fn notice(text: impl Into<SharedString>) -> impl IntoElement {
    h_flex()
        .items_start()
        .gap_2()
        .child(img(icons::WARNING.clone()).flex_none().size_4().mt_0p5())
        .child(div().min_w_0().child(text.into()))
}

/// What `totals` do not include, one line per reason.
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
