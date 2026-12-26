//! Anadome Files: sidebar, icon and list views, search, and the everyday file actions.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

use gtk::gdk;
use gtk::gdk_pixbuf::Pixbuf;
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;

const ICONS: &str = "/usr/share/anadome/icons";
const SIDEBAR: i32 = 170;
const CSS: &str = "
  * { font-family: Inter; color: #16232B; }
  window { background: rgba(247,248,251,0.90); }
  decoration { border-radius: 16px; }
  .titlebar { background: rgba(255,255,255,0.70); border: none; box-shadow: none; padding: 10px 14px; border-radius: 16px 16px 0 0; }
  button { background-image: none; background-color: transparent; border: none; box-shadow: none; text-shadow: none; border-radius: 10px; padding: 5px 12px; }
  button:hover { background-color: rgba(47,111,237,0.12); }
  button.wm { min-width: 14px; min-height: 14px; padding: 0; border-radius: 7px; font-size: 11px; }
  button.wm label { color: transparent; }
  button.wm:hover label { color: rgba(0,0,0,0.6); }
  button.close { background-color: #FF5F57; }
  button.hide { background-color: #FEBC2E; }
  button.max { background-color: #28C840; }
  .views { background: rgba(22,35,43,0.06); border-radius: 12px; padding: 2px; }
  button.here { background-color: #2F6FED; }
  button.here label { color: #ffffff; }
  .title { font-weight: 600; font-size: 15px; }
  entry { background: rgba(22,35,43,0.06); border: none; box-shadow: none; border-radius: 14px; padding: 4px 12px; }
  .sidebar { background: rgba(255,255,255,0.55); padding: 10px; }
  .heading { color: #7A8591; font-size: 11px; padding: 4px 12px; }
  iconview { background: transparent; border-radius: 10px; }
  iconview:selected { background: rgba(47,111,237,0.18); }
  .status { color: #55616E; font-size: 12px; padding: 6px; border-top: 1px solid rgba(22,35,43,0.08); }
";

struct Files {
    window: gtk::Window,
    view: gtk::IconView,
    store: gtk::ListStore,
    title: gtk::Label,
    status: gtk::Label,
    search: gtk::SearchEntry,
    back: gtk::Button,
    forward: gtk::Button,
    places: Vec<(PathBuf, gtk::Button)>,
    current: RefCell<PathBuf>,
    history: RefCell<(Vec<PathBuf>, Vec<PathBuf>)>,
    monitor: RefCell<Option<gio::FileMonitor>>,
    list_view: RefCell<bool>,
}

fn icon_for(path: &Path, is_dir: bool, size: i32) -> Option<Pixbuf> {
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let name = match extension.as_str() {
        _ if is_dir => "folder",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" => {
            // Show the picture itself when it can be read.
            if let Ok(thumbnail) = Pixbuf::from_file_at_size(path, size, size) {
                return Some(thumbnail);
            }
            "photo"
        }
        "mp3" | "ogg" | "flac" | "wav" | "m4a" => "music",
        "txt" | "md" => "note",
        _ => "file",
    };
    Pixbuf::from_file_at_size(format!("{ICONS}/{name}.svg"), size, size).ok()
}

impl Files {
    /// Fills the view with the current folder, keeping what matches the search.
    fn reload(&self) {
        let folder = self.current.borrow().clone();
        let wanted = self.search.text().to_lowercase();
        let size = if *self.list_view.borrow() { 24 } else { 64 };
        let mut entries: Vec<(bool, String, PathBuf)> = fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| {
                let path = entry.path();
                (path.is_dir(), entry.file_name().to_string_lossy().into_owned(), path)
            })
            .filter(|(_, name, _)| !name.starts_with('.') && name.to_lowercase().contains(&wanted))
            .collect();
        // Folders first, then by name.
        entries.sort_by_key(|(is_dir, name, _)| (!is_dir, name.to_lowercase()));

        self.store.clear();
        for (is_dir, name, path) in &entries {
            let picture = icon_for(path, *is_dir, size);
            let full = path.to_string_lossy().into_owned();
            self.store.insert_with_values(None, &[(0, &picture), (1, name), (2, &full)]);
        }
        let count = entries.len();
        self.status.set_text(&format!("{count} item{}", if count == 1 { "" } else { "s" }));
    }

    /// Shows a folder without touching the back and forward history.
    fn show(self: &Rc<Self>, folder: PathBuf) {
        let home = glib::home_dir();
        let trash = home.join(".local/share/Trash/files");
        let name = if folder == home {
            "Home".to_string()
        } else if folder == trash {
            "Trash".to_string()
        } else {
            folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Computer".to_string())
        };
        self.title.set_text(&name);
        self.window.set_title(&name);
        for (place, button) in &self.places {
            if *place == folder {
                button.style_context().add_class("here");
            } else {
                button.style_context().remove_class("here");
            }
        }

        // Refresh by itself when something in the folder changes.
        let monitor = gio::File::for_path(&folder)
            .monitor_directory(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE)
            .ok();
        if let Some(monitor) = &monitor {
            let files = Rc::downgrade(self);
            monitor.connect_changed(move |_, _, _, _| {
                if let Some(files) = files.upgrade() {
                    files.reload();
                }
            });
        }
        self.monitor.replace(monitor);
        self.current.replace(folder);
        self.search.set_text("");
        self.reload();

        let history = self.history.borrow();
        self.back.set_sensitive(!history.0.is_empty());
        self.forward.set_sensitive(!history.1.is_empty());
    }

    fn go(self: &Rc<Self>, folder: PathBuf) {
        let from = self.current.borrow().clone();
        if from != folder {
            let mut history = self.history.borrow_mut();
            history.0.push(from);
            history.1.clear();
        }
        self.show(folder);
    }

    fn step(self: &Rc<Self>, backwards: bool) {
        let from = self.current.borrow().clone();
        let next = {
            let mut history = self.history.borrow_mut();
            let (back, forward) = &mut *history;
            let (take, keep) = if backwards { (back, forward) } else { (forward, back) };
            take.pop().inspect(|_| keep.push(from))
        };
        if let Some(folder) = next {
            self.show(folder);
        }
    }

    fn path_of(&self, row: &gtk::TreePath) -> Option<PathBuf> {
        let iter = self.store.iter(row)?;
        self.store.value(&iter, 2).get::<String>().ok().map(PathBuf::from)
    }

    fn open(self: &Rc<Self>, path: PathBuf) {
        if path.is_dir() {
            self.go(path);
            return;
        }
        let uri = gio::File::for_path(&path).uri();
        if let Err(error) = gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE) {
            self.complain(&format!("Could not open this file.\n{error}"));
        }
    }

    fn complain(&self, message: &str) {
        let dialog = gtk::MessageDialog::new(
            Some(&self.window),
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Error,
            gtk::ButtonsType::Close,
            message,
        );
        dialog.run();
        dialog.close();
    }

    /// Asks for a file name; `None` if cancelled or not a usable name.
    fn ask_name(&self, heading: &str, start: &str) -> Option<String> {
        let dialog = gtk::Dialog::with_buttons(
            Some(heading),
            Some(&self.window),
            gtk::DialogFlags::MODAL,
            &[("Cancel", gtk::ResponseType::Cancel), ("OK", gtk::ResponseType::Ok)],
        );
        dialog.set_default_response(gtk::ResponseType::Ok);
        let entry = gtk::Entry::new();
        entry.set_text(start);
        entry.set_activates_default(true);
        dialog.content_area().add(&entry);
        dialog.show_all();
        let answer = dialog.run();
        let name = entry.text().trim().to_string();
        dialog.close();
        let usable = !name.is_empty() && !name.contains('/') && name != "." && name != "..";
        (answer == gtk::ResponseType::Ok && usable).then_some(name)
    }

    fn new_folder(&self) {
        if let Some(name) = self.ask_name("New folder", "New folder") {
            let folder = self.current.borrow().join(name);
            if let Err(error) = fs::create_dir(folder) {
                self.complain(&format!("Could not make the folder.\n{error}"));
            }
            self.reload();
        }
    }

    fn rename(&self, path: &Path) {
        let old = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if let Some(name) = self.ask_name("Rename", &old) {
            let target = path.with_file_name(&name);
            // Never replace another file by accident.
            if name != old && target.exists() {
                self.complain("Something with that name is already here.");
            } else if let Err(error) = fs::rename(path, target) {
                self.complain(&format!("Could not rename.\n{error}"));
            }
            self.reload();
        }
    }

    fn move_to_trash(&self, path: &Path) {
        if let Err(error) = gio::File::for_path(path).trash(gio::Cancellable::NONE) {
            self.complain(&format!("Could not move this to the Trash.\n{error}"));
        }
        self.reload();
    }

    fn menu(self: &Rc<Self>, target: Option<PathBuf>, event: &gdk::EventButton) {
        let menu = gtk::Menu::new();
        let add = |label: &str, action: Box<dyn Fn(&Rc<Files>)>| {
            let item = gtk::MenuItem::with_label(label);
            let files = self.clone();
            item.connect_activate(move |_| action(&files));
            menu.append(&item);
        };
        if let Some(path) = target {
            let (open, rename, trash) = (path.clone(), path.clone(), path);
            add("Open", Box::new(move |files| files.open(open.clone())));
            add("Rename", Box::new(move |files| files.rename(&rename)));
            add("Move to Trash", Box::new(move |files| files.move_to_trash(&trash)));
        }
        add("New folder", Box::new(|files| files.new_folder()));
        // Copying and moving are not built yet, so offer the classic file manager.
        add(
            "Copy or move files…",
            Box::new(|files| {
                let folder = files.current.borrow().clone();
                if let Err(error) = Command::new("pcmanfm").arg(folder).spawn() {
                    files.complain(&format!("Could not open it.\n{error}"));
                }
            }),
        );
        menu.show_all();
        menu.popup_at_pointer(Some(event));
    }

    fn set_list_view(&self, list: bool) {
        self.list_view.replace(list);
        self.view.set_item_orientation(if list { gtk::Orientation::Horizontal } else { gtk::Orientation::Vertical });
        self.view.set_columns(if list { 1 } else { -1 });
        self.view.set_item_width(if list { -1 } else { 96 });
        self.view.set_row_spacing(if list { 0 } else { 14 });
        self.reload();
    }
}

fn button(label: &str, class: &str) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    if !class.is_empty() {
        button.style_context().add_class(class);
    }
    button.set_valign(gtk::Align::Center);
    button
}

fn main() {
    gtk::init().expect("no display to draw on");

    let style = gtk::CssProvider::new();
    style.load_from_data(CSS.as_bytes()).expect("built-in style is invalid");
    if let Some(screen) = gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(&screen, &style, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }

    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_default_size(880, 540);
    window.set_app_paintable(false);
    if let Some(visual) = WidgetExt::screen(&window).and_then(|s| s.rgba_visual()) {
        window.set_visual(Some(&visual));
    }

    // Title bar: window buttons, back and forward, folder name, views, search.
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    bar.style_context().add_class("titlebar");
    let controls = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    controls.set_size_request(SIDEBAR - 14, -1);
    let close = button("×", "wm");
    let hide = button("−", "wm");
    let max = button("+", "wm");
    close.style_context().add_class("close");
    hide.style_context().add_class("hide");
    max.style_context().add_class("max");
    let owner = window.clone();
    close.connect_clicked(move |_| owner.close());
    let owner = window.clone();
    hide.connect_clicked(move |_| owner.iconify());
    let owner = window.clone();
    max.connect_clicked(move |_| {
        if owner.is_maximized() {
            owner.unmaximize();
        } else {
            owner.maximize();
        }
    });
    for control in [&close, &hide, &max] {
        controls.pack_start(control, false, false, 0);
    }
    let back = button("‹", "");
    let forward = button("›", "");
    let title = gtk::Label::new(None);
    title.style_context().add_class("title");
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Search"));
    let views = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    views.style_context().add_class("views");
    let icons_button = button("Icons", "here");
    let list_button = button("List", "");
    views.pack_start(&icons_button, false, false, 0);
    views.pack_start(&list_button, false, false, 0);
    bar.pack_start(&controls, false, false, 0);
    bar.pack_start(&back, false, false, 0);
    bar.pack_start(&forward, false, false, 0);
    bar.pack_start(&title, false, false, 6);
    bar.pack_end(&search, false, false, 0);
    bar.pack_end(&views, false, false, 6);
    window.set_titlebar(Some(&bar));

    // Sidebar with the usual places.
    let home = glib::home_dir();
    let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 4);
    sidebar.style_context().add_class("sidebar");
    sidebar.set_size_request(SIDEBAR, -1);
    let heading = gtk::Label::new(Some("Places"));
    heading.style_context().add_class("heading");
    heading.set_xalign(0.0);
    sidebar.pack_start(&heading, false, false, 0);
    let mut places = Vec::new();
    for (label, folder) in [
        ("Home", ""),
        ("Documents", "Documents"),
        ("Downloads", "Downloads"),
        ("Pictures", "Pictures"),
        ("Music", "Music"),
        ("Trash", ".local/share/Trash/files"),
    ] {
        let path = if folder.is_empty() { home.clone() } else { home.join(folder) };
        if let Err(error) = fs::create_dir_all(&path) {
            eprintln!("could not create {}: {error}", path.display());
        }
        let place = button(label, "");
        if let Some(text) = place.child().and_then(|c| c.downcast::<gtk::Label>().ok()) {
            text.set_xalign(0.0);
        }
        sidebar.pack_start(&place, false, false, 0);
        places.push((path, place));
    }

    let store = gtk::ListStore::new(&[Pixbuf::static_type(), String::static_type(), String::static_type()]);
    let view = gtk::IconView::with_model(&store);
    view.set_pixbuf_column(0);
    view.set_text_column(1);
    view.set_item_width(96);
    view.set_row_spacing(14);
    IconViewExt::set_margin(&view, 14);
    let scroller = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroller.add(&view);
    let status = gtk::Label::new(None);
    status.style_context().add_class("status");
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.pack_start(&scroller, true, true, 0);
    content.pack_start(&status, false, false, 0);
    let body = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    body.pack_start(&sidebar, false, false, 0);
    body.pack_start(&content, true, true, 0);
    window.add(&body);

    let files = Rc::new(Files {
        window: window.clone(),
        view: view.clone(),
        store,
        title,
        status,
        search: search.clone(),
        back: back.clone(),
        forward: forward.clone(),
        places,
        current: RefCell::new(home.clone()),
        history: RefCell::new((Vec::new(), Vec::new())),
        monitor: RefCell::new(None),
        list_view: RefCell::new(false),
    });

    for (path, place) in &files.places {
        let (this, path) = (Rc::downgrade(&files), path.clone());
        place.connect_clicked(move |_| {
            if let Some(files) = this.upgrade() {
                files.go(path.clone());
            }
        });
    }
    let this = files.clone();
    back.connect_clicked(move |_| this.step(true));
    let this = files.clone();
    forward.connect_clicked(move |_| this.step(false));
    let this = files.clone();
    search.connect_changed(move |_| this.reload());
    let (this, other) = (files.clone(), list_button.clone());
    icons_button.connect_clicked(move |me| {
        me.style_context().add_class("here");
        other.style_context().remove_class("here");
        this.set_list_view(false);
    });
    let (this, other) = (files.clone(), icons_button.clone());
    list_button.connect_clicked(move |me| {
        me.style_context().add_class("here");
        other.style_context().remove_class("here");
        this.set_list_view(true);
    });
    let this = files.clone();
    view.connect_item_activated(move |_, row| {
        if let Some(path) = this.path_of(row) {
            this.open(path);
        }
    });
    let this = files.clone();
    view.connect_button_press_event(move |view, event| {
        if event.button() != 3 {
            return glib::Propagation::Proceed;
        }
        let (x, y) = event.position();
        let row = view.path_at_pos(x as i32, y as i32);
        view.unselect_all();
        if let Some(row) = &row {
            view.select_path(row);
        }
        let target = row.and_then(|row| this.path_of(&row));
        this.menu(target, event);
        glib::Propagation::Stop
    });

    window.connect_destroy(|_| gtk::main_quit());

    // Open the folder given on the command line, or Home.
    let start = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
        .unwrap_or(home);
    window.show_all();
    files.show(start);
    gtk::main();
}
