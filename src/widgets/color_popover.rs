use gdk::prelude::*;
use gettextrs::gettext;
use glib::subclass::prelude::*;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::{Cell, RefCell};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TintChoice {
    Hsv { hue: u16, sat: u8 },
    Temperature(u32),
}

type ColorCallback = Box<dyn Fn(TintChoice)>;
type RemoveCallback = Box<dyn Fn(usize)>;

mod imp {
    use super::*;

    #[derive(Default, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/bruno_srio/Lumen/color_popover.ui")]
    pub struct ColorPopover {
        #[template_child]
        pub swatches: TemplateChild<gtk::FlowBox>,
        #[template_child]
        pub hue_scale: TemplateChild<gtk::Scale>,
        #[template_child]
        pub sat_scale: TemplateChild<gtk::Scale>,
        #[template_child]
        pub custom_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub color_section: TemplateChild<gtk::Box>,
        #[template_child]
        pub white_section: TemplateChild<gtk::Box>,
        #[template_child]
        pub temperature_scale: TemplateChild<gtk::Scale>,
        #[template_child]
        pub saved_swatches: TemplateChild<gtk::FlowBox>,
        #[template_child]
        pub save_button: TemplateChild<gtk::Button>,
        pub updating: Cell<bool>,
        pub callback: RefCell<Option<ColorCallback>>,
        pub save_callback: RefCell<Option<ColorCallback>>,
        pub remove_callback: RefCell<Option<RemoveCallback>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ColorPopover {
        const NAME: &'static str = "LumenColorPopover";
        type Type = super::ColorPopover;
        type ParentType = gtk::Popover;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for ColorPopover {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            obj.populate_swatches();
            obj.connect_scales();
            obj.connect_custom();
            obj.connect_temperature();
            obj.wire_save();
            obj.wire_keyboard();
        }
    }
    impl WidgetImpl for ColorPopover {}
    impl PopoverImpl for ColorPopover {}
}

glib::wrapper! {
    pub struct ColorPopover(ObjectSubclass<imp::ColorPopover>)
        @extends gtk::Popover, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Native, gtk::ShortcutManager;
}

impl ColorPopover {
    pub fn new() -> Self {
        glib::Object::new()
    }

    pub fn connect_selected(&self, callback: impl Fn(TintChoice) + 'static) {
        self.imp().callback.replace(Some(Box::new(callback)));
    }

    pub fn connect_save(&self, callback: impl Fn(TintChoice) + 'static) {
        self.imp().save_callback.replace(Some(Box::new(callback)));
    }

    pub fn connect_remove_saved(&self, callback: impl Fn(usize) + 'static) {
        self.imp().remove_callback.replace(Some(Box::new(callback)));
    }

    pub fn set_capabilities(
        &self,
        has_color: bool,
        has_temperature: bool,
        ct_min: f64,
        ct_max: f64,
    ) {
        self.imp().color_section.set_visible(has_color);
        self.imp().white_section.set_visible(has_temperature);
        self.imp().temperature_scale.set_range(ct_min, ct_max);
    }

    pub fn set_saved(&self, saved: Vec<(String, TintChoice)>) {
        let flow = self.imp().saved_swatches.get();
        while let Some(child) = flow.first_child() {
            flow.remove(&child);
        }
        for (index, (name, choice)) in saved.into_iter().enumerate() {
            let button = gtk::Button::new();
            button.add_css_class("flat");
            button.add_css_class("saved-color");
            button.set_tooltip_text(Some(&name));
            let swatch = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            swatch.set_size_request(28, 28);
            swatch.add_css_class("color-swatch");
            let (red, green, blue) = choice_rgb(choice);
            let provider = gtk::CssProvider::new();
            provider.load_from_string(&format!(
                "box {{ background-color: rgb({red}, {green}, {blue}); border-radius: 14px; }}"
            ));
            #[allow(deprecated)]
            {
                swatch
                    .style_context()
                    .add_provider(&provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
            }
            button.set_child(Some(&swatch));
            let popover = self.downgrade();
            button.connect_clicked(move |_| {
                if let Some(popover) = popover.upgrade() {
                    popover.emit_choice(choice);
                }
            });
            let popover = self.downgrade();
            let gesture = gtk::GestureClick::new();
            gesture.set_button(3);
            gesture.connect_released(move |gesture, _, _, _| {
                if let Some(popover) = popover.upgrade() {
                    if let Some(callback) = popover.imp().remove_callback.borrow().as_ref() {
                        callback(index);
                    }
                }
                gesture.set_state(gtk::EventSequenceState::Claimed);
            });
            button.add_controller(gesture);
            let popover = self.downgrade();
            let long_press = gtk::GestureLongPress::new();
            long_press.connect_pressed(move |_, _, _| {
                if let Some(popover) = popover.upgrade() {
                    if let Some(callback) = popover.imp().remove_callback.borrow().as_ref() {
                        callback(index);
                    }
                }
            });
            button.add_controller(long_press);
            let popover = self.downgrade();
            let keys = gtk::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, _| {
                if key != gdk::Key::Delete && key != gdk::Key::BackSpace {
                    return glib::Propagation::Proceed;
                }
                if let Some(popover) = popover.upgrade() {
                    if let Some(callback) = popover.imp().remove_callback.borrow().as_ref() {
                        callback(index);
                    }
                }
                glib::Propagation::Stop
            });
            button.add_controller(keys);
            flow.append(&button);
        }
        skip_flow_child_focus(&flow);
    }

