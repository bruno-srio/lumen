use crate::store::GroupMark;
use gettextrs::gettext;
use glib::subclass::prelude::*;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::{Cell, OnceCell, RefCell};

/// Gap between chips, in logical pixels.
const CHIP_SPACING: i32 = 6;
/// Natural width prefers about four chips. Wider cards still show more.
const NATURAL_LINE_CHIPS: usize = 4;
/// Long names ellipsize instead of stretching the card. The full name stays
/// on the tooltip and the accessible name.
const CHIP_MAX_CHARS: i32 = 14;
const POPOVER_MAX_CHARS: i32 = 28;
/// GTK 4 no longer exposes the old tooltip timeout setting. 500ms is that
/// setting's historical default, long enough to avoid opening while passing by.
const HOVER_OPEN_MS: u64 = 500;
/// Grace period so the pointer can cross from the overflow chip into the popover.
const HOVER_CLOSE_MS: u64 = 150;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChipSlot {
    Chip(usize),
    Overflow,
}

fn used_width(widths: &[i32], spacing: i32) -> i32 {
    if widths.is_empty() {
        return 0;
    }
    let sum = widths
        .iter()
        .fold(0i32, |total, width| total.saturating_add((*width).max(0)));
    let gaps = spacing
        .max(0)
        .saturating_mul(widths.len().saturating_sub(1) as i32);
    sum.saturating_add(gaps)
}

/// One horizontal row. Chips that fit keep their measured width. When the rest
/// do not fit, the row ends with the overflow slot and the visible chips stay
/// a prefix, so the popover can show the suffix without dropping a name.
/// A chip wider than the remaining space is shrunk so its label can ellipsize.
/// Nothing is placed on a second line.
fn pack_chip_line(
    chip_widths: &[i32],
    line_width: i32,
    spacing: i32,
    overflow_width: i32,
) -> Vec<(ChipSlot, i32)> {
    if chip_widths.is_empty() || line_width <= 0 {
        return Vec::new();
    }
    let spacing = spacing.max(0);
    let widths: Vec<i32> = chip_widths
        .iter()
        .copied()
        .map(|width| width.max(0))
        .collect();
    let overflow_width = overflow_width.max(0);
    if used_width(&widths, spacing) <= line_width {
        return widths
            .into_iter()
            .enumerate()
            .map(|(index, width)| (ChipSlot::Chip(index), width))
            .collect();
    }
    if widths.len() == 1 {
        return vec![(ChipSlot::Chip(0), widths[0].min(line_width).max(1))];
    }
    if overflow_width == 0 {
        return pack_without_overflow(&widths, line_width, spacing);
    }
    let mut best = 0usize;
    for count in 1..widths.len() {
        let width = used_width(&widths[..count], spacing)
            .saturating_add(spacing)
            .saturating_add(overflow_width);
        if width <= line_width {
            best = count;
        } else {
            break;
        }
    }
    if best > 0 {
        let mut line: Vec<(ChipSlot, i32)> = widths
            .iter()
            .take(best)
            .enumerate()
            .map(|(index, width)| (ChipSlot::Chip(index), *width))
            .collect();
        line.push((ChipSlot::Overflow, overflow_width));
        return line;
    }
    if line_width <= overflow_width {
        return vec![(ChipSlot::Overflow, line_width)];
    }
    let chip_width = line_width
        .saturating_sub(spacing)
        .saturating_sub(overflow_width);
    if chip_width < 1 {
        return vec![(ChipSlot::Overflow, overflow_width.min(line_width))];
    }
    vec![
        (ChipSlot::Chip(0), chip_width),
        (ChipSlot::Overflow, overflow_width),
    ]
}

/// Longest complete prefix that fits when there is no overflow button.
/// The first chip shrinks onto the line when it is wider than `line_width`.
fn pack_without_overflow(widths: &[i32], line_width: i32, spacing: i32) -> Vec<(ChipSlot, i32)> {
    let mut best = 0usize;
    for count in 1..=widths.len() {
        if used_width(&widths[..count], spacing) <= line_width {
            best = count;
        } else {
            break;
        }
    }
    if best == 0 {
        return vec![(ChipSlot::Chip(0), widths[0].min(line_width).max(1))];
    }
    widths
        .iter()
        .take(best)
        .enumerate()
        .map(|(index, width)| (ChipSlot::Chip(index), *width))
        .collect()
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
    let chip = gtk::Box::new(gtk::Orientation::Horizontal, 6);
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
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    row.add_css_class("group-chip");
    row.set_halign(gtk::Align::Start);
    row.set_valign(gtk::Align::Center);
    let accessible = group_accessible_name(&mark.name);
    row.update_property(&[gtk::accessible::Property::Label(&accessible)]);

    let icon = gtk::Image::from_icon_name(&mark.icon);
    icon.set_pixel_size(16);
    icon.set_accessible_role(gtk::AccessibleRole::Presentation);
    icon.set_valign(gtk::Align::Center);

    let label = gtk::Label::new(Some(&mark.name));
    label.set_halign(gtk::Align::Start);
    label.set_valign(gtk::Align::Center);
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    label.set_max_width_chars(POPOVER_MAX_CHARS);
    label.add_css_class("caption");
    label.set_accessible_role(gtk::AccessibleRole::Presentation);

    row.append(&icon);
    row.append(&label);
    row
}

