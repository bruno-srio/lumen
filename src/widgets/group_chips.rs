use crate::store::GroupMark;
use gettextrs::gettext;
use glib::subclass::prelude::*;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::{Cell, OnceCell, RefCell};

/// Gap between chips, in logical pixels.
const CHIP_SPACING: i32 = 4;
/// Gap between wrapped lines.
const LINE_SPACING: i32 = 4;
/// How many lines the card will grow before the rest move into the popover.
/// The count of chips on those lines follows the width, not a fixed quota.
const MAX_CHIP_LINES: usize = 2;
/// Natural width prefers about four chips. Wider cards still show more.
const NATURAL_LINE_CHIPS: usize = 4;
/// Long names ellipsize instead of stretching the card. The full name stays
/// on the tooltip and the accessible name.
const CHIP_MAX_CHARS: i32 = 14;
const POPOVER_MAX_CHARS: i32 = 28;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChipSlot {
    Chip(usize),
    Overflow,
}

/// Wrap `items` into at most `max_lines`. An item wider than the line occupies
/// that line alone and is reported at `line_width` so the label can ellipsize.
/// Returns `None` when the items need another line.
fn wrap_items(
    items: &[(ChipSlot, i32)],
    line_width: i32,
    spacing: i32,
    max_lines: usize,
) -> Option<Vec<Vec<(ChipSlot, i32)>>> {
    if items.is_empty() {
        return Some(Vec::new());
    }
    if max_lines == 0 || line_width <= 0 {
        return None;
    }
    let spacing = spacing.max(0);
    let mut lines: Vec<Vec<(ChipSlot, i32)>> = Vec::new();
    let mut current: Vec<(ChipSlot, i32)> = Vec::new();
    let mut used = 0i32;
    for &(slot, preferred) in items {
        let preferred = preferred.max(0);
        let fits_open_line = if current.is_empty() {
            true
        } else {
            preferred <= line_width
                && used.saturating_add(spacing).saturating_add(preferred) <= line_width
        };
        if !fits_open_line {
            // `lines` holds closed lines. Starting another one is one more than that.
            if lines.len() + 1 >= max_lines {
                return None;
            }
            lines.push(std::mem::take(&mut current));
            used = 0;
        }
        let placed = if current.is_empty() {
            preferred.min(line_width)
        } else {
            preferred
        };
        if !current.is_empty() {
            used = used.saturating_add(spacing);
        }
        used = used.saturating_add(placed);
        current.push((slot, placed));
    }
    if !current.is_empty() {
        lines.push(current);
    }
    Some(lines)
}

/// Chips that fit in `line_width` across `max_lines`, then a `+N more` slot
/// when the rest do not fit. Visible chips are always a prefix of `chip_widths`,
/// so the popover can show the suffix without dropping a name.
fn pack_chip_lines(
    chip_widths: &[i32],
    line_width: i32,
    spacing: i32,
    max_lines: usize,
    overflow_width: i32,
) -> Vec<Vec<(ChipSlot, i32)>> {
    if chip_widths.is_empty() || max_lines == 0 || line_width <= 0 {
        return Vec::new();
    }
    let chips: Vec<(ChipSlot, i32)> = chip_widths
        .iter()
        .copied()
        .enumerate()
        .map(|(index, width)| (ChipSlot::Chip(index), width))
        .collect();
    if let Some(lines) = wrap_items(&chips, line_width, spacing, max_lines) {
        return lines;
    }
    let mut best = Vec::new();
    for count in 0..chips.len() {
        let mut items = chips[..count].to_vec();
        items.push((ChipSlot::Overflow, overflow_width.max(0)));
        match wrap_items(&items, line_width, spacing, max_lines) {
            Some(lines) => best = lines,
            None => break,
        }
    }
    if best.is_empty() {
        return vec![vec![(ChipSlot::Overflow, line_width.max(1))]];
    }
    best
}

fn overflow_text(hidden: usize) -> String {
    gettext("+{count} more").replace("{count}", &hidden.to_string())
}

fn overflow_accessible(hidden: usize) -> String {
    if hidden == 1 {
        gettext("{count} more group").replace("{count}", "1")
    } else {
        gettext("{count} more groups").replace("{count}", &hidden.to_string())
    }
}

fn group_accessible_name(name: &str) -> String {
    gettext("Group: {name}").replace("{name}", name)
}

