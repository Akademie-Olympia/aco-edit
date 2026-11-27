//! ACO Editor: a small text editor for quick edits.
//!
//! GtkSourceView brings syntax colours for hundreds of languages, line
//! numbers, search and replace; the colour scheme follows light/dark. One
//! file per window; closing with unsaved changes asks first.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use sourceview5::prelude::*;

const CSS: &str = "
.editor { font-family: \"JetBrainsMonoNL Nerd Font\", monospace; font-size: 11pt; }
";

struct Editor {
    window: adw::ApplicationWindow,
    title: adw::WindowTitle,
    buffer: sourceview5::Buffer,
    view: sourceview5::View,
    search: sourceview5::SearchContext,
    replace: gtk::Entry,
    path: RefCell<Option<PathBuf>>,
}

impl Editor {
    fn file_name(&self) -> String {
        self.path
            .borrow()
            .as_ref()
            .and_then(|p| p.file_name())
            .map_or_else(
                || "Neues Dokument".to_owned(),
                |n| n.to_string_lossy().into_owned(),
            )
    }

    fn update_title(&self) {
        let modified = if self.buffer.is_modified() {
            "• "
        } else {
            ""
        };
        self.title
            .set_title(&format!("{modified}{}", self.file_name()));
        let dir = self
            .path
            .borrow()
            .as_ref()
            .and_then(|p| p.parent())
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        self.title
            .set_subtitle(&dir.replacen(&glib::home_dir().display().to_string(), "~", 1));
        self.window.set_title(Some(&self.file_name()));
    }

    fn load(&self, path: &Path) {
        match std::fs::read(path) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                self.buffer.begin_irreversible_action();
                self.buffer.set_text(&text);
                self.buffer.end_irreversible_action();
                self.buffer.place_cursor(&self.buffer.start_iter());
                let (content_type, _) =
                    gio::content_type_guess(Some(path), Some(&bytes[..bytes.len().min(4096)]));
                let language = sourceview5::LanguageManager::default()
                    .guess_language(Some(path), Some(&content_type));
                self.buffer.set_language(language.as_ref());
                self.buffer.set_modified(false);
                *self.path.borrow_mut() = Some(path.to_owned());
                self.update_title();
            }
            Err(e) => aco_common::toast(&self.view, &format!("Kann nicht geöffnet werden: {e}")),
        }
    }

    fn save(self: &Rc<Self>, then: Option<Rc<dyn Fn()>>) {
        let Some(path) = self.path.borrow().clone() else {
            self.save_as(then);
            return;
        };
        let text = self
            .buffer
            .text(&self.buffer.start_iter(), &self.buffer.end_iter(), true);
        match std::fs::write(&path, text.as_bytes()) {
            Ok(()) => {
                self.buffer.set_modified(false);
                self.update_title();
                if let Some(then) = then {
                    then();
                }
            }
            Err(e) => aco_common::toast(&self.view, &format!("Nicht gespeichert: {e}")),
        }
    }

    fn save_as(self: &Rc<Self>, then: Option<Rc<dyn Fn()>>) {
        let dialog = gtk::FileDialog::builder()
            .title("Speichern unter")
            .initial_name(self.file_name())
            .build();
        let editor = self.clone();
        dialog.save(Some(&self.window), gio::Cancellable::NONE, move |result| {
            if let Some(path) = result.ok().and_then(|f| f.path()) {
                *editor.path.borrow_mut() = Some(path);
                editor.save(then.clone());
            }
        });
    }

    /// Run `then` now, or after asking what to do with unsaved changes.
    fn when_saved(self: &Rc<Self>, then: Rc<dyn Fn()>) {
        if !self.buffer.is_modified() {
            then();
            return;
        }
        let dialog = adw::AlertDialog::new(
            Some("Änderungen speichern?"),
            Some(&format!("„{}“ wurde geändert.", self.file_name())),
        );
        dialog.add_response("cancel", "Abbrechen");
        dialog.add_response("discard", "Verwerfen");
        dialog.add_response("save", "Speichern");
        dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
        dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("save"));
        let editor = self.clone();
        dialog.connect_response(None, move |_, response| match response {
            "save" => editor.save(Some(then.clone())),
            "discard" => then(),
            _ => {}
        });
        dialog.present(Some(&self.window));
    }

    fn find_next(&self, backwards: bool) {
        let (start, end) = self.buffer.selection_bounds().unwrap_or_else(|| {
            let cursor = self.buffer.iter_at_mark(&self.buffer.get_insert());
            (cursor, cursor)
        });
        let found = if backwards {
            self.search.backward(&start)
        } else {
            self.search.forward(&end)
        };
        if let Some((from, to, _)) = found {
            self.buffer.select_range(&from, &to);
            self.view
                .scroll_to_iter(&mut from.clone(), 0.2, false, 0.0, 0.0);
        }
    }

    fn replace_one(&self) {
        if let Some((mut start, mut end)) = self.buffer.selection_bounds() {
            let _ = self
                .search
                .replace(&mut start, &mut end, &self.replace.text());
        }
        self.find_next(false);
    }

    fn go_to_line(self: &Rc<Self>) {
        let entry = gtk::Entry::builder()
            .input_purpose(gtk::InputPurpose::Digits)
            .activates_default(true)
            .build();
        let dialog = adw::AlertDialog::new(Some("Gehe zu Zeile"), None);
        dialog.set_extra_child(Some(&entry));
        dialog.add_response("cancel", "Abbrechen");
        dialog.add_response("go", "Springen");
        dialog.set_response_appearance("go", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("go"));
        let editor = self.clone();
        dialog.connect_response(Some("go"), move |_, _| {
            if let Ok(line) = entry.text().trim().parse::<i32>() {
                if let Some(mut iter) = editor.buffer.iter_at_line((line - 1).max(0)) {
                    editor.buffer.place_cursor(&iter);
                    editor.view.scroll_to_iter(&mut iter, 0.2, false, 0.0, 0.0);
                }
            }
        });
        dialog.present(Some(&self.window));
    }
}

