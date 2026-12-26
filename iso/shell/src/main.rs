//! The Anadome desktop: menu bar, widgets, dock and app launcher.

use std::process::Command;
use std::rc::Rc;

use gtk::gdk;
use gtk::gdk_pixbuf::Pixbuf;
use gtk::glib;
use gtk::prelude::*;

const ICONS: &str = "/usr/share/anadome/icons";
const CSS: &str = "
  * { font-family: Inter; color: #16232B; }
  .bar { background: rgba(247,248,251,0.55); padding: 0 8px; }
  .glass { background: rgba(255,255,255,0.45); border: 1px solid rgba(255,255,255,0.8); border-radius: 22px; padding: 8px; }
  .sheet { background: rgba(247,248,251,0.80); }
  button { background: none; border: none; box-shadow: none; padding: 4px; }
  button:hover { background: rgba(47,111,237,0.14); border-radius: 12px; }
  entry { background: rgba(255,255,255,0.9); border: none; border-radius: 14px; padding: 8px 14px; }
  .day { font-size: 52px; font-weight: 600; }
";

/// Label, icon file name, program and arguments.
const APPS: &[(&str, &str, &[&str])] = &[
    ("Files", "files", &["anadome-files"]),
    ("Web", "web", &["firefox-esr"]),
    ("Notes", "note", &["mousepad"]),
    ("Photos", "photo", &["ristretto"]),
    ("Music", "music", &["audacious"]),
    ("Terminal", "term", &["lxterminal"]),
    ("Settings", "set", &["xfce4-settings-manager"]),
    ("Install Claude", "get", &["firefox-esr", "https://code.claude.com/docs/en/desktop-linux"]),
];

fn launch(command: &[&str]) {
    match Command::new(command[0]).args(&command[1..]).spawn() {
        // Wait in the background so closed apps do not linger as zombies.
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(error) => eprintln!("could not start {}: {error}", command[0]),
    }
}

fn icon(name: &str, size: i32) -> gtk::Image {
    let pixbuf = Pixbuf::from_file_at_size(format!("{ICONS}/{name}.svg"), size, size);
    if let Err(error) = &pixbuf {
        eprintln!("icon {name}: {error}");
    }
    gtk::Image::from_pixbuf(pixbuf.ok().as_ref())
}

/// A borderless, see-through window of the given kind.
fn surface(hint: gdk::WindowTypeHint) -> gtk::Window {
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_decorated(false);
    window.set_type_hint(hint);
    window.set_skip_taskbar_hint(true);
    window.set_app_paintable(true);
    if let Some(visual) = WidgetExt::screen(&window).and_then(|s| s.rgba_visual()) {
        window.set_visual(Some(&visual));
    }
    window.stick();
    window
}

fn row(class: &str, spacing: i32) -> gtk::Box {
    let boxed = gtk::Box::new(gtk::Orientation::Horizontal, spacing);
    boxed.style_context().add_class(class);
    boxed
}

fn now(format: &str) -> String {
    glib::DateTime::now_local()
        .and_then(|time| time.format(format))
        .map(|text| text.to_string())
        .unwrap_or_default()
}

fn menu_bar(width: i32, launcher: Rc<gtk::Window>) -> gtk::Window {
    let window = surface(gdk::WindowTypeHint::Dock);
    let bar = row("bar", 12);
    let start = gtk::Button::new();
    start.add(&icon("logo", 18));
    start.connect_clicked(move |_| {
        if launcher.is_visible() {
            launcher.hide();
        } else {
            launcher.show_all();
            launcher.present();
        }
    });
    bar.pack_start(&start, false, false, 0);
    bar.pack_start(&gtk::Label::new(Some("Anadome")), false, false, 0);
    let clock = gtk::Label::new(Some(&now("%a %-d %b  %H:%M")));
    bar.pack_end(&clock, false, false, 6);
    glib::timeout_add_seconds_local(5, move || {
        clock.set_text(&now("%a %-d %b  %H:%M"));
        glib::ControlFlow::Continue
    });
    window.add(&bar);
    window.set_size_request(width, 30);
    window.move_(0, 0);
    window
}

fn widgets() -> gtk::Window {
    let window = surface(gdk::WindowTypeHint::Utility);
    window.set_keep_below(true);
    window.set_accept_focus(false);
    let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
    card.style_context().add_class("glass");
    let month = gtk::Label::new(Some(&now("%B")));
    let day = gtk::Label::new(Some(&now("%-d")));
    day.style_context().add_class("day");
    let weekday = gtk::Label::new(Some(&now("%A")));
    for label in [&month, &day, &weekday] {
        card.pack_start(label, false, false, 0);
    }
    glib::timeout_add_seconds_local(60, move || {
        month.set_text(&now("%B"));
        day.set_text(&now("%-d"));
        weekday.set_text(&now("%A"));
        glib::ControlFlow::Continue
    });
    window.add(&card);
    window.set_size_request(180, 150);
    window.move_(28, 56);
    window
}

fn app_button(name: &str, size: i32, command: &'static [&'static str]) -> gtk::Button {
    let button = gtk::Button::new();
    button.add(&icon(name, size));
    button.connect_clicked(move |_| launch(command));
    button
}