    fn wire_keyboard(&self) {
        for flow in [&self.imp().swatches, &self.imp().saved_swatches] {
            flow.connect_child_activated(|_, child| {
                activate_swatch_child(child);
            });
        }
        let popover = self.downgrade();
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed(move |_, key, _, _| {
            let Some(popover) = popover.upgrade() else {
                return glib::Propagation::Proceed;
            };
            handle_color_popover_key(&popover, key)
        });
        self.add_controller(keys);
    }

    pub fn set_temperature(&self, kelvin: u32) {
        let imp = self.imp();
        imp.updating.set(true);
        imp.temperature_scale.set_value(f64::from(kelvin));
        imp.updating.set(false);
    }

    pub fn set_color(&self, hue: u16, sat: u8) {
        let imp = self.imp();
        imp.updating.set(true);
        imp.hue_scale.set_value(f64::from(hue % 360));
        imp.sat_scale.set_value(f64::from(sat.min(100)));
        imp.updating.set(false);
    }

    fn emit_selected(&self) {
        if self.imp().updating.get() {
            return;
        }
        let hue = self.imp().hue_scale.value().round() as u16;
        let sat = self.imp().sat_scale.value().round() as u8;
        self.emit_choice(TintChoice::Hsv { hue, sat });
    }

    fn emit_choice(&self, choice: TintChoice) {
        if let Some(callback) = self.imp().callback.borrow().as_ref() {
            callback(choice);
        }
    }

    fn current_choice(&self) -> TintChoice {
        if self.imp().white_section.is_visible() && !self.imp().color_section.is_visible() {
            TintChoice::Temperature(self.imp().temperature_scale.value().round() as u32)
        } else {
            TintChoice::Hsv {
                hue: self.imp().hue_scale.value().round() as u16,
                sat: self.imp().sat_scale.value().round() as u8,
            }
        }
    }

    fn connect_temperature(&self) {
        let popover = self.downgrade();
        self.imp()
            .temperature_scale
            .connect_change_value(move |scale, _, value| {
                let Some(popover) = popover.upgrade() else {
                    return glib::Propagation::Proceed;
                };
                if popover.imp().updating.get() {
                    return glib::Propagation::Proceed;
                }
                let min = scale.adjustment().lower();
                let max = scale.adjustment().upper();
                let value = value.clamp(min, max);
                scale.set_value(value);
                popover.emit_choice(TintChoice::Temperature(value.round() as u32));
                glib::Propagation::Stop
            });
    }

    fn wire_save(&self) {
        let popover = self.downgrade();
        self.imp().save_button.connect_clicked(move |_| {
            let Some(popover) = popover.upgrade() else {
                return;
            };
            let choice = popover.current_choice();
            let imp = popover.imp();
            let borrowed = imp.save_callback.borrow();
            if let Some(callback) = borrowed.as_ref() {
                callback(choice);
            }
        });
    }

