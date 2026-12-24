use adw::prelude::*;
use glib::subclass::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

mod imp {
    use super::*;

    #[derive(Default, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/bruno_srio/Lumen/group_dialog.ui")]
    pub struct GroupDialog {
        #[template_child]
        pub name_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub members: TemplateChild<gtk::ListBox>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for GroupDialog {
        const NAME: &'static str = "LumenGroupDialog";
        type Type = super::GroupDialog;
        type ParentType = adw::AlertDialog;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for GroupDialog {}
    impl WidgetImpl for GroupDialog {}
    impl adw::subclass::dialog::AdwDialogImpl for GroupDialog {}
    impl adw::subclass::alert_dialog::AdwAlertDialogImpl for GroupDialog {}
}

glib::wrapper! {
    pub struct GroupDialog(ObjectSubclass<imp::GroupDialog>)
        @extends adw::AlertDialog, adw::Dialog, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::ShortcutManager;
}

impl GroupDialog {
    pub fn present_for(
        parent: &impl IsA<gtk::Widget>,
        heading: &str,
        current_name: &str,
        lights: Vec<(String, String, bool)>,
        allow_delete: bool,
        on_save: impl Fn(String, Vec<String>) + 'static,
        on_delete: impl Fn() + 'static,
    ) {
        let dialog: Self = glib::Object::new();
        dialog.set_heading(Some(heading));
        dialog.imp().name_entry.set_text(current_name);
        dialog.imp().name_entry.grab_focus();
        if !allow_delete {
            dialog.remove_response("delete");
        } else {
            dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
        }
        dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("save"));
        sync_group_save(&dialog);
        let dialog_for_name = dialog.clone();
        dialog.imp().name_entry.connect_changed(move |_| {
            sync_group_save(&dialog_for_name);
        });

        let checks: Rc<RefCell<Vec<(String, gtk::CheckButton)>>> =
            Rc::new(RefCell::new(Vec::new()));
        for (id, name, selected) in lights {
            let row = adw::ActionRow::new();
            row.set_title(&name);
            let check = gtk::CheckButton::new();
            check.set_active(selected);
            row.add_prefix(&check);
            row.set_activatable_widget(Some(&check));
            dialog.imp().members.append(&row);
            checks.borrow_mut().push((id, check));
        }

        dialog.connect_response(None, move |dialog, response| {
            if response == "delete" {
                on_delete();
                return;
            }
            if response != "save" {
                return;
            }
            let name = cleaned_group_name(&dialog.imp().name_entry.text());
            if name.is_empty() {
                return;
            }
            let members = checks
                .borrow()
                .iter()
                .filter(|(_, check)| check.is_active())
                .map(|(id, _)| id.clone())
                .collect();
            on_save(name, members);
        });
        dialog.present(Some(parent));
    }
}

fn cleaned_group_name(text: &str) -> String {
    text.trim().chars().take(64).collect()
}

fn sync_group_save(dialog: &GroupDialog) {
    dialog.set_response_enabled(
        "save",
        !cleaned_group_name(&dialog.imp().name_entry.text()).is_empty(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gtk_tests::{ensure_resources, with_gtk};

    #[test]
    fn group_dialog_enter_saves_only_when_the_name_is_present() {
        with_gtk(|| {
            ensure_resources();
            let dialog: GroupDialog = glib::Object::new();
            dialog.set_default_response(Some("save"));
            dialog.imp().name_entry.set_text("");
            sync_group_save(&dialog);
            assert_eq!(dialog.default_response().as_deref(), Some("save"));
            assert_eq!(dialog.close_response(), "cancel");
            assert!(dialog.imp().name_entry.activates_default());
            assert!(!dialog.is_response_enabled("save"));

            dialog.imp().name_entry.set_text("  Living Room  ");
            sync_group_save(&dialog);
            assert!(dialog.is_response_enabled("save"));
            assert_eq!(cleaned_group_name("  Living Room  "), "Living Room");
        });
    }
}