fn group_popover(marks: &[GroupMark]) -> gtk::Popover {
    let popover = gtk::Popover::new();
    popover.set_position(gtk::PositionType::Bottom);
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_propagate_natural_width(true);
    scrolled.set_propagate_natural_height(true);
    scrolled.set_max_content_height(360);
    let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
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

fn disarm(slot: &RefCell<Option<glib::SourceId>>) {
    if let Some(source) = slot.borrow_mut().take() {
        source.remove();
    }
}

fn monotonic_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn pointer_over_widget(widget: &gtk::Widget) -> bool {
    let Some(root) = widget.root() else {
        return false;
    };
    let Some(native) = root.native() else {
        return false;
    };
    let Some(surface) = native.surface() else {
        return false;
    };
    let Some(seat) = widget.display().default_seat() else {
        return false;
    };
    let Some(device) = seat.pointer() else {
        return false;
    };
    let Some((x, y, _)) = surface.device_position(&device) else {
        return false;
    };
    let point = gtk::graphene::Point::new(x as f32, y as f32);
    let Some(local) = root.compute_point(widget, &point) else {
        return false;
    };
    widget.contains(f64::from(local.x()), f64::from(local.y()))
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

fn natural_line_width(widths: &[i32], overflow_width: i32) -> i32 {
    let count = widths.len().min(NATURAL_LINE_CHIPS);
    if count == 0 {
        return 0;
    }
    let mut total: i32 = widths.iter().take(count).sum();
    let mut gaps = count as i32 - 1;
    if widths.len() > count {
        total = total.saturating_add(overflow_width.max(0));
        gaps += 1;
    }
    total.saturating_add(CHIP_SPACING.saturating_mul(gaps.max(0)))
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
        pub hover_open: RefCell<Option<glib::SourceId>>,
        pub hover_close: RefCell<Option<glib::SourceId>>,
        pub opened_at_ms: Cell<i64>,
        pub suppress_hover_until_ms: Cell<i64>,
        pub focus_hooked: Cell<bool>,
        pub overflow_motion: OnceCell<gtk::EventControllerMotion>,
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
            label.set_valign(gtk::Align::Center);
            let chevron = gtk::Image::from_icon_name("pan-down-symbolic");
            chevron.set_pixel_size(16);
            chevron.add_css_class("group-overflow-chevron");
            chevron.set_accessible_role(gtk::AccessibleRole::Presentation);
            chevron.set_valign(gtk::Align::Center);
            let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            content.append(&chevron);
            content.append(&label);
            let button = gtk::MenuButton::new();
            button.add_css_class("flat");
            button.add_css_class("caption");
            button.add_css_class("group-overflow");
            button.set_always_show_arrow(false);
            button.set_valign(gtk::Align::Center);
            button.set_halign(gtk::Align::Start);
            button.set_child(Some(&content));
            button.set_child_visible(false);
            button.set_parent(&*self.obj());
            let chips = self.obj().downgrade();
            let motion = gtk::EventControllerMotion::new();
            let entered = chips.clone();
            motion.connect_enter(move |_, _, _| {
                if let Some(chips) = entered.upgrade() {
                    chips.pointer_entered_overflow();
                }
            });
            let left = chips.clone();
            motion.connect_leave(move |_| {
                if let Some(chips) = left.upgrade() {
                    chips.pointer_left_overflow();
                }
            });
            button.add_controller(motion.clone());
            let _ = self.overflow_motion.set(motion);
            let click = gtk::GestureClick::new();
            click.set_button(gdk::BUTTON_PRIMARY);
            click.set_propagation_phase(gtk::PropagationPhase::Capture);
            let pressed = chips;
            click.connect_pressed(move |gesture, _, _, _| {
                if let Some(chips) = pressed.upgrade() {
                    if chips.close_overflow_on_click() {
                        gesture.set_state(gtk::EventSequenceState::Claimed);
                    } else {
                        gesture.set_state(gtk::EventSequenceState::Denied);
                    }
                }
            });
            button.add_controller(click);
            let row_motion = gtk::EventControllerMotion::new();
            let row = self.obj().downgrade();
            row_motion.connect_motion(move |_, x, y| {
                if let Some(chips) = row.upgrade() {
                    chips.pointer_moved_on_row(x, y);
                }
            });
            self.obj().add_controller(row_motion);
            let opened = self.obj().downgrade();
            button.connect_active_notify(move |button| {
                if button.is_active() {
                    if let Some(chips) = opened.upgrade() {
                        chips.imp().opened_at_ms.set(monotonic_ms());
                    }
                }
            });
            let mapped = self.obj().downgrade();
            self.obj().connect_map(move |_| {
                if let Some(chips) = mapped.upgrade() {
                    chips.hook_window_focus();
                }
            });
            let _ = self.overflow_label.set(label);
            let _ = self.overflow.set(button);
        }

        fn dispose(&self) {
            disarm(&self.hover_open);
            disarm(&self.hover_close);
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
            let reserve = widget
                .downcast_ref::<super::GroupChips>()
                .map(|group| group.imp().overflow_reserve.get())
                .unwrap_or(0);
            if orientation == gtk::Orientation::Horizontal {
                let minimum = widest_minimum(&measured);
                let natural = natural_line_width(&natural_widths(&chips), reserve).max(minimum);
                return (minimum, natural, -1, -1);
            }
            let widths = natural_widths(&chips);
            let width = if for_size < 0 {
                natural_line_width(&widths, reserve).max(1)
            } else {
                for_size
            };
            let line = pack_chip_line(&widths, width, CHIP_SPACING, reserve);
            let height = if line.is_empty() && !chips.is_empty() {
                tallest(&chips)
            } else {
                packed_row_height(&line, &chips, overflow.as_ref())
            };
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
            let line = pack_chip_line(&widths, width, CHIP_SPACING, reserve);
            let mut shown = vec![false; chips.len()];
            let mut overflow_shown = false;
            for (slot, _) in &line {
                match *slot {
                    ChipSlot::Chip(index) => {
                        if let Some(flag) = shown.get_mut(index) {
                            *flag = true;
                        }
                    }
                    ChipSlot::Overflow => overflow_shown = true,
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

            let row_height = packed_row_height(&line, &chips, overflow.as_ref());
            let rtl = widget.direction() == gtk::TextDirection::Rtl;
            let mut cursor = 0;
            for (slot, placed_width) in &line {
                let child = match *slot {
                    ChipSlot::Chip(index) => chips.get(index),
                    ChipSlot::Overflow => overflow.as_ref(),
                };
                let Some(child) = child else {
                    continue;
                };
                let x = if rtl {
                    width.saturating_sub(cursor).saturating_sub(*placed_width)
                } else {
                    cursor
                };
                child.size_allocate(
                    &gtk::Allocation::new(x, 0, (*placed_width).max(0), row_height.max(0)),
                    -1,
                );
                cursor = cursor
                    .saturating_add(*placed_width)
                    .saturating_add(CHIP_SPACING);
            }
        }
    }
}

/// One row. Chips set the height, and a visible overflow button can raise it
/// to its own minimum. Allocating the button shorter than that minimum makes
/// GTK measure the button and its label below the size they report.
fn packed_row_height(
    line: &[(ChipSlot, i32)],
    chips: &[gtk::Widget],
    overflow: Option<&gtk::Widget>,
) -> i32 {
    let mut height = tallest(chips);
    let uses_overflow = line
        .iter()
        .any(|(slot, _)| matches!(slot, ChipSlot::Overflow));
    if uses_overflow {
        if let Some(overflow) = overflow {
            let (minimum, _, _, _) = overflow.measure(gtk::Orientation::Vertical, -1);
            height = height.max(minimum);
        }
    }
    if height > 0 {
        return height;
    }
    0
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
            self.cancel_hover_open();
            self.cancel_hover_close();
            button.popdown();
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
        self.install_overflow_popover(&button, marks);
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
        self.install_overflow_popover(&button, hidden_marks);
    }

    fn install_overflow_popover(&self, button: &gtk::MenuButton, marks: &[GroupMark]) {
        let popover = group_popover(marks);
        self.watch_popover(&popover);
        button.set_popover(Some(&popover));
    }

    fn watch_popover(&self, popover: &gtk::Popover) {
        let motion = gtk::EventControllerMotion::new();
        let entered = self.downgrade();
        motion.connect_enter(move |_, _, _| {
            if let Some(chips) = entered.upgrade() {
                chips.pointer_entered_popover();
            }
        });
        let left = self.downgrade();
        motion.connect_leave(move |_| {
            if let Some(chips) = left.upgrade() {
                chips.pointer_left_popover();
            }
        });
        if let Some(child) = popover.child() {
            child.add_controller(motion);
        }
        let shown = self.downgrade();
        popover.connect_show(move |_| {
            if let Some(chips) = shown.upgrade() {
                chips.mark_overflow_opened();
            }
        });
    }

    fn hook_window_focus(&self) {
        if self.imp().focus_hooked.get() {
            return;
        }
        let Some(root) = self.root() else {
            return;
        };
        let Ok(window) = root.downcast::<gtk::Window>() else {
            return;
        };
        self.imp().focus_hooked.set(true);
        let chips = self.downgrade();
        window.connect_notify_local(Some("is-active"), move |window, _| {
            if window.is_active() {
                if let Some(chips) = chips.upgrade() {
                    chips.resume_hover_after_focus();
                }
            }
        });
        if window.is_active() {
            self.resume_hover_after_focus();
        }
    }

    fn resume_hover_after_focus(&self) {
        let hovered = self
            .imp()
            .overflow_motion
            .get()
            .is_some_and(|motion| motion.contains_pointer())
            || self
                .imp()
                .overflow
                .get()
                .is_some_and(|button| pointer_over_widget(button.upcast_ref()));
        if hovered && !self.overflow_popover_is_open() {
            self.pointer_entered_overflow();
        }
    }

    fn pointer_entered_overflow(&self) {
        self.cancel_hover_close();
        if self.hover_is_suppressed() || self.overflow_popover_is_open() {
            return;
        }
        self.arm_hover_open();
    }

    fn hover_is_suppressed(&self) -> bool {
        let until = self.imp().suppress_hover_until_ms.get();
        until > 0 && monotonic_ms() < until
    }

    fn pointer_left_overflow(&self) {
        let open = self.overflow_popover_is_open();
        self.cancel_hover_open();
        if open {
            self.arm_hover_close();
        }
    }

    fn pointer_entered_popover(&self) {
        self.cancel_hover_close();
        self.cancel_hover_open();
    }

    fn pointer_left_popover(&self) {
        self.arm_hover_close();
    }

    fn note_overflow_click(&self) {
        self.cancel_hover_open();
    }

    /// Closes an open popover and keeps hover from opening it again while the
    /// pointer rests on the chip. Returns whether the click was consumed.
    fn close_overflow_on_click(&self) -> bool {
        self.note_overflow_click();
        let Some(button) = self.imp().overflow.get() else {
            return false;
        };
        let open = button.is_active() || self.overflow_popover_is_open();
        if !open {
            self.mark_overflow_opened();
            return false;
        }
        self.imp()
            .suppress_hover_until_ms
            .set(monotonic_ms().saturating_add(HOVER_OPEN_MS as i64));
        self.close_overflow_popover();
        true
    }

    fn arm_hover_open(&self) {
        self.cancel_hover_open();
        let chips = self.downgrade();
        let source =
            glib::timeout_add_local(std::time::Duration::from_millis(HOVER_OPEN_MS), move || {
                if let Some(chips) = chips.upgrade() {
                    if let Some(source) = chips.imp().hover_open.borrow_mut().take() {
                        std::mem::forget(source);
                    }
                    chips.open_overflow_popover();
                }
                glib::ControlFlow::Break
            });
        *self.imp().hover_open.borrow_mut() = Some(source);
    }

    fn cancel_hover_open(&self) {
        disarm(&self.imp().hover_open);
    }

    fn pointer_moved_on_row(&self, x: f64, y: f64) {
        if !self.overflow_popover_is_open() {
            return;
        }
        if self.pointer_in_overflow(x, y) {
            self.cancel_hover_close();
        } else {
            self.arm_hover_close();
        }
    }

    fn pointer_in_overflow(&self, x: f64, y: f64) -> bool {
        let Some(button) = self.imp().overflow.get() else {
            return false;
        };
        let Some(bounds) = button.compute_bounds(self) else {
            return false;
        };
        x >= f64::from(bounds.x())
            && x <= f64::from(bounds.x() + bounds.width())
            && y >= f64::from(bounds.y())
            && y <= f64::from(bounds.y() + bounds.height())
    }

    fn arm_hover_close(&self) {
        self.cancel_hover_close();
        let chips = self.downgrade();
        let source = glib::timeout_add_local(
            std::time::Duration::from_millis(HOVER_CLOSE_MS),
            move || {
                if let Some(chips) = chips.upgrade() {
                    if let Some(source) = chips.imp().hover_close.borrow_mut().take() {
                        std::mem::forget(source);
                    }
                    let over_chip = chips
                        .imp()
                        .overflow
                        .get()
                        .is_some_and(|button| pointer_over_widget(button.upcast_ref()));
                    let over_popover = chips
                        .imp()
                        .overflow
                        .get()
                        .and_then(|button| button.popover())
                        .is_some_and(|popover| pointer_over_widget(popover.upcast_ref()));
                    if over_chip || over_popover {
                        chips.arm_hover_close();
                        return glib::ControlFlow::Break;
                    }
                    chips.close_overflow_popover();
                }
                glib::ControlFlow::Break
            },
        );
        *self.imp().hover_close.borrow_mut() = Some(source);
    }

    fn cancel_hover_close(&self) {
        disarm(&self.imp().hover_close);
    }

    fn overflow_popover_is_open(&self) -> bool {
        self.imp()
            .overflow
            .get()
            .and_then(|button| button.popover())
            .is_some_and(|popover| popover.is_visible())
    }

    fn open_overflow_popover(&self) {
        let Some(button) = self.imp().overflow.get() else {
            return;
        };
        if !button.is_child_visible() || button.popover().is_none() {
            return;
        }
        self.mark_overflow_opened();
        button.popup();
    }

    fn mark_overflow_opened(&self) {
        self.imp().opened_at_ms.set(monotonic_ms());
    }

    fn close_overflow_popover(&self) {
        let Some(button) = self.imp().overflow.get() else {
            return;
        };
        button.popdown();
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
    fn popover_rows(&self) -> Vec<(String, String)> {
        let Some(button) = self.imp().overflow.get() else {
            return Vec::new();
        };
        let Some(popover) = button.popover() else {
            return Vec::new();
        };
        let Some(child) = popover.child() else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        collect_popover_rows(&child, &mut rows);
        rows
    }
}

#[cfg(test)]
fn collect_popover_rows(widget: &gtk::Widget, rows: &mut Vec<(String, String)>) {
    let icon = widget
        .first_child()
        .and_then(|child| child.downcast::<gtk::Image>().ok());
    let label = widget
        .last_child()
        .and_then(|child| child.downcast::<gtk::Label>().ok());
    if let (Some(icon), Some(label)) = (icon, label) {
        let text = label.text();
        if !text.is_empty() {
            rows.push((
                icon.icon_name().unwrap_or_default().to_string(),
                text.to_string(),
            ));
            return;
        }
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        collect_popover_rows(&current, rows);
        child = current.next_sibling();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use adw::prelude::*;

    fn chip_indexes(line: &[(ChipSlot, i32)]) -> Vec<usize> {
        line.iter()
            .filter_map(|(slot, _)| match slot {
                ChipSlot::Chip(index) => Some(*index),
                ChipSlot::Overflow => None,
            })
            .collect()
    }

    fn assert_single_prefix(widths: &[i32], line_width: i32, overflow_width: i32) {
        let line = pack_chip_line(widths, line_width, CHIP_SPACING, overflow_width);
        let chips = chip_indexes(&line);
        assert_eq!(chips, (0..chips.len()).collect::<Vec<_>>());
        let hidden = widths.len() - chips.len();
        let overflow = line
            .iter()
            .any(|(slot, _)| matches!(slot, ChipSlot::Overflow));
        if hidden == 0 {
            assert!(!overflow);
        } else {
            assert!(overflow);
            assert_eq!(line.last().map(|(slot, _)| *slot), Some(ChipSlot::Overflow));
        }
        let placed: i32 = line
            .iter()
            .enumerate()
            .map(|(index, (_, width))| {
                if index == 0 {
                    *width
                } else {
                    CHIP_SPACING.saturating_add(*width)
                }
            })
            .fold(0, i32::saturating_add);
        assert!(placed <= line_width, "placed {placed} exceeds {line_width}");
    }

    #[test]
    fn no_widths_place_nothing() {
        assert!(pack_chip_line(&[], 240, CHIP_SPACING, 60).is_empty());
        assert!(pack_chip_line(&[40, 40], 0, CHIP_SPACING, 60).is_empty());
    }

    #[test]
    fn one_chip_stays_visible_without_overflow() {
        let line = pack_chip_line(&[48], 80, CHIP_SPACING, 60);
        assert_eq!(line, vec![(ChipSlot::Chip(0), 48)]);
    }

    #[test]
    fn three_and_four_chips_fit_when_the_line_is_wide_enough() {
        let three = pack_chip_line(&[40, 40, 40], 200, CHIP_SPACING, 50);
        assert_eq!(chip_indexes(&three), vec![0, 1, 2]);
        assert!(!three
            .iter()
            .any(|(slot, _)| matches!(slot, ChipSlot::Overflow)));
        let four = pack_chip_line(&[40, 40, 40, 40], 200, CHIP_SPACING, 50);
        assert_eq!(chip_indexes(&four), vec![0, 1, 2, 3]);
        assert!(!four
            .iter()
            .any(|(slot, _)| matches!(slot, ChipSlot::Overflow)));
    }

    #[test]
    fn fitting_chips_do_not_reserve_the_overflow_button() {
        let width = used_width(&[20, 20, 20], CHIP_SPACING);
        let line = pack_chip_line(&[20, 20, 20], width, CHIP_SPACING, 80);
        assert_eq!(chip_indexes(&line), vec![0, 1, 2]);
        assert!(!line
            .iter()
            .any(|(slot, _)| matches!(slot, ChipSlot::Overflow)));
    }

    #[test]
    fn many_chips_report_the_hidden_suffix() {
        let widths = [40, 40, 40, 40, 40, 40];
        let line = pack_chip_line(&widths, 100, CHIP_SPACING, 36);
        let chips = chip_indexes(&line);
        assert_eq!(chips, vec![0]);
        assert_eq!(line.last().map(|(slot, _)| *slot), Some(ChipSlot::Overflow));
        assert_eq!(widths.len() - chips.len(), 5);
    }

    #[test]
    fn a_wide_line_shows_more_than_a_narrow_one() {
        let widths = [36, 36, 36, 36, 36, 36, 36, 36];
        let narrow = chip_indexes(&pack_chip_line(&widths, 36, CHIP_SPACING, 40));
        let mid = chip_indexes(&pack_chip_line(&widths, 90, CHIP_SPACING, 40));
        let wide = chip_indexes(&pack_chip_line(&widths, 400, CHIP_SPACING, 40));
        assert!(narrow.is_empty());
        assert_eq!(mid, vec![0]);
        assert_eq!(wide, (0..widths.len()).collect::<Vec<_>>());
        assert!(wide.len() > mid.len());
    }

    #[test]
    fn a_long_chip_shrinks_on_the_same_line() {
        let alone = pack_chip_line(&[500], 120, CHIP_SPACING, 30);
        assert_eq!(alone, vec![(ChipSlot::Chip(0), 120)]);
        let line = pack_chip_line(&[500, 40], 120, CHIP_SPACING, 30);
        assert_eq!(
            line,
            vec![(ChipSlot::Chip(0), 84), (ChipSlot::Overflow, 30)]
        );
        assert!(line.iter().all(|(_, width)| *width <= 120));
    }

    #[test]
    fn every_group_is_either_visible_or_in_the_overflow_suffix() {
        let widths = [30, 80, 30, 90, 30, 70, 30, 60];
        for line_width in [40, 80, 120, 200, 360, 600] {
            assert_single_prefix(&widths, line_width, 48);
        }
    }

    fn sample(name: &str) -> GroupMark {
        GroupMark {
            icon: "lumen-bed-symbolic".into(),
            name: name.into(),
        }
    }

    fn sample_icon(name: &str, icon: &str) -> GroupMark {
        GroupMark {
            icon: icon.into(),
            name: name.into(),
        }
    }

    fn assert_one_line(chips: &GroupChips) {
        let origins = visible_ys(chips);
        let max_y = origins.iter().copied().max().unwrap_or(0);
        assert!(
            max_y <= 8,
            "group chips wrapped onto another line: {origins:?}"
        );
    }

    fn row_height(chips: &GroupChips, width: i32) -> i32 {
        let (_, height, _, _) = chips.measure(gtk::Orientation::Vertical, width);
        height
    }

    fn placed_bounds(widget: &gtk::Widget, target: &GroupChips) -> (i32, i32) {
        let bounds = widget
            .compute_bounds(target)
            .expect("chip bounds after allocation");
        (bounds.y().round() as i32, bounds.width().round() as i32)
    }

    fn visible_ys(chips: &GroupChips) -> Vec<i32> {
        let mut origins: Vec<i32> = chips
            .imp()
            .chips
            .borrow()
            .iter()
            .filter(|chip| chip.is_child_visible())
            .map(|chip| placed_bounds(chip, chips).0)
            .collect();
        if chips.overflow_visible() {
            if let Some(button) = chips.imp().overflow.get() {
                origins.push(placed_bounds(button.upcast_ref(), chips).0);
            }
        }
        origins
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
            let single = GroupChips::new();
            single.set_marks(&[sample("Room")]);
            let single_height = row_height(&single, 280);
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
                assert_eq!(row_height(&chips, needed.max(1)), single_height);
                assert_one_line(&chips);
            }
        });
    }

    #[test]
    fn narrow_cards_move_the_remaining_groups_into_the_popover() {
        with_gtk(|| {
            let names = [
                "Room", "Bed", "Desk", "Kitchen", "Bath", "Sun", "Hall", "Porch",
            ];
            let icons = [
                "lumen-bed-symbolic",
                "lumen-desk-symbolic",
                "lumen-sofa-symbolic",
                "lumen-kitchen-symbolic",
                "lumen-bath-symbolic",
                "lumen-sun-symbolic",
                "lumen-home-symbolic",
                "lumen-lamp-symbolic",
            ];
            let marks: Vec<_> = names
                .iter()
                .zip(icons)
                .map(|(name, icon)| sample_icon(name, icon))
                .collect();
            let chips = GroupChips::new();
            chips.set_marks(&marks);
            let widths = natural_widths(&chips.imp().chips.borrow());
            let reserve = chips.imp().overflow_reserve.get().max(1);
            let one = widths.first().copied().unwrap_or(80) + CHIP_SPACING + reserve;
            let narrow_height = row_height(&chips, one);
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
            let hidden_rows: Vec<(String, String)> = names
                .iter()
                .zip(icons)
                .skip(narrow_visible.len())
                .map(|(name, icon)| ((*icon).to_string(), (*name).to_string()))
                .collect();
            assert_eq!(chips.popover_rows(), hidden_rows);
            assert_one_line(&chips);

            let wide = widths.iter().sum::<i32>() + CHIP_SPACING * (widths.len() as i32) + 32;
            let wide_height = row_height(&chips, wide);
            chips.layout_to_width(wide);
            let (wide_visible, wide_hidden) = chips.placement();
            assert!(wide_visible.len() > narrow_visible.len());
            assert_eq!(wide_visible.len() + wide_hidden.len(), names.len());
            assert_eq!(narrow_height, wide_height);
            if wide_hidden.is_empty() {
                assert!(!chips.overflow_visible());
            } else {
                let rows: Vec<(String, String)> = names
                    .iter()
                    .zip(icons)
                    .skip(wide_visible.len())
                    .map(|(name, icon)| ((*icon).to_string(), (*name).to_string()))
                    .collect();
                assert_eq!(chips.popover_rows(), rows);
                assert_eq!(
                    chips.overflow_label_text(),
                    overflow_text(wide_hidden.len())
                );
            }
            assert_one_line(&chips);
        });
    }

    #[test]
    fn an_exceptionally_long_name_stays_reachable() {
        with_gtk(|| {
            load_chip_css();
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
                assert!(chips.popover_rows().iter().any(|(_, name)| name == long));
            }
            let single = GroupChips::new();
            single.set_marks(&[sample("Room")]);
            let width = widths.iter().copied().max().unwrap_or(120);
            assert_eq!(row_height(&chips, width), row_height(&single, width));
            assert_one_line(&chips);
            for chip in chips.imp().chips.borrow().iter() {
                if !chip.is_child_visible() {
                    continue;
                }
                let (_, natural, _, _) = chip.measure(gtk::Orientation::Horizontal, -1);
                let (_, placed_width) = placed_bounds(chip, &chips);
                assert!(placed_width <= natural);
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
            let widths = natural_widths(&chips.imp().chips.borrow());
            chips.layout_to_width(widths.iter().copied().max().unwrap_or(80));
            let (visible, hidden) = chips.placement();
            assert!(chips.overflow_visible());
            assert_eq!(chips.overflow_label_text(), overflow_text(hidden.len()));
            assert_eq!(visible.len() + hidden.len(), first.len());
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
    fn overflow_chip_popover_lists_only_hidden_groups() {
        with_gtk(|| {
            load_chip_css();
            let names = ["Room", "Bed", "Desk", "Kitchen"];
            let icons = [
                "lumen-bed-symbolic",
                "lumen-desk-symbolic",
                "lumen-sofa-symbolic",
                "lumen-kitchen-symbolic",
            ];
            let marks: Vec<_> = names
                .iter()
                .zip(icons)
                .map(|(name, icon)| sample_icon(name, icon))
                .collect();
            let chips = GroupChips::new();
            chips.set_marks(&marks);
            let widths = natural_widths(&chips.imp().chips.borrow());
            let reserve = chips.imp().overflow_reserve.get().max(1);
            let narrow = widths.first().copied().unwrap_or(80) + CHIP_SPACING + reserve;
            chips.layout_to_width(narrow);
            let (visible, hidden) = chips.placement();
            assert!(!visible.is_empty(), "visible {visible:?}");
            assert!(!hidden.is_empty(), "hidden {hidden:?} at {narrow}");
            let button = chips.imp().overflow.get().expect("overflow");
            assert!(button.has_css_class("group-overflow"));
            assert!(!button.property::<bool>("always-show-arrow"));
            assert!(overflow_has_chevron(&button));
            let popover = button.popover().expect("popover");
            assert_eq!(popover.position(), gtk::PositionType::Bottom);
            let rows = popover_chip_rows(&popover);
            assert!(!rows.is_empty());
            assert!(rows.iter().all(|(icon, name, wraps)| {
                icons.contains(&icon.as_str())
                    && hidden.iter().any(|hidden_name| hidden_name == name)
                    && *wraps
            }));
            assert!(rows.iter().all(|(_, name, _)| !visible.contains(name)));
            assert_eq!(chips.overflow_label_text(), overflow_text(hidden.len()));

            let window = adw::Window::new();
            window.set_content(Some(&chips));
            window.present();
            chips.layout_to_width(narrow);
            for _ in 0..6 {
                let _ = glib::MainContext::default().iteration(false);
            }
            chips.layout_to_width(narrow);

            chips.open_overflow_popover();
            for _ in 0..6 {
                let _ = glib::MainContext::default().iteration(false);
            }
            assert!(chips.overflow_popover_is_open());
            chips.close_overflow_popover();
            for _ in 0..4 {
                let _ = glib::MainContext::default().iteration(false);
            }
            assert!(!chips.overflow_popover_is_open());
            button.grab_focus();
            button.set_active(true);
            for _ in 0..6 {
                let _ = glib::MainContext::default().iteration(false);
            }
            assert!(
                button.is_active() && chips.overflow_popover_is_open(),
                "activating the overflow chip should open the hidden-group popover"
            );
            chips.close_overflow_popover();

            chips.arm_hover_open();
            assert!(chips.imp().hover_open.borrow().is_some());
            chips.note_overflow_click();
            assert!(chips.imp().hover_open.borrow().is_none());
            chips.open_overflow_popover();
            for _ in 0..4 {
                let _ = glib::MainContext::default().iteration(false);
            }
            chips.pointer_left_overflow();
            assert!(
                chips.imp().hover_close.borrow().is_some(),
                "leaving the chip should arm a close while the popover is open"
            );
            chips.cancel_hover_close();
            chips.imp().opened_at_ms.set(0);
            chips.pointer_left_overflow();
            assert!(chips.imp().hover_close.borrow().is_some());
            chips.pointer_entered_popover();
            assert!(chips.imp().hover_close.borrow().is_none());
            chips.pointer_left_popover();
            assert!(chips.imp().hover_close.borrow().is_some());
            chips.cancel_hover_close();
            chips.close_overflow_popover();

            let next = vec![sample_icon("Porch", "lumen-sun-symbolic")];
            chips.set_marks(&next);
            let wide = natural_widths(&chips.imp().chips.borrow())
                .iter()
                .sum::<i32>()
                + 16;
            chips.layout_to_width(wide);
            assert!(chips.popover_rows().is_empty());
            window.close();
        });
    }

    fn overflow_has_chevron(button: &gtk::MenuButton) -> bool {
        let Some(child) = button.child() else {
            return false;
        };
        widget_has_icon(&child, "pan-down-symbolic")
    }

    fn widget_has_icon(widget: &gtk::Widget, icon_name: &str) -> bool {
        if widget
            .downcast_ref::<gtk::Image>()
            .and_then(|image| image.icon_name())
            .is_some_and(|name| name == icon_name)
        {
            return true;
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if widget_has_icon(&current, icon_name) {
                return true;
            }
            child = current.next_sibling();
        }
        false
    }

    fn popover_chip_rows(popover: &gtk::Popover) -> Vec<(String, String, bool)> {
        let Some(child) = popover.child() else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        collect_chip_rows(&child, &mut rows);
        rows
    }

    fn collect_chip_rows(widget: &gtk::Widget, rows: &mut Vec<(String, String, bool)>) {
        if widget.has_css_class("group-chip") {
            let icon = widget
                .first_child()
                .and_then(|child| child.downcast::<gtk::Image>().ok())
                .and_then(|icon| icon.icon_name())
                .unwrap_or_default()
                .to_string();
            let label = widget
                .last_child()
                .and_then(|child| child.downcast::<gtk::Label>().ok());
            if let Some(label) = label {
                rows.push((
                    icon,
                    label.text().to_string(),
                    label.property::<bool>("wrap"),
                ));
                return;
            }
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            collect_chip_rows(&current, rows);
            child = current.next_sibling();
        }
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
