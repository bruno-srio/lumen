use super::{ColorPopover, TintChoice};
use crate::group_icons::{normalize_group_icon, GROUP_ICONS};
use crate::model::{DeviceList, DeviceObject};
use gettextrs::gettext;
use glib::subclass::prelude::*;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct GroupHooks {
    pub power: Box<dyn Fn(bool)>,
    pub brightness: Box<dyn Fn(u8)>,
    pub tint: Box<dyn Fn(TintChoice)>,
    pub edit: Box<dyn Fn()>,
    pub choose_icon: Box<dyn Fn(String)>,
    pub presets: Box<dyn Fn() -> Vec<(String, TintChoice)>>,
    pub save_preset: Box<dyn Fn(TintChoice)>,
    pub remove_preset: Box<dyn Fn(usize)>,
}

mod imp {
    use super::*;

    #[derive(Default, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/bruno_srio/Lumen/group_card.ui")]
    pub struct GroupCard {
        #[template_child]
        pub icon_button: TemplateChild<gtk::MenuButton>,
        #[template_child]
        pub icon_image: TemplateChild<gtk::Image>,
        #[template_child]
        pub name_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub status_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub edit_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub power_switch: TemplateChild<gtk::Switch>,
        #[template_child]
        pub brightness_scale: TemplateChild<gtk::Scale>,
        #[template_child]
        pub color_button: TemplateChild<gtk::MenuButton>,
        pub members: RefCell<Vec<String>>,
        pub updating: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for GroupCard {
        const NAME: &'static str = "LumenGroupCard";
        type Type = super::GroupCard;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for GroupCard {}
    impl WidgetImpl for GroupCard {}
    impl BoxImpl for GroupCard {}
}

glib::wrapper! {
    pub struct GroupCard(ObjectSubclass<imp::GroupCard>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl GroupCard {
    pub fn new(
        name: &str,
        icon: &str,
        members: Vec<String>,
        devices: DeviceList,
        hooks: GroupHooks,
    ) -> Self {
        let card: Self = glib::Object::new();
        card.imp()
            .icon_image
            .set_icon_name(Some(normalize_group_icon(icon)));
        card.imp().name_label.set_label(name);
        card.imp().members.replace(members);
        card.imp().brightness_scale.set_range(1.0, 100.0);
        card.imp().brightness_scale.set_value(100.0);
        card.connect_members(&devices);
        card.wire(devices, hooks);
        card
    }

    fn members(&self, devices: &DeviceList) -> Vec<DeviceObject> {
        self.imp()
            .members
            .borrow()
            .iter()
            .filter_map(|id| devices.find(id))
            .collect()
    }

    fn connect_members(&self, devices: &DeviceList) {
        let card = self.downgrade();
        let list = devices.clone();
        for device in self.members(devices) {
            for property in ["power", "online", "has-color", "has-temperature"] {
                let card = card.clone();
                let list = list.clone();
                device.connect_notify_local(Some(property), move |_, _| {
                    if let Some(card) = card.upgrade() {
                        card.refresh_from(&list);
                    }
                });
            }
        }
    }

    fn refresh_from(&self, devices: &DeviceList) {
        let members = self.members(devices);
        let online: Vec<_> = members.iter().filter(|device| device.online()).collect();
        let on = online.iter().filter(|device| device.power()).count();
        let text = if members.is_empty() {
            gettext("No lights")
        } else {
            gettext("{on} of {total} on")
                .replace("{on}", &on.to_string())
                .replace("{total}", &members.len().to_string())
        };
        self.imp().status_label.set_label(&text);
        let imp = self.imp();
        if !imp.updating.get() {
            imp.updating.set(true);
            imp.power_switch.set_active(on > 0);
            imp.updating.set(false);
        }
        let tint = members
            .iter()
            .any(|device| device.has_color() || device.has_temperature());
        imp.color_button.set_visible(tint);
        imp.brightness_scale
            .set_sensitive(online.iter().any(|device| device.has_brightness()));
        imp.power_switch
            .set_sensitive(members.iter().any(|device| device.has_power()));
    }

    fn wire(&self, devices: DeviceList, hooks: GroupHooks) {
        let GroupHooks {
            power,
            brightness,
            tint,
            edit,
            choose_icon,
            presets,
            save_preset,
            remove_preset,
        } = hooks;
        self.imp().edit_button.connect_clicked(move |_| edit());
        let current = self
            .imp()
            .icon_image
            .icon_name()
            .map(|name| name.to_string())
            .unwrap_or_default();
        self.imp()
            .icon_button
            .set_popover(Some(&icon_popover(choose_icon, &current)));

        let imp = self.imp();
        let card = self.downgrade();
        imp.power_switch.connect_state_set(move |_, on| {
            let Some(card) = card.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if card.imp().updating.get() {
                return glib::Propagation::Proceed;
            }
            power(on);
            glib::Propagation::Proceed
        });

        let card = self.downgrade();
        imp.brightness_scale
            .connect_change_value(move |scale, _, value| {
                let value = value.clamp(1.0, 100.0);
                scale.set_value(value);
                let _ = card.upgrade();
                brightness(value.round() as u8);
                glib::Propagation::Stop
            });

        let popover = ColorPopover::new();
        let devices_for_show = devices.clone();
        let card_for_show = self.downgrade();
        let presets = Rc::new(presets);
        let presets_for_show = presets.clone();
        let popover_for_show = popover.downgrade();
        popover.connect_show(move |_| {
            let (Some(popover), Some(card)) = (popover_for_show.upgrade(), card_for_show.upgrade())
            else {
                return;
            };
            let members = card.members(&devices_for_show);
            let has_color = members.iter().any(|device| device.has_color());
            let has_temperature = members.iter().any(|device| device.has_temperature());
            let ct_min = members
                .iter()
                .filter(|device| device.has_temperature())
                .map(|device| device.ct_min())
                .min()
                .unwrap_or(1700);
            let ct_max = members
                .iter()
                .filter(|device| device.has_temperature())
                .map(|device| device.ct_max())
                .max()
                .unwrap_or(6500);
            popover.set_capabilities(
                has_color,
                has_temperature,
                f64::from(ct_min),
                f64::from(ct_max.max(ct_min)),
            );
            popover.set_saved(presets_for_show.as_ref()());
        });
        popover.connect_selected(tint);
        let presets_for_save = presets.clone();
        let popover_for_save = popover.downgrade();
        popover.connect_save(move |choice| {
            save_preset(choice);
            if let Some(popover) = popover_for_save.upgrade() {
                popover.set_saved(presets_for_save.as_ref()());
            }
        });
        let popover_for_remove = popover.downgrade();
        popover.connect_remove_saved(move |index| {
            remove_preset(index);
            if let Some(popover) = popover_for_remove.upgrade() {
                popover.set_saved(presets.as_ref()());
            }
        });
        self.imp().color_button.set_popover(Some(&popover));
        self.refresh_from(&devices);
    }
}

fn icon_popover(on_choose: Box<dyn Fn(String)>, current: &str) -> gtk::Popover {
    let popover = gtk::Popover::new();
    let flow = gtk::FlowBox::new();
    flow.set_selection_mode(gtk::SelectionMode::None);
    flow.set_homogeneous(true);
    flow.set_min_children_per_line(4);
    flow.set_max_children_per_line(4);
    flow.set_column_spacing(6);
    flow.set_row_spacing(6);
    flow.set_margin_top(6);
    flow.set_margin_bottom(6);
    flow.set_margin_start(6);
    flow.set_margin_end(6);
    let on_choose = Rc::new(on_choose);
    let mut leader: Option<gtk::ToggleButton> = None;
    for icon in GROUP_ICONS {
        let button = gtk::ToggleButton::new();
        button.set_icon_name(icon.id);
        let label = icon.label();
        button.set_tooltip_text(Some(&label));
        button.update_property(&[gtk::accessible::Property::Label(&label)]);
        button.add_css_class("flat");
        button.add_css_class("group-icon");
        if let Some(leader) = leader.as_ref() {
            button.set_group(Some(leader));
        } else {
            leader = Some(button.clone());
        }
        button.set_active(icon.id == current);
        let on_choose = on_choose.clone();
        let popover = popover.downgrade();
        let id = icon.id.to_string();
        button.connect_toggled(move |button| {
            if !button.is_active() {
                return;
            }
            on_choose(id.clone());
            if let Some(popover) = popover.upgrade() {
                popover.popdown();
            }
        });
        flow.insert(&button, -1);
    }
    skip_flow_child_focus(&flow);
    popover.set_child(Some(&flow));
    let flow_for_show = flow.clone();
    let current_for_show = current.to_string();
    popover.connect_show(move |_| {
        focus_current_icon(&flow_for_show, &current_for_show);
        // A stationary pointer can sit over the sun icon when the popover opens
        // upward, which paints that icon as hovered even during keyboard use.
        flow_for_show.set_can_target(false);
    });
    let flow_for_keys = flow.clone();
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, key, _, _| {
        if matches!(
            key,
            gtk::gdk::Key::Return
                | gtk::gdk::Key::KP_Enter
                | gtk::gdk::Key::ISO_Enter
                | gtk::gdk::Key::space
        ) && activate_focused_icon(&flow_for_keys)
        {
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    popover.add_controller(keys);
    let flow_for_motion = flow.clone();
    let motion = gtk::EventControllerMotion::new();
    motion.connect_motion(move |_, _, _| {
        flow_for_motion.set_can_target(true);
    });
    popover.add_controller(motion);
    flow.connect_child_activated(move |_, child| {
        activate_icon_child(child);
    });
    popover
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

fn icon_child_button(child: &gtk::FlowBoxChild) -> Option<gtk::ToggleButton> {
    child.child()?.downcast::<gtk::ToggleButton>().ok()
}

fn activate_icon_child(child: &gtk::FlowBoxChild) {
    if let Some(button) = icon_child_button(child) {
        button.set_active(true);
    }
}

fn activate_focused_icon(flow: &gtk::FlowBox) -> bool {
    let mut child = flow.first_child();
    while let Some(widget) = child {
        let next = widget.next_sibling();
        if let Ok(flow_child) = widget.downcast::<gtk::FlowBoxChild>() {
            let button_focused = icon_child_button(&flow_child)
                .map(|button| button.has_focus())
                .unwrap_or(false);
            if flow_child.has_focus() || button_focused {
                activate_icon_child(&flow_child);
                return true;
            }
        }
        child = next;
    }
    false
}

fn focus_current_icon(flow: &gtk::FlowBox, current: &str) {
    let mut child = flow.first_child();
    while let Some(widget) = child {
        let next = widget.next_sibling();
        if let Ok(flow_child) = widget.downcast::<gtk::FlowBoxChild>() {
            if icon_child_button(&flow_child)
                .and_then(|button| button.icon_name())
                .as_deref()
                == Some(current)
            {
                // Use child_focus so the FlowBox cursor stays aligned with the
                // focused icon. grab_focus() leaves the cursor on the first child.
                let _ = flow_child.child_focus(gtk::DirectionType::TabForward);
                return;
            }
        }
        child = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gtk_tests::{ensure_resources, with_gtk};
    use std::cell::RefCell;
    use std::rc::Rc;

    fn popover_flow(popover: &gtk::Popover) -> gtk::FlowBox {
        popover
            .child()
            .and_downcast::<gtk::FlowBox>()
            .expect("icon flow")
    }

    fn icon_child(flow: &gtk::FlowBox, icon: &str) -> gtk::FlowBoxChild {
        let mut child = flow.first_child();
        while let Some(widget) = child {
            let next = widget.next_sibling();
            if let Ok(flow_child) = widget.downcast::<gtk::FlowBoxChild>() {
                if icon_child_button(&flow_child)
                    .and_then(|button| button.icon_name())
                    .as_deref()
                    == Some(icon)
                {
                    return flow_child;
                }
            }
            child = next;
        }
        panic!("missing icon {icon}");
    }

    fn active_icons(flow: &gtk::FlowBox) -> Vec<String> {
        let mut icons = Vec::new();
        let mut child = flow.first_child();
        while let Some(widget) = child {
            let next = widget.next_sibling();
            if let Ok(flow_child) = widget.downcast::<gtk::FlowBoxChild>() {
                if let Some(button) = icon_child_button(&flow_child) {
                    if button.is_active() {
                        icons.push(button.icon_name().unwrap_or_default().to_string());
                    }
                }
            }
            child = next;
        }
        icons
    }

    #[test]
    fn icon_popover_marks_the_groups_current_icon() {
        with_gtk(|| {
            ensure_resources();
            let popover = icon_popover(Box::new(|_| {}), "lumen-bed-symbolic");
            let flow = popover_flow(&popover);
            assert_eq!(active_icons(&flow), vec!["lumen-bed-symbolic".to_string()]);
            assert!(!icon_child_button(&icon_child(&flow, "lumen-sun-symbolic"))
                .expect("sun")
                .is_active());
        });
    }

    #[test]
    fn activating_an_icon_child_chooses_that_icon() {
        with_gtk(|| {
            ensure_resources();
            let chosen = Rc::new(RefCell::new(None::<String>));
            let chosen_for_cb = chosen.clone();
            let popover = icon_popover(
                Box::new(move |icon| {
                    *chosen_for_cb.borrow_mut() = Some(icon);
                }),
                "lumen-bed-symbolic",
            );
            let flow = popover_flow(&popover);
            let kitchen = icon_child(&flow, "lumen-kitchen-symbolic");
            kitchen.activate();
            assert_eq!(chosen.borrow().as_deref(), Some("lumen-kitchen-symbolic"));
            assert_eq!(
                active_icons(&flow),
                vec!["lumen-kitchen-symbolic".to_string()]
            );
        });
    }

    #[test]
    fn opening_the_icon_popover_focuses_the_current_icon() {
        with_gtk(|| {
            ensure_resources();
            let window = gtk::Window::new();
            let button = gtk::MenuButton::new();
            window.set_child(Some(&button));
            let popover = icon_popover(Box::new(|_| {}), "lumen-bath-symbolic");
            button.set_popover(Some(&popover));
            window.present();
            popover.popup();
            let flow = popover_flow(&popover);
            assert!(!flow.can_target());
            let bath = icon_child(&flow, "lumen-bath-symbolic");
            assert!(icon_is_focused(&bath));
            assert!(!icon_is_focused(&icon_child(&flow, "lumen-lamp-symbolic")));
            let _: bool = flow.emit_by_name(
                "move-cursor",
                &[&gtk::MovementStep::VisualPositions, &1i32, &false, &false],
            );
            assert_eq!(
                focused_icon_name(&flow).as_deref(),
                Some("lumen-sun-symbolic")
            );
            popover.popdown();
            window.close();
        });
    }

    fn icon_is_focused(child: &gtk::FlowBoxChild) -> bool {
        icon_child_button(child)
            .map(|button| {
                button.has_focus()
                    || button.is_focus()
                    || button.state_flags().contains(gtk::StateFlags::FOCUSED)
            })
            .unwrap_or(false)
    }

    fn focused_icon_name(flow: &gtk::FlowBox) -> Option<String> {
        let mut child = flow.first_child();
        while let Some(widget) = child {
            let next = widget.next_sibling();
            if let Ok(flow_child) = widget.downcast::<gtk::FlowBoxChild>() {
                if icon_is_focused(&flow_child) {
                    return icon_child_button(&flow_child)
                        .and_then(|button| button.icon_name())
                        .map(|name| name.to_string());
                }
            }
            child = next;
        }
        None
    }
}