fn group_chip(mark: &GroupMark) -> gtk::Box {
    let chip = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    chip.add_css_class("group-chip");
    chip.set_valign(gtk::Align::Center);
    chip.set_accessible_role(gtk::AccessibleRole::Label);
    let accessible = group_accessible_name(&mark.name);
    chip.update_property(&[gtk::accessible::Property::Label(&accessible)]);
    chip.set_tooltip_text(Some(&mark.name));

    let icon = gtk::Image::from_icon_name(&mark.icon);
    icon.set_pixel_size(16);
    icon.set_accessible_role(gtk::AccessibleRole::Presentation);
    icon.set_valign(gtk::Align::Center);

    let label = gtk::Label::new(Some(&mark.name));
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_max_width_chars(CHIP_MAX_CHARS);
    label.set_halign(gtk::Align::Start);
    label.set_valign(gtk::Align::Center);
    label.add_css_class("caption");
    label.set_accessible_role(gtk::AccessibleRole::Presentation);
    label.set_tooltip_text(Some(&mark.name));

    chip.append(&icon);
    chip.append(&label);
    chip
}

fn popover_row(mark: &GroupMark) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_margin_top(4);
    row.set_margin_bottom(4);
    let accessible = group_accessible_name(&mark.name);
    row.update_property(&[gtk::accessible::Property::Label(&accessible)]);

    let icon = gtk::Image::from_icon_name(&mark.icon);
    icon.set_pixel_size(16);
    icon.set_accessible_role(gtk::AccessibleRole::Presentation);
    icon.set_valign(gtk::Align::Start);

    let label = gtk::Label::new(Some(&mark.name));
    label.set_halign(gtk::Align::Start);
    label.set_hexpand(true);
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    label.set_max_width_chars(POPOVER_MAX_CHARS);
    label.set_accessible_role(gtk::AccessibleRole::Presentation);

    row.append(&icon);
    row.append(&label);
    row
}

fn group_popover(marks: &[GroupMark]) -> gtk::Popover {
    let popover = gtk::Popover::new();
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_propagate_natural_width(true);
    scrolled.set_propagate_natural_height(true);
    scrolled.set_max_content_height(360);
    let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
    list.set_margin_top(6);
    list.set_margin_bottom(6);
    list.set_margin_start(8);
    list.set_margin_end(8);
    for mark in marks {
        list.append(&popover_row(mark));
    }
    scrolled.set_child(Some(&list));
    popover.set_child(Some(&scrolled));
    popover
}

fn natural_widths(widgets: &[gtk::Widget]) -> Vec<i32> {
    widgets
        .iter()
        .map(|widget| {
            let (_, natural, _, _) = widget.measure(gtk::Orientation::Horizontal, -1);
            natural.max(0)
        })
        .collect()
}

fn natural_line_width(widths: &[i32]) -> i32 {
    let count = widths.len().min(NATURAL_LINE_CHIPS);
    if count == 0 {
        return 0;
    }
    let sum: i32 = widths.iter().take(count).sum();
    let gaps = CHIP_SPACING.saturating_mul(count as i32 - 1);
    sum.saturating_add(gaps)
}

fn widest_minimum(widgets: &[gtk::Widget]) -> i32 {
    widgets.iter().fold(0, |width, widget| {
        let (minimum, _, _, _) = widget.measure(gtk::Orientation::Horizontal, -1);
        width.max(minimum)
    })
}

fn tallest(widgets: &[gtk::Widget]) -> i32 {
    widgets.iter().fold(0, |height, widget| {
        let (_, natural, _, _) = widget.measure(gtk::Orientation::Vertical, -1);
        height.max(natural)
    })
}

fn lines_height(line_count: usize, row_height: i32) -> i32 {
    if line_count == 0 || row_height <= 0 {
        return 0;
    }
    let gaps = LINE_SPACING.saturating_mul(line_count as i32 - 1);
    row_height
        .saturating_mul(line_count as i32)
        .saturating_add(gaps)
}

fn split_children(widget: &gtk::Widget) -> (Vec<gtk::Widget>, Option<gtk::Widget>) {
    let mut chips = Vec::new();
    let mut overflow = None;
    let mut child = widget.first_child();
    while let Some(current) = child {
        let next = current.next_sibling();
        if current.has_css_class("group-overflow") {
            overflow = Some(current);
        } else {
            chips.push(current);
        }
        child = next;
    }
    (chips, overflow)
}

