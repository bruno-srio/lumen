use super::group_chips::GroupChips;
use super::{ColorPopover, TintChoice};
use crate::commands::{card_menu_sections, parse_sleep_minutes};
use crate::model::DeviceObject;
use crate::store::{groups_containing, StoredGroup};
use adw::prelude::*;
use gettextrs::gettext;
use glib::subclass::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use yeelight::EffectPreset;

pub struct CardHooks {
    pub rename: Box<dyn Fn()>,
    pub details: Box<dyn Fn()>,
    pub power: Box<dyn Fn(bool)>,
    pub brightness: Box<dyn Fn(u8)>,
    pub tint: Box<dyn Fn(TintChoice)>,
    pub effect: Box<dyn Fn(EffectPreset)>,
    pub stop_effect: Box<dyn Fn()>,
    pub sleep: Box<dyn Fn(Option<u32>)>,
    pub save_preset: Box<dyn Fn(TintChoice)>,
    pub remove_preset: Box<dyn Fn(usize)>,
    pub presets: Box<dyn Fn() -> Vec<(String, TintChoice)>>,
}

mod imp {
    use super::*;

    #[derive(Default, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/bruno_srio/Lumen/device_card.ui")]
    pub struct DeviceCard {
        #[template_child]
        pub color_dot: TemplateChild<gtk::DrawingArea>,
        #[template_child]
        pub name_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub groups_row: TemplateChild<gtk::Box>,
        #[template_child]
        pub groups_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub status_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub power_switch: TemplateChild<gtk::Switch>,
        #[template_child]
        pub brightness_row: TemplateChild<gtk::Box>,
        #[template_child]
        pub brightness_scale: TemplateChild<gtk::Scale>,
        #[template_child]
        pub color_button: TemplateChild<gtk::MenuButton>,
        #[template_child]
        pub card_menu: TemplateChild<gtk::MenuButton>,
        pub dot: Rc<Cell<(u8, u8, u8)>>,
        pub chips: OnceCell<GroupChips>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for DeviceCard {
        const NAME: &'static str = "LumenDeviceCard";
        type Type = super::DeviceCard;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for DeviceCard {
        fn constructed(&self) {
            self.parent_constructed();
            let chips = super::GroupChips::new();
            chips.set_hexpand(true);
            chips.set_halign(gtk::Align::Fill);
            chips.set_valign(gtk::Align::Center);
            self.groups_row.append(&chips);
            let label = self.groups_label.get();
            chips.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
            self.chips.set(chips).expect("group chips");
        }
    }

    impl WidgetImpl for DeviceCard {}
    impl BoxImpl for DeviceCard {}
}

glib::wrapper! {
    pub struct DeviceCard(ObjectSubclass<imp::DeviceCard>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl DeviceCard {
    pub fn new(device: &DeviceObject, hooks: CardHooks) -> Self {
        let card: Self = glib::Object::new();
        card.set_widget_name(&device.device_id());
        let CardHooks {
            rename,
            details,
            effect,
            stop_effect,
            sleep,
            power,
            brightness,
            tint,
            save_preset,
            remove_preset,
            presets,
        } = hooks;
        card.install_actions(device, rename, details, effect, stop_effect, sleep);
        card.bind(
            device,
            power,
            brightness,
            tint,
            save_preset,
            remove_preset,
            presets,
        );
        card
    }

    pub fn device_id(&self) -> String {
        self.widget_name().to_string()
    }

    /// Replace the group chips from the saved groups. Membership is not cached on the card.
    pub fn set_groups(&self, groups: &[StoredGroup]) {
        let marks = groups_containing(groups, &self.device_id());
        let imp = self.imp();
        let chips = imp.chips.get().expect("group chips");
        if marks.is_empty() {
            imp.groups_row.set_visible(false);
            imp.groups_row.set_tooltip_text(None);
            imp.groups_label.set_tooltip_text(None);
            imp.groups_row
                .update_property(&[gtk::accessible::Property::Description("")]);
            chips.set_marks(&[]);
            return;
        }
        let description = marks
            .iter()
            .map(|mark| mark.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        imp.groups_row.set_visible(true);
        imp.groups_row.set_tooltip_text(None);
        imp.groups_label.set_tooltip_text(None);
        imp.groups_row
            .update_property(&[gtk::accessible::Property::Description(&description)]);
        chips.set_marks(&marks);
    }

    fn bind(
        &self,
        device: &DeviceObject,
        on_power: Box<dyn Fn(bool)>,
        on_brightness: Box<dyn Fn(u8)>,
        on_tint: Box<dyn Fn(TintChoice)>,
        on_save: Box<dyn Fn(TintChoice)>,
        on_remove: Box<dyn Fn(usize)>,
        presets: Box<dyn Fn() -> Vec<(String, TintChoice)>>,
    ) {
        let imp = self.imp();
        device
            .bind_property("name", &imp.name_label.get(), "label")
            .sync_create()
            .build();
        device
            .bind_property("status-text", &imp.status_label.get(), "label")
            .sync_create()
            .build();
        device
            .bind_property("power-enabled", &imp.power_switch.get(), "sensitive")
            .sync_create()
            .build();
        device
            .bind_property("has-brightness", &imp.brightness_row.get(), "visible")
            .sync_create()
            .build();
        device
            .bind_property("brightness-enabled", &imp.brightness_row.get(), "sensitive")
            .sync_create()
            .build();
        device
            .bind_property("has-tint", &imp.color_button.get(), "visible")
            .sync_create()
            .build();
        device
            .bind_property("tint-enabled", &imp.color_button.get(), "sensitive")
            .sync_create()
            .build();

        imp.power_switch.set_active(device.power());
        imp.brightness_scale.set_range(1.0, 100.0);
        let initial = f64::from(device.brightness().clamp(1, 100));
        imp.brightness_scale.set_value(initial);

        let dot = imp.dot.clone();
        imp.color_dot
            .set_draw_func(move |_area, context, width, height| {
                let (red, green, blue) = dot.get();
                context.set_source_rgb(
                    f64::from(red) / 255.0,
                    f64::from(green) / 255.0,
                    f64::from(blue) / 255.0,
                );
                let radius = f64::from(width.min(height)) / 2.0;
                context.arc(
                    f64::from(width) / 2.0,
                    f64::from(height) / 2.0,
                    radius,
                    0.0,
                    std::f64::consts::TAU,
                );
                let _ = context.fill();
            });

        let card = self.downgrade();
        let device_weak = device.downgrade();
        let refresh: Rc<dyn Fn()> = Rc::new(move || {
            let (Some(card), Some(device)) = (card.upgrade(), device_weak.upgrade()) else {
                return;
            };
            card.sync_visuals(&device);
        });
        refresh();
        for property in [
            "power",
            "brightness",
            "hue",
            "saturation",
            "rgb",
            "online",
            "name",
            "has-color",
            "has-temperature",
            "color-mode",
            "color-temperature",
            "status-text",
        ] {
            let refresh = refresh.clone();
            device.connect_notify_local(Some(property), move |_, _| refresh());
        }

        let device_for_switch = device.downgrade();
        imp.power_switch.connect_state_set(move |_, on| {
            if let Some(device) = device_for_switch.upgrade() {
                if device.power() != on {
                    device.user_power(on);
                    on_power(on);
                }
            }
            glib::Propagation::Proceed
        });

        let device_for_scale = device.downgrade();
        imp.brightness_scale
            .connect_change_value(move |scale, _, value| {
                let value = value.clamp(1.0, 100.0);
                scale.set_value(value);
                if let Some(device) = device_for_scale.upgrade() {
                    let brightness = value.round() as u8;
                    device.user_brightness(brightness);
                    on_brightness(brightness);
                }
                glib::Propagation::Stop
            });

        let popover = ColorPopover::new();
        let device_for_color = device.downgrade();
        popover.connect_selected(move |choice| {
            if let Some(device) = device_for_color.upgrade() {
                match choice {
                    TintChoice::Hsv { hue, sat } => device.user_color(hue, sat),
                    TintChoice::Temperature(kelvin) => device.user_temperature(kelvin),
                }
                on_tint(choice);
            }
        });
        let popover_for_save = popover.downgrade();
        let presets = Rc::new(presets);
        let presets_for_save = presets.clone();
        popover.connect_save(move |choice| {
            on_save(choice);
            if let Some(popover) = popover_for_save.upgrade() {
                popover.set_saved(presets_for_save.as_ref()());
            }
        });
        let popover_for_remove = popover.downgrade();
        let presets_for_remove = presets.clone();
        popover.connect_remove_saved(move |index| {
            on_remove(index);
            if let Some(popover) = popover_for_remove.upgrade() {
                popover.set_saved(presets_for_remove.as_ref()());
            }
        });
        let device_for_show = device.downgrade();
        let popover_for_show = popover.downgrade();
        let presets_for_show = presets;
        popover.connect_show(move |_| {
            if let (Some(popover), Some(device)) =
                (popover_for_show.upgrade(), device_for_show.upgrade())
            {
                popover.set_capabilities(
                    device.has_color(),
                    device.has_temperature(),
                    f64::from(device.ct_min()),
                    f64::from(device.ct_max().max(device.ct_min())),
                );
                popover.set_color(device.hue() as u16, device.saturation() as u8);
                popover.set_temperature(device.color_temperature());
                popover.set_saved(presets_for_show.as_ref()());
            }
        });
        imp.color_button.set_popover(Some(&popover));

        let switch = imp.power_switch.clone();
        device.connect_power_notify(move |device| {
            if switch.is_active() != device.power() {
                switch.set_active(device.power());
            }
        });
        let scale = imp.brightness_scale.clone();
        device.connect_brightness_notify(move |device| {
            let value = f64::from(device.brightness().clamp(1, 100));
            if (scale.value() - value).abs() > 0.5 {
                scale.set_value(value);
            }
        });
    }

    fn sync_visuals(&self, device: &DeviceObject) {
        self.imp().dot.set(indicator(device));
        self.imp().color_dot.queue_draw();
        if device.online() {
            self.remove_css_class("unavailable");
        } else {
            self.add_css_class("unavailable");
        }
        let name = device.name();
        self.update_property(&[gtk::accessible::Property::Label(&format!(
            "{name}, {}",
            device.status_text()
        ))]);
        let brightness = gettext("Brightness");
        let power = gettext("Power");
        self.imp()
            .brightness_scale
            .update_property(&[gtk::accessible::Property::Label(&format!(
                "{brightness}, {name}"
            ))]);
        self.imp()
            .power_switch
            .update_property(&[gtk::accessible::Property::Label(&format!(
                "{power}, {name}"
            ))]);
    }

    fn install_actions(
        &self,
        device: &DeviceObject,
        on_rename: Box<dyn Fn()>,
        on_details: Box<dyn Fn()>,
        on_effect: Box<dyn Fn(EffectPreset)>,
        on_stop_effect: Box<dyn Fn()>,
        on_sleep: Box<dyn Fn(Option<u32>)>,
    ) {
        let refresh_menu = {
            let card = self.clone();
            let device = device.clone();
            Rc::new(move || {
                card.imp()
                    .card_menu
                    .set_menu_model(Some(&card_menu(&device)));
            })
        };
        refresh_menu();
        for property in ["has-timer", "has-effects", "has-color", "flowing"] {
            let refresh_menu = refresh_menu.clone();
            device.connect_notify_local(Some(property), move |_, _| refresh_menu());
        }

        let group = gio::SimpleActionGroup::new();
        let on_effect = Rc::new(on_effect);
        for (name, preset, needs_color) in [
            ("candle", EffectPreset::Candle, false),
            ("sunrise", EffectPreset::Sunrise, false),
            ("color-loop", EffectPreset::ColorLoop, true),
        ] {
            let action = gio::SimpleAction::new(name, None);
            let callback = on_effect.clone();
            action.connect_activate(move |_, _| callback.as_ref()(preset));
            let allowed = device.has_effects() && (!needs_color || device.has_color());
            action.set_enabled(allowed);
            let action_for_notify = action.clone();
            device.connect_notify_local(Some("has-effects"), move |device, _| {
                action_for_notify.set_enabled(device.has_effects());
            });
            group.add_action(&action);
        }
        let stop = gio::SimpleAction::new("stop-effect", None);
        let refresh_stop: Rc<dyn Fn()> = {
            let action = stop.clone();
            let device = device.clone();
            Rc::new(move || action.set_enabled(device.has_effects() && device.flowing()))
        };
        refresh_stop.as_ref()();
        stop.connect_activate(move |_, _| on_stop_effect());
        for property in ["has-effects", "flowing"] {
            let refresh_stop = refresh_stop.clone();
            device.connect_notify_local(Some(property), move |_, _| refresh_stop.as_ref()());
        }
        group.add_action(&stop);

        let on_sleep = Rc::new(on_sleep);
        for (name, minutes) in [
            ("sleep-15", Some(15u32)),
            ("sleep-30", Some(30)),
            ("sleep-60", Some(60)),
            ("sleep-cancel", None),
        ] {
            let action = gio::SimpleAction::new(name, None);
            action.set_enabled(device.has_timer());
            let on_sleep = on_sleep.clone();
            action.connect_activate(move |_, _| on_sleep.as_ref()(minutes));
            let action_for_notify = action.clone();
            device.connect_notify_local(Some("has-timer"), move |device, _| {
                action_for_notify.set_enabled(device.has_timer());
            });
            group.add_action(&action);
        }

        let custom = gio::SimpleAction::new("sleep-custom", None);
        custom.set_enabled(device.has_timer());
        let on_sleep = on_sleep.clone();
        let card = self.clone();
        custom.connect_activate(move |_, _| {
            let on_sleep = on_sleep.clone();
            present_custom_sleep(&card, move |minutes| on_sleep(Some(minutes)));
        });
        let action_for_notify = custom.clone();
        device.connect_notify_local(Some("has-timer"), move |device, _| {
            action_for_notify.set_enabled(device.has_timer());
        });
        group.add_action(&custom);

        let rename = gio::SimpleAction::new("rename", None);
        rename.connect_activate(move |_, _| on_rename());
        group.add_action(&rename);
        let details = gio::SimpleAction::new("details", None);
        details.connect_activate(move |_, _| on_details());
        group.add_action(&details);
        self.insert_action_group("card", Some(&group));
    }

    pub fn activate_rename(&self) {
        let _ = self.activate_action("card.rename", None);
    }
}

fn card_menu(device: &DeviceObject) -> gio::Menu {
    let sections = card_menu_sections(
        device.has_effects(),
        device.has_color(),
        device.flowing(),
        device.has_timer(),
    );
    let menu = gio::Menu::new();
    if sections.effects {
        let effects = gio::Menu::new();
        effects.append(Some(&gettext("Candle")), Some("card.candle"));
        effects.append(Some(&gettext("Sunrise")), Some("card.sunrise"));
        if sections.color_loop {
            effects.append(Some(&gettext("Color Loop")), Some("card.color-loop"));
        }
        if sections.stop_effect {
            effects.append(Some(&gettext("Stop Effect")), Some("card.stop-effect"));
        }
        menu.append_submenu(Some(&gettext("Effects")), &effects);
    }
    if sections.sleep_timer {
        let sleep = gio::Menu::new();
        sleep.append(Some(&gettext("15 minutes")), Some("card.sleep-15"));
        sleep.append(Some(&gettext("30 minutes")), Some("card.sleep-30"));
        sleep.append(Some(&gettext("60 minutes")), Some("card.sleep-60"));
        sleep.append(Some(&gettext("Custom…")), Some("card.sleep-custom"));
        sleep.append(Some(&gettext("Cancel Timer")), Some("card.sleep-cancel"));
        menu.append_submenu(Some(&gettext("Sleep Timer")), &sleep);
    }
    menu.append(Some(&gettext("Rename…")), Some("card.rename"));
    menu.append(Some(&gettext("Device Details")), Some("card.details"));
    menu
}

fn present_custom_sleep(parent: &impl IsA<gtk::Widget>, on_confirm: impl Fn(u32) + 'static) {
    let dialog = adw::AlertDialog::new(
        Some(&gettext("Custom Timer")),
        Some(&gettext(
            "Choose how many minutes until the light turns off.",
        )),
    );
    let minutes = adw::SpinRow::with_range(1.0, 720.0, 1.0);
    minutes.set_digits(0);
    minutes.set_value(15.0);
    minutes.set_climb_rate(0.0);
    minutes.set_title(&gettext("Minutes"));
    dialog.set_extra_child(Some(&minutes));
    dialog.add_response("cancel", &gettext("Cancel"));
    dialog.add_response("set", &gettext("Set Timer"));
    dialog.set_response_appearance("set", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("set"));
    dialog.set_close_response("cancel");
    sync_sleep_response(&dialog, &minutes);

    let submitted = Rc::new(Cell::new(false));
    let minutes_for_change = minutes.clone();
    let dialog_for_change = dialog.clone();
    minutes.connect_changed(move |_| {
        sync_sleep_response(&dialog_for_change, &minutes_for_change);
    });

    let hold = SleepHold::new(minutes.clone());
    attach_sleep_hold_buttons(&minutes, &hold);
    let hold_for_keys = hold.clone();
    let dialog_for_keys = dialog.clone();
    let submitted_for_keys = submitted.clone();
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, key, _, state| {
        handle_sleep_timer_key(
            &dialog_for_keys,
            &hold_for_keys,
            &submitted_for_keys,
            key,
            state,
        )
    });
    let hold_for_release = hold.clone();
    keys.connect_key_released(move |_, key, _, _| {
        hold_for_release.release_key(key);
    });
    minutes.add_controller(keys);

    let hold_for_close = hold.clone();
    dialog.connect_closed(move |_| {
        hold_for_close.stop();
    });
    let hold_for_unmap = hold.clone();
    minutes.connect_unmap(move |_| {
        hold_for_unmap.stop();
    });
    if let Some(spin) = sleep_spin_button(&minutes) {
        if let Some(text) = spin.delegate() {
            let hold_for_focus = hold.clone();
            text.connect_has_focus_notify(move |text| {
                if !text.has_focus() {
                    hold_for_focus.stop_keyboard();
                }
            });
        }
    }

    let minutes_for_response = minutes.clone();
    dialog.connect_response(None, move |_, response| {
        if response != "set" || submitted.replace(true) {
            return;
        }
        if let Some(value) = displayed_sleep_minutes(&minutes_for_response) {
            on_confirm(value);
        }
    });
    dialog.present(Some(parent));
    let minutes_for_focus = minutes.clone();
    glib::idle_add_local_once(move || {
        minutes_for_focus.grab_focus();
    });
}

fn sleep_spin_button(minutes: &adw::SpinRow) -> Option<gtk::SpinButton> {
    minutes
        .delegate()
        .and_then(|delegate| delegate.downcast::<gtk::SpinButton>().ok())
}

fn displayed_sleep_minutes(minutes: &adw::SpinRow) -> Option<u32> {
    parse_sleep_minutes(minutes.text().as_str())
}

fn sync_sleep_response(dialog: &adw::AlertDialog, minutes: &adw::SpinRow) {
    dialog.set_response_enabled("set", displayed_sleep_minutes(minutes).is_some());
}

fn adjust_sleep_minutes(minutes: &adw::SpinRow, forward: bool) {
    minutes.update();
    if let Some(spin) = sleep_spin_button(minutes) {
        let direction = if forward {
            gtk::SpinType::StepForward
        } else {
            gtk::SpinType::StepBackward
        };
        spin.spin(direction, 1.0);
    }
    minutes.grab_focus();
}

fn confirm_sleep_timer(dialog: &adw::AlertDialog, minutes: &adw::SpinRow, submitted: &Cell<bool>) {
    if submitted.get() {
        return;
    }
    if displayed_sleep_minutes(minutes).is_none() {
        minutes.update();
        sync_sleep_response(dialog, minutes);
        minutes.grab_focus();
        return;
    }
    minutes.update();
    if let Some(button) = dialog
        .default_widget()
        .and_then(|widget| widget.downcast::<gtk::Button>().ok())
    {
        button.emit_clicked();
    }
}

const HOLD_DELAY_MS: u64 = 400;
const HOLD_INTERVAL_START_MS: u64 = 150;
const HOLD_INTERVAL_MIN_MS: u64 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HoldInput {
    Keyboard,
    Mouse,
}

struct SleepHold {
    minutes: adw::SpinRow,
    direction: Cell<Option<bool>>,
    input: Cell<Option<HoldInput>>,
    source: RefCell<Option<glib::SourceId>>,
    repeats: Cell<u32>,
}

impl SleepHold {
    fn new(minutes: adw::SpinRow) -> Rc<Self> {
        Rc::new(Self {
            minutes,
            direction: Cell::new(None),
            input: Cell::new(None),
            source: RefCell::new(None),
            repeats: Cell::new(0),
        })
    }

    fn press(self: &Rc<Self>, forward: bool, input: HoldInput) {
        if self.direction.get() == Some(forward) && self.input.get() == Some(input) {
            return;
        }
        self.stop();
        self.direction.set(Some(forward));
        self.input.set(Some(input));
        self.repeats.set(0);
        let before = self.minutes.value();
        adjust_sleep_minutes(&self.minutes, forward);
        if (self.minutes.value() - before).abs() < f64::EPSILON {
            self.stop();
            return;
        }
        self.schedule(Duration::from_millis(HOLD_DELAY_MS));
    }

    fn release_key(&self, key: gdk::Key) {
        let Some(forward) = sleep_key_direction(key) else {
            return;
        };
        if self.input.get() == Some(HoldInput::Keyboard) && self.direction.get() == Some(forward) {
            self.stop();
        }
    }

    fn stop_keyboard(&self) {
        if self.input.get() == Some(HoldInput::Keyboard) {
            self.stop();
        }
    }

    fn stop(&self) {
        self.direction.set(None);
        self.input.set(None);
        self.repeats.set(0);
        if let Some(source) = self.source.borrow_mut().take() {
            source.remove();
        }
    }

    fn schedule(self: &Rc<Self>, delay: Duration) {
        let hold = Rc::clone(self);
        let source = glib::timeout_add_local(delay, move || {
            hold.tick();
            glib::ControlFlow::Break
        });
        *self.source.borrow_mut() = Some(source);
    }

    fn tick(self: &Rc<Self>) {
        self.source.borrow_mut().take();
        let Some(forward) = self.direction.get() else {
            return;
        };
        let before = self.minutes.value();
        adjust_sleep_minutes(&self.minutes, forward);
        if (self.minutes.value() - before).abs() < f64::EPSILON {
            self.stop();
            return;
        }
        let repeats = self.repeats.get();
        self.repeats.set(repeats.saturating_add(1));
        self.schedule(hold_repeat_interval(repeats));
    }
}

impl Drop for SleepHold {
    fn drop(&mut self) {
        if let Some(source) = self.source.borrow_mut().take() {
            source.remove();
        }
    }
}

fn hold_repeat_interval(repeats: u32) -> Duration {
    let span = (HOLD_INTERVAL_START_MS - HOLD_INTERVAL_MIN_MS) as f64;
    let factor = 0.82f64.powi(repeats as i32);
    let millis = (HOLD_INTERVAL_MIN_MS as f64 + span * factor).round() as u64;
    Duration::from_millis(millis.max(HOLD_INTERVAL_MIN_MS))
}

fn sleep_key_direction(key: gdk::Key) -> Option<bool> {
    match key {
        gdk::Key::plus | gdk::Key::KP_Add => Some(true),
        gdk::Key::minus | gdk::Key::KP_Subtract => Some(false),
        _ => None,
    }
}

fn sleep_step_buttons(minutes: &adw::SpinRow) -> (Option<gtk::Button>, Option<gtk::Button>) {
    let Some(spin) = sleep_spin_button(minutes) else {
        return (None, None);
    };
    let mut down = None;
    let mut up = None;
    let mut child = spin.first_child();
    while let Some(widget) = child {
        let next = widget.next_sibling();
        if let Ok(button) = widget.downcast::<gtk::Button>() {
            if button.has_css_class("down") {
                down = Some(button);
            } else if button.has_css_class("up") {
                up = Some(button);
            }
        }
        child = next;
    }
    (down, up)
}

fn attach_sleep_hold_buttons(minutes: &adw::SpinRow, hold: &Rc<SleepHold>) {
    let (down, up) = sleep_step_buttons(minutes);
    if let Some(button) = down {
        attach_sleep_hold_button(&button, hold, false);
    }
    if let Some(button) = up {
        attach_sleep_hold_button(&button, hold, true);
    }
}

fn attach_sleep_hold_button(button: &gtk::Button, hold: &Rc<SleepHold>, forward: bool) {
    let click = gtk::GestureClick::new();
    click.set_button(1);
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    let hold_for_press = hold.clone();
    click.connect_pressed(move |gesture, _, _, _| {
        gesture.set_state(gtk::EventSequenceState::Claimed);
        hold_for_press.press(forward, HoldInput::Mouse);
    });
    let hold_for_release = hold.clone();
    click.connect_released(move |_, _, _, _| {
        hold_for_release.stop();
    });
    let hold_for_cancel = hold.clone();
    click.connect_cancel(move |_, _| {
        hold_for_cancel.stop();
    });
    button.add_controller(click);
}

fn handle_sleep_timer_key(
    dialog: &adw::AlertDialog,
    hold: &Rc<SleepHold>,
    submitted: &Cell<bool>,
    key: gdk::Key,
    state: gdk::ModifierType,
) -> glib::Propagation {
    if state.intersects(
        gdk::ModifierType::CONTROL_MASK
            | gdk::ModifierType::ALT_MASK
            | gdk::ModifierType::SUPER_MASK,
    ) {
        return glib::Propagation::Proceed;
    }
    if let Some(forward) = sleep_key_direction(key) {
        hold.press(forward, HoldInput::Keyboard);
        return glib::Propagation::Stop;
    }
    match key {
        gdk::Key::Return | gdk::Key::KP_Enter => {
            hold.stop();
            confirm_sleep_timer(dialog, &hold.minutes, submitted);
            glib::Propagation::Stop
        }
        _ => glib::Propagation::Proceed,
    }
}

fn indicator(device: &DeviceObject) -> (u8, u8, u8) {
    if !device.online() || !device.power() {
        return (136, 136, 136);
    }
    if device.color_mode() == 2 || (!device.has_color() && device.has_temperature()) {
        let kelvin = device.color_temperature().clamp(1000, 20000);
        let rgb = yeelight::ct_to_rgb(kelvin);
        return (rgb.r, rgb.g, rgb.b);
    }
    if device.has_color() {
        let rgb = if device.saturation() > 0 || device.hue() > 0 {
            yeelight::hs_to_rgb(device.hue() as u16, device.saturation() as u8)
        } else {
            yeelight::Rgb::from_u32(device.rgb())
        };
        return (rgb.r, rgb.g, rgb.b);
    }
    (255, 214, 140)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gtk_tests::{ensure_resources, with_gtk};
    use crate::store::StoredGroup;

    fn idle_hooks() -> CardHooks {
        CardHooks {
            rename: Box::new(|| {}),
            details: Box::new(|| {}),
            power: Box::new(|_| {}),
            brightness: Box::new(|_| {}),
            tint: Box::new(|_| {}),
            effect: Box::new(|_| {}),
            stop_effect: Box::new(|| {}),
            sleep: Box::new(|_| {}),
            save_preset: Box::new(|_| {}),
            remove_preset: Box::new(|_| {}),
            presets: Box::new(Vec::new),
        }
    }

    fn group(id: &str, name: &str, members: &[&str]) -> StoredGroup {
        StoredGroup {
            id: id.into(),
            name: name.into(),
            members: members.iter().map(|member| (*member).to_string()).collect(),
            icon: "lumen-bed-symbolic".into(),
        }
    }

    #[test]
    fn devices_without_groups_omit_the_groups_row() {
        with_gtk(|| {
            ensure_resources();
            let device = DeviceObject::new("0x1");
            let card = DeviceCard::new(&device, idle_hooks());
            card.set_groups(&[]);
            assert!(!card.imp().groups_row.is_visible());

            card.set_groups(&[group("g1", "Room", &["0x2"])]);
            assert!(
                !card.imp().groups_row.is_visible(),
                "a group for another light must not show on this card"
            );

            card.set_groups(&[group("g1", "Room", &["0x1"]), group("g2", "Bed", &["0x1"])]);
            assert!(card.imp().groups_row.is_visible());
            assert_eq!(card.imp().groups_label.text(), "Groups:");
            assert!(card.imp().groups_label.tooltip_text().is_none());
            assert!(card.imp().groups_row.tooltip_text().is_none());
            assert_eq!(card.imp().groups_row.margin_top(), 4);

            card.set_groups(&[]);
            assert!(!card.imp().groups_row.is_visible());
            assert!(card.imp().power_switch.is_visible());
            assert!(card.imp().card_menu.is_visible());
            assert!(card.imp().name_label.is_visible());
        });
    }

    #[test]
    fn group_count_does_not_change_the_card_height() {
        with_gtk(|| {
            ensure_resources();
            crate::widgets::load_css();
            let device = DeviceObject::new("0x1");
            device.set_has_brightness(true);
            device.set_has_tint(true);
            let card = DeviceCard::new(&device, idle_hooks());
            card.set_groups(&[]);
            assert!(!card.imp().groups_row.is_visible());

            card.set_groups(&[group("g1", "Room", &["0x1"])]);
            assert!(card.imp().groups_row.is_visible());
            let (_, one_card, _, _) = card.measure(gtk::Orientation::Vertical, 320);
            let (_, one_row, _, _) = card
                .imp()
                .groups_row
                .measure(gtk::Orientation::Vertical, 240);

            let many: Vec<_> = (0..8)
                .map(|index| {
                    group(
                        &format!("g{index}"),
                        &format!("Room {index} with a longer membership name"),
                        &["0x1"],
                    )
                })
                .collect();
            card.set_groups(&many);
            let (_, many_card, _, _) = card.measure(gtk::Orientation::Vertical, 320);
            let (_, many_row, _, _) = card
                .imp()
                .groups_row
                .measure(gtk::Orientation::Vertical, 240);
            assert_eq!(one_card, many_card);
            assert_eq!(one_row, many_row);
            assert!(one_card > 0);
            assert!(card.imp().brightness_row.is_visible());
            assert!(card.imp().color_button.is_visible());
        });
    }

    fn sleep_row(value: f64) -> adw::SpinRow {
        let minutes = adw::SpinRow::with_range(1.0, 720.0, 1.0);
        minutes.set_digits(0);
        minutes.set_value(value);
        minutes
    }

    #[test]
    fn sleep_timer_plus_and_minus_use_the_spin_buttons() {
        with_gtk(|| {
            let minutes = sleep_row(15.0);
            adjust_sleep_minutes(&minutes, true);
            assert_eq!(minutes.value(), 16.0);
            adjust_sleep_minutes(&minutes, true);
            assert_eq!(minutes.value(), 17.0);
            adjust_sleep_minutes(&minutes, false);
            assert_eq!(minutes.value(), 16.0);
        });
    }

    #[test]
    fn sleep_timer_adjustment_commits_typed_text_first() {
        with_gtk(|| {
            let minutes = sleep_row(15.0);
            minutes.set_text("20");
            assert_eq!(minutes.value(), 15.0);
            adjust_sleep_minutes(&minutes, true);
            assert_eq!(minutes.value(), 21.0);
            assert_eq!(displayed_sleep_minutes(&minutes), Some(21));
        });
    }

    #[test]
    fn sleep_timer_adjustment_stops_at_the_limits() {
        with_gtk(|| {
            let minutes = sleep_row(1.0);
            adjust_sleep_minutes(&minutes, false);
            assert_eq!(minutes.value(), 1.0);
            minutes.set_value(720.0);
            adjust_sleep_minutes(&minutes, true);
            assert_eq!(minutes.value(), 720.0);
        });
    }

    #[test]
    fn sleep_timer_keys_adjust_confirm_and_ignore_other_shortcuts() {
        with_gtk(|| {
            let dialog = adw::AlertDialog::new(Some("Custom Timer"), None);
            let minutes = sleep_row(15.0);
            dialog.set_extra_child(Some(&minutes));
            dialog.add_response("cancel", "Cancel");
            dialog.add_response("set", "Set Timer");
            dialog.set_default_response(Some("set"));
            let window = adw::Window::new();
            window.present();
            dialog.present(Some(&window));
            for _ in 0..8 {
                let _ = glib::MainContext::default().iteration(false);
            }
            let hold = SleepHold::new(minutes.clone());
            let submitted = Rc::new(Cell::new(false));
            let confirmed = Rc::new(Cell::new(None));
            let confirmed_for_response = confirmed.clone();
            let minutes_for_response = minutes.clone();
            let submitted_for_response = submitted.clone();
            dialog.connect_response(None, move |_, response| {
                if response == "set" && !submitted_for_response.replace(true) {
                    confirmed_for_response.set(displayed_sleep_minutes(&minutes_for_response));
                }
            });

            assert_eq!(
                handle_sleep_timer_key(
                    &dialog,
                    &hold,
                    &submitted,
                    gdk::Key::plus,
                    gdk::ModifierType::empty(),
                ),
                glib::Propagation::Stop
            );
            assert_eq!(minutes.value(), 16.0);
            hold.release_key(gdk::Key::plus);
            assert_eq!(
                handle_sleep_timer_key(
                    &dialog,
                    &hold,
                    &submitted,
                    gdk::Key::minus,
                    gdk::ModifierType::empty(),
                ),
                glib::Propagation::Stop
            );
            assert_eq!(minutes.value(), 15.0);
            hold.release_key(gdk::Key::minus);
            adjust_sleep_minutes(&minutes, true);

            assert_eq!(
                handle_sleep_timer_key(
                    &dialog,
                    &hold,
                    &submitted,
                    gdk::Key::KP_Subtract,
                    gdk::ModifierType::empty(),
                ),
                glib::Propagation::Stop
            );
            assert_eq!(minutes.value(), 15.0);
            hold.release_key(gdk::Key::KP_Subtract);

            minutes.set_text("20");
            assert_eq!(
                handle_sleep_timer_key(
                    &dialog,
                    &hold,
                    &submitted,
                    gdk::Key::KP_Add,
                    gdk::ModifierType::empty(),
                ),
                glib::Propagation::Stop
            );
            assert_eq!(minutes.value(), 21.0);
            hold.release_key(gdk::Key::KP_Add);

            minutes.set_text("");
            confirm_sleep_timer(&dialog, &minutes, &submitted);
            assert!(!submitted.get());
            assert_eq!(confirmed.get(), None);

            minutes.set_text("18");
            assert_eq!(
                handle_sleep_timer_key(
                    &dialog,
                    &hold,
                    &submitted,
                    gdk::Key::Return,
                    gdk::ModifierType::empty(),
                ),
                glib::Propagation::Stop
            );
            for _ in 0..8 {
                let _ = glib::MainContext::default().iteration(false);
            }
            assert_eq!(confirmed.get(), Some(18));

            submitted.set(false);
            confirmed.set(None);
            minutes.set_value(18.0);
            dialog.present(Some(&window));
            for _ in 0..8 {
                let _ = glib::MainContext::default().iteration(false);
            }
            confirm_sleep_timer(&dialog, &minutes, &submitted);
            confirm_sleep_timer(&dialog, &minutes, &submitted);
            for _ in 0..8 {
                let _ = glib::MainContext::default().iteration(false);
            }
            assert_eq!(confirmed.get(), Some(18));
            assert!(submitted.get());

            assert_eq!(
                handle_sleep_timer_key(
                    &dialog,
                    &hold,
                    &submitted,
                    gdk::Key::plus,
                    gdk::ModifierType::CONTROL_MASK,
                ),
                glib::Propagation::Proceed
            );
        });
    }

    fn pump_for(duration: Duration) {
        let start = std::time::Instant::now();
        while start.elapsed() < duration {
            let _ = glib::MainContext::default().iteration(false);
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn sleep_timer_hold_repeats_and_stops_on_release() {
        with_gtk(|| {
            let minutes = sleep_row(15.0);
            let hold = SleepHold::new(minutes.clone());
            hold.press(true, HoldInput::Keyboard);
            assert_eq!(minutes.value(), 16.0);
            hold.press(true, HoldInput::Keyboard);
            assert_eq!(minutes.value(), 16.0, "key repeat must not double-step");
            pump_for(Duration::from_millis(200));
            assert_eq!(
                minutes.value(),
                16.0,
                "repeat should wait for the initial delay"
            );
            pump_for(Duration::from_millis(280));
            assert!(minutes.value() >= 17.0);
            let held = minutes.value();
            hold.release_key(gdk::Key::plus);
            pump_for(Duration::from_millis(250));
            assert_eq!(minutes.value(), held);
        });
    }

    #[test]
    fn sleep_timer_hold_accelerates_and_stops_at_the_limit() {
        with_gtk(|| {
            assert!(hold_repeat_interval(0) > hold_repeat_interval(4));
            assert_eq!(
                hold_repeat_interval(40),
                Duration::from_millis(HOLD_INTERVAL_MIN_MS)
            );

            let minutes = sleep_row(719.0);
            let hold = SleepHold::new(minutes.clone());
            hold.press(true, HoldInput::Mouse);
            assert_eq!(minutes.value(), 720.0);
            pump_for(Duration::from_millis(500));
            assert_eq!(minutes.value(), 720.0);
            hold.stop();

            minutes.set_value(2.0);
            hold.press(false, HoldInput::Keyboard);
            pump_for(Duration::from_millis(900));
            assert_eq!(minutes.value(), 1.0);
            hold.stop();
            pump_for(Duration::from_millis(200));
            assert_eq!(minutes.value(), 1.0);
        });
    }

    #[test]
    fn sleep_timer_spin_row_exposes_step_buttons() {
        with_gtk(|| {
            let minutes = sleep_row(15.0);
            let (down, up) = sleep_step_buttons(&minutes);
            assert!(down.is_some());
            assert!(up.is_some());
        });
    }

    #[test]
    fn sleep_timer_hold_stops_when_the_dialog_closes() {
        with_gtk(|| {
            let minutes = sleep_row(15.0);
            let hold = SleepHold::new(minutes.clone());
            hold.press(true, HoldInput::Keyboard);
            assert_eq!(minutes.value(), 16.0);
            hold.stop();
            pump_for(Duration::from_millis(500));
            assert_eq!(minutes.value(), 16.0);
        });
    }
}