fn dock(width: i32, height: i32) -> gtk::Window {
    let window = surface(gdk::WindowTypeHint::Dock);
    let shelf = row("glass", 6);
    for &(label, name, command) in APPS {
        let button = app_button(name, 48, command);
        button.set_tooltip_text(Some(label));
        shelf.pack_start(&button, false, false, 0);
    }
    window.add(&shelf);
    // Keep the dock centred whatever size the icons turn out to be.
    window.connect_size_allocate(move |window, area| {
        window.move_((width - area.width()) / 2, height - area.height() - 8);
    });
    window
}

fn launcher(width: i32, height: i32) -> gtk::Window {
    let window = surface(gdk::WindowTypeHint::Dialog);
    window.set_keep_above(true);
    let sheet = gtk::Box::new(gtk::Orientation::Vertical, 40);
    sheet.style_context().add_class("sheet");

    let search = gtk::Entry::new();
    search.set_placeholder_text(Some("Search apps"));
    search.set_width_chars(36);
    search.set_halign(gtk::Align::Center);
    search.set_margin_top(70);

    let grid = gtk::FlowBox::new();
    grid.set_selection_mode(gtk::SelectionMode::None);
    grid.set_max_children_per_line(5);
    grid.set_min_children_per_line(5);
    grid.set_halign(gtk::Align::Center);
    grid.set_valign(gtk::Align::Start);
    grid.set_column_spacing(40);
    grid.set_row_spacing(30);

    let mut entries = Vec::new();
    for &(label, name, command) in APPS {
        let button = gtk::Button::new();
        let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
        content.add(&icon(name, 88));
        content.add(&gtk::Label::new(Some(label)));
        button.add(&content);
        let owner = window.clone();
        button.connect_clicked(move |_| {
            owner.hide();
            launch(command);
        });
        grid.add(&button);
        entries.push((label.to_lowercase(), button));
    }
    search.connect_changed(move |entry| {
        let wanted = entry.text().to_lowercase();
        for (label, button) in &entries {
            if let Some(child) = button.parent() {
                child.set_visible(label.contains(&wanted));
            }
        }
    });

    sheet.pack_start(&search, false, false, 0);
    sheet.pack_start(&grid, true, true, 0);
    window.add(&sheet);
    // Start each visit with an empty search.
    window.connect_show(move |_| search.set_text(""));
    window.set_size_request(width, height - 30);
    window.move_(0, 30);
    window.connect_key_press_event(|window, event| {
        if event.keyval() == gdk::keys::constants::Escape {
            window.hide();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window
}

fn main() {
    gtk::init().expect("no display to draw on");

    let style = gtk::CssProvider::new();
    style.load_from_data(CSS.as_bytes()).expect("built-in style is invalid");
    if let Some(screen) = gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(&screen, &style, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }

    let (width, height) = gdk::Display::default()
        .and_then(|display| display.primary_monitor().or_else(|| display.monitor(0)))
        .map(|monitor| (monitor.geometry().width(), monitor.geometry().height()))
        .expect("no monitor found");

    let launcher = Rc::new(launcher(width, height));
    for window in [menu_bar(width, launcher.clone()), widgets(), dock(width, height)] {
        window.show_all();
    }
    gtk::main();
}