#[cfg(test)]
fn slots_of(lines: &[Vec<(ChipSlot, i32)>]) -> Vec<ChipSlot> {
    lines.iter().flatten().map(|(slot, _)| *slot).collect()
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct GroupChips {
        pub chips: RefCell<Vec<gtk::Widget>>,
        pub marks: RefCell<Vec<GroupMark>>,
        pub overflow: OnceCell<gtk::MenuButton>,
        pub overflow_label: OnceCell<gtk::Label>,
        /// Width reserved for `+N more` using the longest label for this set.
        /// Packing uses this instead of the live label so the count cannot
        /// oscillate as the text gets shorter.
        pub overflow_reserve: Cell<i32>,
        pub shown: Cell<Option<usize>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for GroupChips {
        const NAME: &'static str = "LumenGroupChips";
        type Type = super::GroupChips;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_layout_manager_type::<super::GroupChipLayout>();
            klass.set_accessible_role(gtk::AccessibleRole::Group);
        }
    }

    impl ObjectImpl for GroupChips {
        fn constructed(&self) {
            self.parent_constructed();
            let label = gtk::Label::new(None);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            label.add_css_class("caption");
            label.set_halign(gtk::Align::Start);
            let button = gtk::MenuButton::new();
            button.add_css_class("flat");
            button.add_css_class("caption");
            button.add_css_class("group-overflow");
            button.set_always_show_arrow(true);
            button.set_valign(gtk::Align::Center);
            button.set_halign(gtk::Align::Start);
            button.set_child(Some(&label));
            button.set_child_visible(false);
            button.set_parent(&*self.obj());
            let _ = self.overflow_label.set(label);
            let _ = self.overflow.set(button);
        }

        fn dispose(&self) {
            let obj = self.obj();
            while let Some(child) = obj.first_child() {
                child.unparent();
            }
            self.chips.borrow_mut().clear();
        }
    }

    impl WidgetImpl for GroupChips {}

    #[derive(Default)]
    pub struct GroupChipLayout;

    #[glib::object_subclass]
    impl ObjectSubclass for GroupChipLayout {
        const NAME: &'static str = "LumenGroupChipLayout";
        type Type = super::GroupChipLayout;
        type ParentType = gtk::LayoutManager;
    }

    impl ObjectImpl for GroupChipLayout {}

    impl LayoutManagerImpl for GroupChipLayout {
        fn request_mode(&self, _widget: &gtk::Widget) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(
            &self,
            widget: &gtk::Widget,
            orientation: gtk::Orientation,
            for_size: i32,
        ) -> (i32, i32, i32, i32) {
            let (chips, overflow) = split_children(widget);
            let mut measured = chips.clone();
            if let Some(overflow) = &overflow {
                measured.push(overflow.clone());
            }
            if orientation == gtk::Orientation::Horizontal {
                let minimum = widest_minimum(&measured);
                let natural = natural_line_width(&natural_widths(&chips)).max(minimum);
                return (minimum, natural, -1, -1);
            }
            let widths = natural_widths(&chips);
            let width = if for_size < 0 {
                natural_line_width(&widths).max(1)
            } else {
                for_size
            };
            let reserve = widget
                .downcast_ref::<super::GroupChips>()
                .map(|group| group.imp().overflow_reserve.get())
                .unwrap_or(0);
            let lines = pack_chip_lines(&widths, width, CHIP_SPACING, MAX_CHIP_LINES, reserve);
            let line_count = if lines.is_empty() && !chips.is_empty() {
                1
            } else {
                lines.len()
            };
            let height = lines_height(
                line_count,
                packed_row_height(&lines, &chips, overflow.as_ref()),
            );
            (height, height, -1, -1)
        }

        fn allocate(&self, widget: &gtk::Widget, width: i32, height: i32, _baseline: i32) {
            let _ = height;
            let Some(group) = widget.downcast_ref::<super::GroupChips>() else {
                return;
            };
            let (chips, overflow) = split_children(widget);
            let widths = natural_widths(&chips);
            let reserve = group.imp().overflow_reserve.get().max(0);
            let lines = pack_chip_lines(&widths, width, CHIP_SPACING, MAX_CHIP_LINES, reserve);
            let mut shown = vec![false; chips.len()];
            let mut overflow_shown = false;
            for line in &lines {
                for (slot, _) in line {
                    match *slot {
                        ChipSlot::Chip(index) => {
                            if let Some(flag) = shown.get_mut(index) {
                                *flag = true;
                            }
                        }
                        ChipSlot::Overflow => overflow_shown = true,
                    }
                }
            }
            for (index, chip) in chips.iter().enumerate() {
                let visible = shown.get(index).copied().unwrap_or(false);
                chip.set_child_visible(visible);
                chip.update_state(&[gtk::accessible::State::Hidden(!visible)]);
            }
            if let Some(overflow) = &overflow {
                overflow.set_child_visible(overflow_shown);
                overflow.update_state(&[gtk::accessible::State::Hidden(!overflow_shown)]);
            }
            let visible_count = shown.iter().filter(|flag| **flag).count();
            group.apply_visible(visible_count);

            let row_height = packed_row_height(&lines, &chips, overflow.as_ref());
            let rtl = widget.direction() == gtk::TextDirection::Rtl;
            let mut y = 0;
            for line in &lines {
                let mut cursor = 0;
                for (slot, placed_width) in line {
                    let child = match *slot {
                        ChipSlot::Chip(index) => chips.get(index),
                        ChipSlot::Overflow => overflow.as_ref(),
                    };
                    let Some(child) = child else {
                        continue;
                    };
                    let (_, child_natural, _, _) =
                        child.measure(gtk::Orientation::Vertical, *placed_width);
                    let child_height = child_natural.min(row_height).max(0);
                    let y_off = (row_height - child_height).max(0) / 2;
                    let x = if rtl {
                        width.saturating_sub(cursor).saturating_sub(*placed_width)
                    } else {
                        cursor
                    };
                    child.size_allocate(
                        &gtk::Allocation::new(x, y + y_off, (*placed_width).max(0), child_height),
                        -1,
                    );
                    cursor = cursor
                        .saturating_add(*placed_width)
                        .saturating_add(CHIP_SPACING);
                }
                y = y.saturating_add(row_height).saturating_add(LINE_SPACING);
            }
        }
    }
}