    fn populate_swatches(&self) {
        let flow = self.imp().swatches.clone();
        let presets = [
            (gettext("Red"), "swatch-red", 0, 100),
            (gettext("Orange"), "swatch-orange", 30, 100),
            (gettext("Yellow"), "swatch-yellow", 55, 100),
            (gettext("Green"), "swatch-green", 130, 100),
            (gettext("Cyan"), "swatch-cyan", 180, 100),
            (gettext("Blue"), "swatch-blue", 230, 100),
            (gettext("Purple"), "swatch-purple", 280, 100),
            (gettext("Pink"), "swatch-pink", 320, 70),
            (gettext("White"), "swatch-white", 0, 0),
        ];
        for (label, class_name, hue, sat) in presets {
            let button = gtk::Button::new();
            button.add_css_class("color-swatch");
            button.add_css_class(class_name);
            button.set_tooltip_text(Some(label.as_str()));
            button.set_accessible_role(gtk::AccessibleRole::Button);
            button.update_property(&[gtk::accessible::Property::Label(label.as_str())]);
            let popover = self.downgrade();
            let hue = hue as u16;
            let sat = sat as u8;
            button.connect_clicked(move |_| {
                let Some(popover) = popover.upgrade() else {
                    return;
                };
                popover.set_color(hue, sat);
                popover.emit_selected();
            });
            flow.append(&button);
        }
        skip_flow_child_focus(&flow);
    }

    fn connect_scales(&self) {
        for scale in [&self.imp().hue_scale, &self.imp().sat_scale] {
            let popover = self.downgrade();
            scale.connect_change_value(move |scale, _, value| {
                scale.set_value(value);
                if let Some(popover) = popover.upgrade() {
                    popover.emit_selected();
                }
                glib::Propagation::Stop
            });
        }
    }