/// Follow light/dark with the matching GtkSourceView scheme.
fn follow_style(buffer: &sourceview5::Buffer) {
    let apply = {
        let buffer = buffer.clone();
        move |dark: bool| {
            let manager = sourceview5::StyleSchemeManager::default();
            let scheme = manager.scheme(if dark { "Adwaita-dark" } else { "Adwaita" });
            buffer.set_style_scheme(scheme.as_ref());
        }
    };
    let style = adw::StyleManager::default();
    apply(style.is_dark());
    style.connect_dark_notify(move |s| apply(s.is_dark()));
}

fn window(app: &adw::Application, path: Option<&Path>) {
    let buffer = sourceview5::Buffer::new(None);
    buffer.set_highlight_matching_brackets(true);
    follow_style(&buffer);
    let view = sourceview5::View::builder()
        .buffer(&buffer)
        .show_line_numbers(true)
        .highlight_current_line(true)
        .auto_indent(true)
        .indent_width(4)
        .tab_width(4)
        .insert_spaces_instead_of_tabs(true)
        .smart_backspace(true)
        .monospace(true)
        .top_margin(12)
        .bottom_margin(12)
        .left_margin(8)
        .css_classes(["editor"])
        .build();
    let settings = sourceview5::SearchSettings::builder()
        .wrap_around(true)
        .build();
    let search = sourceview5::SearchContext::builder()
        .buffer(&buffer)
        .settings(&settings)
        .highlight(true)
        .build();

    let title = adw::WindowTitle::new("Editor", "");
    let header = adw::HeaderBar::builder().title_widget(&title).build();
    let new = aco_common::icon_button("document-new-symbolic", "Neu (Strg + N)");
    let open = aco_common::icon_button("document-open-symbolic", "Öffnen (Strg + O)");
    let save = gtk::Button::builder()
        .label("Speichern")
        .tooltip_text("Speichern (Strg + S)")
        .build();
    let menu = gio::Menu::new();
    menu.append(Some("Speichern unter …"), Some("win.save-as"));
    menu.append(Some("Suchen und ersetzen"), Some("win.find"));
    menu.append(Some("Gehe zu Zeile …"), Some("win.line"));
    menu.append(Some("Zeilenumbruch"), Some("win.wrap"));
    let more = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .menu_model(&menu)
        .build();
    header.pack_start(&new);
    header.pack_start(&open);
    header.pack_end(&more);
    header.pack_end(&save);

    let find = gtk::SearchEntry::builder()
        .placeholder_text("Suchen")
        .width_chars(24)
        .build();
    let replace = gtk::Entry::builder()
        .placeholder_text("Ersetzen durch")
        .width_chars(24)
        .build();
    let find_previous = aco_common::icon_button("go-up-symbolic", "Vorheriger");
    let find_next = aco_common::icon_button("go-down-symbolic", "Nächster");
    let replace_one = gtk::Button::with_label("Ersetzen");
    let replace_all = gtk::Button::with_label("Alle");
    let search_row = gtk::Box::builder().spacing(6).build();
    for w in [
        find.upcast_ref::<gtk::Widget>(),
        find_previous.upcast_ref(),
        find_next.upcast_ref(),
        replace.upcast_ref(),
        replace_one.upcast_ref(),
        replace_all.upcast_ref(),
    ] {
        search_row.append(w);
    }
    let search_bar = gtk::SearchBar::builder()
        .child(&search_row)
        .show_close_button(true)
        .build();
    search_bar.connect_entry(&find);

    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();
    content.append(&search_bar);
    content.append(
        &gtk::ScrolledWindow::builder()
            .child(&view)
            .vexpand(true)
            .build(),
    );
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&aco_common::toast_overlay(&content)));
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Editor")
        .default_width(900)
        .default_height(700)
        .content(&toolbar)
        .build();

    let editor = Rc::new(Editor {
        window: window.clone(),
        title,
        buffer: buffer.clone(),
        view: view.clone(),
        search,
        replace,
        path: RefCell::default(),
    });
    match path {
        Some(p) if p.exists() => editor.load(p),
        Some(p) => {
            *editor.path.borrow_mut() = Some(p.to_owned());
            editor.update_title();
        }
        None => editor.update_title(),
    }
    buffer.connect_modified_changed({
        let e = editor.clone();
        move |_| e.update_title()
    });
    find.connect_search_changed({
        let e = editor.clone();
        move |entry| {
            settings.set_search_text(
                Some(&entry.text())
                    .filter(|t| !t.is_empty())
                    .map(|t| t.as_str()),
            );
            e.find_next(false);
        }
    });
    find.connect_activate({
        let e = editor.clone();
        move |_| e.find_next(false)
    });
    find_next.connect_clicked({
        let e = editor.clone();
        move |_| e.find_next(false)
    });
    find_previous.connect_clicked({
        let e = editor.clone();
        move |_| e.find_next(true)
    });
    replace_one.connect_clicked({
        let e = editor.clone();
        move |_| e.replace_one()
    });
    replace_all.connect_clicked({
        let e = editor.clone();
        move |_| {
            let _ = e.search.replace_all(&e.replace.text());
        }
    });
    new.connect_clicked({
        let app = app.clone();
        move |_| self::window(&app, None)
    });
    let open_dialog = Rc::new({
        let (app, e) = (app.clone(), editor.clone());
        move || {
            let (app, e2) = (app.clone(), e.clone());
            aco_common::open_files(
                &e.window,
                "Datei öffnen",
                &[
                    "text/*",
                    "application/json",
                    "application/xml",
                    "application/x-shellscript",
                    "application/toml",
                ],
                move |files| {
                    for path in files.iter().filter_map(|f| f.path()) {
                        // An empty, untouched window takes the file; otherwise a new window.
                        if e2.path.borrow().is_none()
                            && !e2.buffer.is_modified()
                            && e2.buffer.char_count() == 0
                        {
                            e2.load(&path);
                        } else {
                            self::window(&app, Some(&path));
                        }
                    }
                },
            );
        }
    });
    open.connect_clicked({
        let o = open_dialog.clone();
        move |_| o()
    });
    save.connect_clicked({
        let e = editor.clone();
        move |_| e.save(None)
    });
    window.connect_close_request({
        let e = editor.clone();
        move |w| {
            if !e.buffer.is_modified() {
                return glib::Propagation::Proceed;
            }
            let w = w.clone();
            e.when_saved(Rc::new(move || w.destroy()));
            glib::Propagation::Stop
        }
    });

    let act = |name: &str, accels: &[&str], f: Box<dyn Fn()>| {
        aco_common::action(app, &window, name, accels, f)
    };
    act(
        "new",
        &["<Primary>n"],
        Box::new({
            let app = app.clone();
            move || self::window(&app, None)
        }),
    );
    act(
        "open",
        &["<Primary>o"],
        Box::new({
            let o = open_dialog.clone();
            move || o()
        }),
    );
    act(
        "save",
        &["<Primary>s"],
        Box::new({
            let e = editor.clone();
            move || e.save(None)
        }),
    );
    act(
        "save-as",
        &["<Primary><Shift>s"],
        Box::new({
            let e = editor.clone();
            move || e.save_as(None)
        }),
    );
    act(
        "find",
        &["<Primary>f", "<Primary>h"],
        Box::new({
            let b = search_bar.clone();
            move || b.set_search_mode(true)
        }),
    );
    act(
        "line",
        &["<Primary>l"],
        Box::new({
            let e = editor.clone();
            move || e.go_to_line()
        }),
    );
    act(
        "wrap",
        &["<Alt>z"],
        Box::new({
            let v = view.clone();
            move || {
                v.set_wrap_mode(if v.wrap_mode() == gtk::WrapMode::None {
                    gtk::WrapMode::WordChar
                } else {
                    gtk::WrapMode::None
                })
            }
        }),
    );
    act(
        "close",
        &["<Primary>w"],
        Box::new({
            let w = window.clone();
            move || {
                w.close();
            }
        }),
    );
    window.present();
    view.grab_focus();
}

fn main() -> glib::ExitCode {
    aco_common::run("org.aco.Edit", false, |app, files| {
        aco_common::style(CSS);
        sourceview5::init();
        if files.is_empty() {
            window(app, None);
        }
        for path in files.iter().filter_map(|f| f.path()) {
            window(app, Some(&path));
        }
    })
}