fn tallest_one(widget: &gtk::Widget) -> i32 {
    let (_, natural, _, _) = widget.measure(gtk::Orientation::Vertical, -1);
    natural
}

/// Line height follows the chips. The overflow button only contributes when
/// it is actually placed, so a single group stays caption-sized.
fn packed_row_height(
    lines: &[Vec<(ChipSlot, i32)>],
    chips: &[gtk::Widget],
    overflow: Option<&gtk::Widget>,
) -> i32 {
    let mut height = tallest(chips);
    let uses_overflow = lines
        .iter()
        .flatten()
        .any(|(slot, _)| matches!(slot, ChipSlot::Overflow));
    if uses_overflow {
        if let Some(overflow) = overflow {
            height = height.max(tallest_one(overflow));
        }
    }
    height
}

glib::wrapper! {
    pub struct GroupChips(ObjectSubclass<imp::GroupChips>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

glib::wrapper! {
    pub struct GroupChipLayout(ObjectSubclass<imp::GroupChipLayout>)
        @extends gtk::LayoutManager;
}

impl GroupChips {
    pub fn new() -> Self {
        glib::Object::new()
    }

    pub fn set_marks(&self, marks: &[GroupMark]) {
        if self.imp().marks.borrow().as_slice() == marks {
            return;
        }
        let imp = self.imp();
        for chip in imp.chips.borrow_mut().drain(..) {
            chip.unparent();
        }
        imp.marks.replace(marks.to_vec());
        imp.shown.set(None);
        for mark in marks {
            let chip = group_chip(mark);
            chip.set_parent(self);
            imp.chips.borrow_mut().push(chip.upcast());
        }
        let Some(button) = imp.overflow.get() else {
            self.queue_resize();
            return;
        };
        button.unparent();
        button.set_parent(self);
        if marks.is_empty() {
            button.set_child_visible(false);
            button.set_popover(None::<&gtk::Popover>);
            button.update_state(&[gtk::accessible::State::Hidden(true)]);
            imp.overflow_reserve.set(0);
            imp.shown.set(Some(0));
            self.queue_resize();
            return;
        }
        self.set_overflow_text(&overflow_text(marks.len()));
        let (_, natural, _, _) = button.measure(gtk::Orientation::Horizontal, -1);
        imp.overflow_reserve.set(natural.max(1));
        button.set_popover(Some(&group_popover(marks)));
        self.queue_resize();
    }

    fn set_overflow_text(&self, text: &str) {
        let Some(label) = self.imp().overflow_label.get() else {
            return;
        };
        if label.text().as_str() != text {
            label.set_text(text);
        }
    }

    fn apply_visible(&self, visible: usize) {
        if self.imp().shown.get() == Some(visible) {
            return;
        }
        self.imp().shown.set(Some(visible));
        let marks = self.imp().marks.borrow().clone();
        let hidden = marks.len().saturating_sub(visible);
        let Some(button) = self.imp().overflow.get() else {
            return;
        };
        if hidden == 0 {
            button.set_popover(None::<&gtk::Popover>);
            button.update_property(&[gtk::accessible::Property::Label(&gettext("Groups"))]);
            return;
        }
        let text = overflow_text(hidden);
        self.set_overflow_text(&text);
        button.update_property(&[gtk::accessible::Property::Label(&overflow_accessible(
            hidden,
        ))]);
        let hidden_marks = marks.get(visible.min(marks.len())..).unwrap_or(&[]);
        button.set_popover(Some(&group_popover(hidden_marks)));
    }

    #[cfg(test)]
    fn layout_to_width(&self, width: i32) {
        let (_, height, _, _) = self.measure(gtk::Orientation::Vertical, width);
        self.allocate(width, height.max(1), -1, None);
    }

    #[cfg(test)]
    fn placement(&self) -> (Vec<String>, Vec<String>) {
        let marks = self.imp().marks.borrow();
        let chips = self.imp().chips.borrow();
        let mut visible = Vec::new();
        let mut hidden = Vec::new();
        for (mark, chip) in marks.iter().zip(chips.iter()) {
            if chip.is_child_visible() {
                visible.push(mark.name.clone());
            } else {
                hidden.push(mark.name.clone());
            }
        }
        (visible, hidden)
    }

    #[cfg(test)]
    fn overflow_visible(&self) -> bool {
        self.imp()
            .overflow
            .get()
            .is_some_and(|button| button.is_child_visible())
    }

    #[cfg(test)]
    fn overflow_label_text(&self) -> String {
        self.imp()
            .overflow_label
            .get()
            .map(|label| label.text().to_string())
            .unwrap_or_default()
    }

    #[cfg(test)]
    fn popover_names(&self) -> Vec<String> {
        let Some(button) = self.imp().overflow.get() else {
            return Vec::new();
        };
        let Some(popover) = button.popover() else {
            return Vec::new();
        };
        let Some(child) = popover.child() else {
            return Vec::new();
        };
        let mut names = Vec::new();
        collect_label_text(&child, &mut names);
        names
    }
}

#[cfg(test)]
fn collect_label_text(widget: &gtk::Widget, names: &mut Vec<String>) {
    if let Some(label) = widget.downcast_ref::<gtk::Label>() {
        let text = label.text();
        if !text.is_empty() && !text.starts_with('+') {
            names.push(text.to_string());
        }
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        collect_label_text(&current, names);
        child = current.next_sibling();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use adw::prelude::*;

    fn visible_indexes(widths: &[i32], line_width: i32, overflow_width: i32) -> Vec<usize> {
        slots_of(&pack_chip_lines(
            widths,
            line_width,
            CHIP_SPACING,
            MAX_CHIP_LINES,
            overflow_width,
        ))
        .into_iter()
        .filter_map(|slot| match slot {
            ChipSlot::Chip(index) => Some(index),
            ChipSlot::Overflow => None,
        })
        .collect()
    }

    #[test]
    fn no_widths_place_nothing() {
        assert!(pack_chip_lines(&[], 240, CHIP_SPACING, MAX_CHIP_LINES, 60).is_empty());
        assert!(pack_chip_lines(&[40, 40], 0, CHIP_SPACING, MAX_CHIP_LINES, 60).is_empty());
    }

    #[test]
    fn one_chip_stays_visible_without_overflow() {
        let slots = slots_of(&pack_chip_lines(
            &[48],
            80,
            CHIP_SPACING,
            MAX_CHIP_LINES,
            60,
        ));
        assert_eq!(slots, vec![ChipSlot::Chip(0)]);
    }

    #[test]
    fn three_and_four_chips_fit_when_the_line_is_wide_enough() {
        let three = slots_of(&pack_chip_lines(
            &[40, 40, 40],
            200,
            CHIP_SPACING,
            MAX_CHIP_LINES,
            50,
        ));
        assert_eq!(
            three,
            vec![ChipSlot::Chip(0), ChipSlot::Chip(1), ChipSlot::Chip(2)]
        );
        let four = slots_of(&pack_chip_lines(
            &[40, 40, 40, 40],
            200,
            CHIP_SPACING,
            MAX_CHIP_LINES,
            50,
        ));
        assert_eq!(
            four,
            vec![
                ChipSlot::Chip(0),
                ChipSlot::Chip(1),
                ChipSlot::Chip(2),
                ChipSlot::Chip(3)
            ]
        );
    }

    #[test]
    fn wrapping_shows_more_chips_than_a_single_line() {
        let widths = [40, 40, 40, 40, 40, 40];
        let wrapped = visible_indexes(&widths, 100, 36);
        let single = slots_of(&pack_chip_lines(&widths, 100, CHIP_SPACING, 1, 36));
        let single_chips = single
            .iter()
            .filter(|slot| matches!(slot, ChipSlot::Chip(_)))
            .count();
        assert!(wrapped.len() > single_chips);
        assert!(single.iter().any(|slot| matches!(slot, ChipSlot::Overflow)));
    }

    #[test]
    fn narrow_width_keeps_the_suffix_for_the_popover() {
        let widths = [40, 40, 40, 40, 40, 40];
        let slots = slots_of(&pack_chip_lines(
            &widths,
            100,
            CHIP_SPACING,
            MAX_CHIP_LINES,
            36,
        ));
        let chips: Vec<usize> = slots
            .iter()
            .filter_map(|slot| match slot {
                ChipSlot::Chip(index) => Some(*index),
                ChipSlot::Overflow => None,
            })
            .collect();
        assert_eq!(chips, (0..chips.len()).collect::<Vec<_>>());
        assert!(chips.len() < widths.len());
        assert_eq!(slots.last().copied(), Some(ChipSlot::Overflow));
        assert_eq!(chips.len(), 3);
    }

    #[test]
    fn a_wide_line_shows_more_than_a_narrow_one() {
        let widths = [36, 36, 36, 36, 36, 36, 36, 36];
        let narrow = visible_indexes(&widths, 36, 40);
        let wide = visible_indexes(&widths, 200, 40);
        assert!(wide.len() > narrow.len());
        assert_eq!(narrow, vec![0]);
        assert_eq!(wide, (0..widths.len()).collect::<Vec<_>>());
    }

    #[test]
    fn a_long_chip_shrinks_onto_its_own_line_instead_of_being_dropped() {
        let lines = pack_chip_lines(&[500, 40], 120, CHIP_SPACING, MAX_CHIP_LINES, 30);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], vec![(ChipSlot::Chip(0), 120)]);
        assert_eq!(lines[1], vec![(ChipSlot::Chip(1), 40)]);
    }

    #[test]
    fn every_group_is_either_visible_or_in_the_overflow_suffix() {
        let widths = [30, 80, 30, 90, 30, 70, 30, 60];
        for line_width in [40, 80, 120, 200, 360] {
            let slots = slots_of(&pack_chip_lines(
                &widths,
                line_width,
                CHIP_SPACING,
                MAX_CHIP_LINES,
                48,
            ));
            let chips: Vec<usize> = slots
                .iter()
                .filter_map(|slot| match slot {
                    ChipSlot::Chip(index) => Some(*index),
                    ChipSlot::Overflow => None,
                })
                .collect();
            assert_eq!(chips, (0..chips.len()).collect::<Vec<_>>());
            let overflow = slots.iter().any(|slot| matches!(slot, ChipSlot::Overflow));
            if chips.len() == widths.len() {
                assert!(!overflow);
            } else {
                assert!(overflow);
                assert_eq!(slots.last().copied(), Some(ChipSlot::Overflow));
            }
        }
    }

    fn sample(name: &str) -> GroupMark {
        GroupMark {
            icon: "lumen-bed-symbolic".into(),
            name: name.into(),
        }
    }

    fn with_gtk(body: impl FnOnce() + Send + 'static) {
        crate::gtk_tests::with_gtk(body);
    }

    #[test]
    fn chips_keep_the_full_name_when_the_label_ellipsizes() {
        with_gtk(|| {
            let name = "North hallway plant shelf and reading lamp";
            let chip = group_chip(&sample(name));
            assert_eq!(chip.tooltip_text().as_deref(), Some(name));
            let label = chip
                .last_child()
                .and_then(|widget| widget.downcast::<gtk::Label>().ok())
                .expect("chip label");
            assert_eq!(label.text().as_str(), name);
            assert_eq!(label.ellipsize(), gtk::pango::EllipsizeMode::End);
            assert_eq!(label.max_width_chars(), CHIP_MAX_CHARS);
            assert_eq!(label.tooltip_text().as_deref(), Some(name));
            let icon = chip
                .first_child()
                .and_then(|widget| widget.downcast::<gtk::Image>().ok())
                .expect("chip icon");
            assert_eq!(icon.icon_name().as_deref(), Some("lumen-bed-symbolic"));
        });
    }

    #[test]
    fn zero_groups_hide_the_overflow_control() {
        with_gtk(|| {
            let chips = GroupChips::new();
            chips.set_marks(&[]);
            chips.layout_to_width(280);
            let (visible, hidden) = chips.placement();
            assert!(visible.is_empty());
            assert!(hidden.is_empty());
            assert!(!chips.overflow_visible());
        });
    }

    #[test]
    fn widget_shows_one_three_and_four_groups_when_space_allows() {
        with_gtk(|| {
            for names in [
                vec!["Room"],
                vec!["Room", "Bed", "Desk"],
                vec!["Room", "Bed", "Desk", "Kitchen"],
            ] {
                let marks: Vec<_> = names.iter().copied().map(sample).collect();
                let chips = GroupChips::new();
                chips.set_marks(&marks);
                let widths = natural_widths(&chips.imp().chips.borrow());
                let needed = widths.iter().sum::<i32>()
                    + CHIP_SPACING * widths.len().saturating_sub(1) as i32
                    + 8;
                chips.layout_to_width(needed.max(1));
                let (visible, hidden) = chips.placement();
                assert_eq!(visible, names);
                assert!(hidden.is_empty(), "{names:?} hid {hidden:?}");
                assert!(!chips.overflow_visible());
            }
        });
    }

    #[test]
    fn narrow_cards_move_the_remaining_groups_into_the_popover() {
        with_gtk(|| {
            let names = [
                "Room", "Bed", "Desk", "Kitchen", "Bath", "Sun", "Hall", "Porch",
            ];
            let marks: Vec<_> = names.iter().copied().map(sample).collect();
            let chips = GroupChips::new();
            chips.set_marks(&marks);
            let widths = natural_widths(&chips.imp().chips.borrow());
            let one = widths.iter().copied().max().unwrap_or(80);
            chips.layout_to_width(one);
            let (narrow_visible, narrow_hidden) = chips.placement();
            assert!(!narrow_visible.is_empty());
            assert!(!narrow_hidden.is_empty());
            assert_eq!(narrow_visible.len() + narrow_hidden.len(), names.len());
            assert_eq!(
                narrow_visible
                    .iter()
                    .chain(narrow_hidden.iter())
                    .map(String::as_str)
                    .collect::<Vec<_>>(),
                names
            );
            assert!(chips.overflow_visible());
            assert_eq!(
                chips.overflow_label_text(),
                overflow_text(narrow_hidden.len())
            );
            assert_eq!(chips.popover_names(), narrow_hidden);

            let wide = widths.iter().sum::<i32>() + CHIP_SPACING * (widths.len() as i32) + 32;
            chips.layout_to_width(wide);
            let (wide_visible, wide_hidden) = chips.placement();
            assert!(wide_visible.len() > narrow_visible.len());
            assert_eq!(wide_visible.len() + wide_hidden.len(), names.len());
            if wide_hidden.is_empty() {
                assert!(!chips.overflow_visible());
            } else {
                assert_eq!(chips.popover_names(), wide_hidden);
                assert_eq!(
                    chips.overflow_label_text(),
                    overflow_text(wide_hidden.len())
                );
            }
        });
    }

    #[test]
    fn an_exceptionally_long_name_stays_reachable() {
        with_gtk(|| {
            let long = "The extraordinarily long name of the upstairs landing light group";
            let names = [long, "Bed", "Desk", "Kitchen"];
            let marks: Vec<_> = names.iter().copied().map(sample).collect();
            let chips = GroupChips::new();
            chips.set_marks(&marks);
            let widths = natural_widths(&chips.imp().chips.borrow());
            chips.layout_to_width(widths.iter().copied().max().unwrap_or(120));
            let (visible, hidden) = chips.placement();
            let reachable = visible
                .iter()
                .chain(hidden.iter())
                .map(String::as_str)
                .collect::<Vec<_>>();
            assert_eq!(reachable, names);
            assert!(
                visible.first().is_some_and(|name| name == long)
                    || hidden.contains(&long.to_string())
            );
            if hidden.iter().any(|name| name == long) {
                assert!(chips.popover_names().iter().any(|name| name == long));
            }
            load_chip_css();
            let (minimum, _, _, _) = chips.measure(gtk::Orientation::Horizontal, -1);
            let chip = group_chip(&sample("Room"));
            let (_, chip_h, _, _) = chip.measure(gtk::Orientation::Vertical, -1);
            let button = chips.imp().overflow.get().expect("overflow");
            let (_, button_h, _, _) = button.measure(gtk::Orientation::Vertical, -1);
            assert!(minimum < 180, "chip row minimum {minimum} widens the card");
            assert!(
                button_h <= chip_h + 8,
                "overflow button {button_h}px is taller than a chip {chip_h}px"
            );
        });
    }

    #[test]
    fn changing_membership_replaces_the_chips() {
        with_gtk(|| {
            let chips = GroupChips::new();
            let first: Vec<_> = ["Room", "Bed", "Desk", "Kitchen"]
                .into_iter()
                .map(sample)
                .collect();
            chips.set_marks(&first);
            chips.layout_to_width(80);
            assert!(chips.overflow_visible());
            let next = vec![sample("Porch")];
            chips.set_marks(&next);
            let widths = natural_widths(&chips.imp().chips.borrow());
            chips.layout_to_width(widths.iter().sum::<i32>() + 16);
            let (visible, hidden) = chips.placement();
            assert_eq!(visible, vec!["Porch".to_string()]);
            assert!(hidden.is_empty());
            assert!(!chips.overflow_visible());
            chips.set_marks(&[]);
            chips.layout_to_width(200);
            assert!(chips.placement().0.is_empty());
            assert!(!chips.overflow_visible());
        });
    }

    #[test]
    fn light_and_dark_themes_recolor_chip_text() {
        with_gtk(|| {
            load_chip_css();
            let light = chip_foreground(adw::ColorScheme::ForceLight);
            let dark = chip_foreground(adw::ColorScheme::ForceDark);
            assert_ne!(light, dark, "light {light:?} dark {dark:?}");
            let light_sum = light.0 + light.1 + light.2;
            let dark_sum = dark.0 + dark.1 + dark.2;
            assert!(
                dark_sum > light_sum,
                "dark text {dark:?} should be lighter than light text {light:?}"
            );
        });
    }

    fn load_chip_css() {
        use std::sync::Once;
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            let provider = gtk::CssProvider::new();
            provider.load_from_string(include_str!("../../data/resources/style.css"));
            if let Some(display) = gdk::Display::default() {
                gtk::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );
            }
        });
    }

    fn chip_foreground(scheme: adw::ColorScheme) -> (f32, f32, f32) {
        adw::StyleManager::default().set_color_scheme(scheme);
        let window = adw::Window::new();
        let chip = group_chip(&sample("Room"));
        window.set_content(Some(&chip));
        window.present();
        for _ in 0..8 {
            let _ = glib::MainContext::default().iteration(false);
        }
        let label = chip
            .last_child()
            .and_then(|widget| widget.downcast::<gtk::Label>().ok())
            .expect("chip label");
        let color = label.color();
        let plain = gtk::Label::new(Some("Room"));
        plain.add_css_class("caption");
        window.set_content(Some(&plain));
        for _ in 0..4 {
            let _ = glib::MainContext::default().iteration(false);
        }
        let plain_color = plain.color();
        window.close();
        for _ in 0..2 {
            let _ = glib::MainContext::default().iteration(false);
        }
        assert_eq!(
            (color.red(), color.green(), color.blue()),
            (plain_color.red(), plain_color.green(), plain_color.blue()),
            "chip text should use the theme foreground, not a custom accent"
        );
        (color.red(), color.green(), color.blue())
    }
}