    fn connect_custom(&self) {
        let popover = self.downgrade();
        self.imp().custom_button.connect_clicked(move |_| {
            let Some(popover) = popover.upgrade() else {
                return;
            };
            let hue = popover.imp().hue_scale.value().round() as u16;
            let sat = popover.imp().sat_scale.value().round() as u8;
            let rgb = yeelight::hs_to_rgb(hue, sat);
            let initial = gdk::RGBA::new(
                f32::from(rgb.r) / 255.0,
                f32::from(rgb.g) / 255.0,
                f32::from(rgb.b) / 255.0,
                1.0,
            );
            let dialog = gtk::ColorDialog::builder()
                .with_alpha(false)
                .title(gettext("Custom Color"))
                .modal(true)
                .build();
            let parent = popover.root().and_downcast::<gtk::Window>();
            let popover = popover.clone();
            attach_custom_color_dialog();
            dialog.choose_rgba(
                parent.as_ref(),
                Some(&initial),
                None::<&gio::Cancellable>,
                move |result| {
                    let Ok(color) = result else {
                        return;
                    };
                    let rgb = yeelight::Rgb::new(
                        (color.red() * 255.0).round() as u8,
                        (color.green() * 255.0).round() as u8,
                        (color.blue() * 255.0).round() as u8,
                    );
                    let (hue, sat) = yeelight::rgb_to_hs(rgb);
                    popover.set_color(hue, sat);
                    popover.emit_selected();
                },
            );
        });
    }
}

fn skip_flow_child_focus(flow: &gtk::FlowBox) {
    let mut child = flow.first_child();
    while let Some(widget) = child {
        let next = widget.next_sibling();
        if let Ok(flow_child) = widget.downcast::<gtk::FlowBoxChild>() {
            flow_child.set_focusable(false);
        }
        child = next;
    }
}

fn swatch_child_button(child: &gtk::FlowBoxChild) -> Option<gtk::Button> {
    child.child()?.downcast::<gtk::Button>().ok()
}

fn activate_swatch_child(child: &gtk::FlowBoxChild) {
    if let Some(button) = swatch_child_button(child) {
        button.emit_clicked();
    }
}

fn widget_is_focused(widget: &impl IsA<gtk::Widget>) -> bool {
    let widget = widget.as_ref();
    widget.has_focus()
        || widget.is_focus()
        || widget.state_flags().contains(gtk::StateFlags::FOCUSED)
}

fn focused_flow_child(flow: &gtk::FlowBox) -> Option<(usize, gtk::FlowBoxChild)> {
    let mut index = 0;
    let mut child = flow.first_child();
    while let Some(widget) = child {
        let next = widget.next_sibling();
        if let Ok(flow_child) = widget.downcast::<gtk::FlowBoxChild>() {
            let button_focused = swatch_child_button(&flow_child)
                .map(|button| widget_is_focused(&button))
                .unwrap_or(false);
            if widget_is_focused(&flow_child) || button_focused {
                return Some((index, flow_child));
            }
            index += 1;
        }
        child = next;
    }
    None
}

fn activate_focused_swatch(flow: &gtk::FlowBox) -> bool {
    let Some((_, child)) = focused_flow_child(flow) else {
        return false;
    };
    activate_swatch_child(&child);
    true
}

fn remove_focused_saved(popover: &ColorPopover) -> bool {
    let Some((index, _)) = focused_flow_child(&popover.imp().saved_swatches) else {
        return false;
    };
    if let Some(callback) = popover.imp().remove_callback.borrow().as_ref() {
        callback(index);
    }
    true
}

fn handle_color_popover_key(popover: &ColorPopover, key: gdk::Key) -> glib::Propagation {
    if matches!(
        key,
        gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::ISO_Enter | gdk::Key::space
    ) && (activate_focused_swatch(&popover.imp().saved_swatches)
        || activate_focused_swatch(&popover.imp().swatches))
    {
        return glib::Propagation::Stop;
    }
    if matches!(key, gdk::Key::Delete | gdk::Key::BackSpace) && remove_focused_saved(popover) {
        return glib::Propagation::Stop;
    }
    glib::Propagation::Proceed
}

fn attach_custom_color_dialog() {
    let attempts = std::rc::Rc::new(std::cell::Cell::new(0u8));
    glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
        attempts.set(attempts.get().saturating_add(1));
        for widget in gtk::Window::list_toplevels() {
            let Ok(window) = widget.downcast::<gtk::Window>() else {
                continue;
            };
            let title = window.title().unwrap_or_default();
            if title != gettext("Custom Color") && title != "Custom Color" {
                continue;
            }
            let keys = gtk::EventControllerKey::new();
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            keys.connect_key_pressed(move |controller, key, _, _| {
                let window = controller.widget().and_downcast::<gtk::Window>();
                let focus = window.as_ref().and_then(gtk::prelude::RootExt::focus);
                if confirm_custom_color_swatch(window.as_ref(), focus.as_ref(), key) {
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            window.add_controller(keys);
            return glib::ControlFlow::Break;
        }
        if attempts.get() >= 20 {
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}

#[allow(deprecated)]
fn confirm_custom_color_swatch(
    window: Option<&gtk::Window>,
    focus: Option<&gtk::Widget>,
    key: gdk::Key,
) -> bool {
    if !matches!(
        key,
        gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::ISO_Enter | gdk::Key::space
    ) {
        return false;
    }
    let (Some(window), Some(focus)) = (window, focus) else {
        return false;
    };
    if focus.type_().name() != "GtkColorSwatch" {
        return false;
    }
    if !focus.property::<bool>("selectable") {
        return false;
    }
    let color = focus.property::<gdk::RGBA>("rgba");
    let Some(dialog) = window.clone().downcast::<gtk::ColorChooserDialog>().ok() else {
        return false;
    };
    dialog.set_rgba(&color);
    dialog.response(gtk::ResponseType::Ok);
    true
}

fn choice_rgb(choice: TintChoice) -> (u8, u8, u8) {
    match choice {
        TintChoice::Hsv { hue, sat } => {
            let rgb = yeelight::hs_to_rgb(hue, sat);
            (rgb.r, rgb.g, rgb.b)
        }
        TintChoice::Temperature(kelvin) => {
            let rgb = yeelight::ct_to_rgb(kelvin);
            (rgb.r, rgb.g, rgb.b)
        }
    }
}

impl Default for ColorPopover {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gtk_tests::{ensure_resources, with_gtk};
    use std::cell::RefCell;
    use std::rc::Rc;

    fn flow_child(flow: &gtk::FlowBox, index: i32) -> gtk::FlowBoxChild {
        flow.child_at_index(index).expect("swatch child")
    }

    fn present_popover(popover: &ColorPopover) -> gtk::Window {
        let window = gtk::Window::new();
        let button = gtk::MenuButton::new();
        window.set_child(Some(&button));
        button.set_popover(Some(popover));
        window.present();
        popover.popup();
        for _ in 0..8 {
            let _ = glib::MainContext::default().iteration(false);
        }
        window
    }

    fn focus_child(child: &gtk::FlowBoxChild) {
        for _ in 0..16 {
            let _ = child.child_focus(gtk::DirectionType::TabForward);
            let _ = glib::MainContext::default().iteration(false);
            if widget_is_focused(child)
                || swatch_child_button(child)
                    .map(|button| widget_is_focused(&button))
                    .unwrap_or(false)
            {
                return;
            }
        }
        panic!("swatch child did not take keyboard focus");
    }

    fn chosen_hsv(choice: Option<TintChoice>) -> (u16, u8) {
        match choice {
            Some(TintChoice::Hsv { hue, sat }) => (hue, sat),
            other => panic!("expected HSV choice, got {other:?}"),
        }
    }

    #[test]
    fn activating_a_preset_swatch_applies_that_colour() {
        with_gtk(|| {
            ensure_resources();
            let popover = ColorPopover::new();
            popover.set_capabilities(true, false, 1700.0, 6500.0);
            let chosen = Rc::new(RefCell::new(None));
            let chosen_for_cb = chosen.clone();
            popover.connect_selected(move |choice| {
                *chosen_for_cb.borrow_mut() = Some(choice);
            });
            flow_child(&popover.imp().swatches, 0).activate();
            assert_eq!(chosen_hsv(*chosen.borrow()), (0, 100));
            flow_child(&popover.imp().swatches, 5).activate();
            assert_eq!(chosen_hsv(*chosen.borrow()), (230, 100));
        });
    }

    #[test]
    fn activating_a_saved_swatch_applies_that_colour() {
        with_gtk(|| {
            ensure_resources();
            let popover = ColorPopover::new();
            popover.set_capabilities(true, true, 1700.0, 6500.0);
            popover.set_saved(vec![
                ("Warm".into(), TintChoice::Hsv { hue: 30, sat: 100 }),
                ("Night".into(), TintChoice::Temperature(2700)),
            ]);
            let saved = flow_child(&popover.imp().saved_swatches, 0)
                .child()
                .and_downcast::<gtk::Button>()
                .expect("saved button");
            assert!(saved.has_css_class("saved-color"));
            let chosen = Rc::new(RefCell::new(None));
            let chosen_for_cb = chosen.clone();
            popover.connect_selected(move |choice| {
                *chosen_for_cb.borrow_mut() = Some(choice);
            });
            flow_child(&popover.imp().saved_swatches, 0).activate();
            assert_eq!(chosen_hsv(*chosen.borrow()), (30, 100));
            flow_child(&popover.imp().saved_swatches, 1).activate();
            assert_eq!(*chosen.borrow(), Some(TintChoice::Temperature(2700)));
        });
    }

    #[test]
    fn delete_or_backspace_removes_the_focused_saved_swatch() {
        with_gtk(|| {
            ensure_resources();
            let popover = ColorPopover::new();
            popover.set_capabilities(true, false, 1700.0, 6500.0);
            popover.set_saved(vec![
                ("Warm".into(), TintChoice::Hsv { hue: 30, sat: 100 }),
                ("Cool".into(), TintChoice::Hsv { hue: 230, sat: 100 }),
            ]);
            let removed = Rc::new(RefCell::new(Vec::new()));
            let removed_for_cb = removed.clone();
            popover.connect_remove_saved(move |index| {
                removed_for_cb.borrow_mut().push(index);
            });
            let window = present_popover(&popover);
            let second = flow_child(&popover.imp().saved_swatches, 1);
            focus_child(&second);
            assert_eq!(
                handle_color_popover_key(&popover, gdk::Key::Delete),
                glib::Propagation::Stop
            );
            assert_eq!(*removed.borrow(), vec![1]);
            removed.borrow_mut().clear();
            focus_child(&flow_child(&popover.imp().saved_swatches, 0));
            assert_eq!(
                handle_color_popover_key(&popover, gdk::Key::BackSpace),
                glib::Propagation::Stop
            );
            assert_eq!(*removed.borrow(), vec![0]);
            popover.popdown();
            window.close();
        });
    }

    #[test]
    fn enter_on_a_focused_preset_swatch_applies_that_colour() {
        with_gtk(|| {
            ensure_resources();
            let popover = ColorPopover::new();
            popover.set_capabilities(true, false, 1700.0, 6500.0);
            let chosen = Rc::new(RefCell::new(None));
            let chosen_for_cb = chosen.clone();
            popover.connect_selected(move |choice| {
                *chosen_for_cb.borrow_mut() = Some(choice);
            });
            let window = present_popover(&popover);
            focus_child(&flow_child(&popover.imp().swatches, 3));
            assert_eq!(
                handle_color_popover_key(&popover, gdk::Key::Return),
                glib::Propagation::Stop
            );
            assert_eq!(chosen_hsv(*chosen.borrow()), (130, 100));
            popover.popdown();
            window.close();
        });
    }
}
