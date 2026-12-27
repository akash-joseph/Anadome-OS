//! Anadome Web: our own browser window on the WebKit engine.

use std::cell::RefCell;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;

use gtk::gdk;
use gtk::glib;
use gtk::prelude::*;
use webkit2gtk::{
    CookieManagerExt, CookiePersistentStorage, DownloadExt, NavigationPolicyDecision,
    NavigationPolicyDecisionExt, PolicyDecisionExt, PolicyDecisionType, ResponsePolicyDecision,
    ResponsePolicyDecisionExt, URIRequestExt, WebContext, WebContextExt, WebView, WebViewExt,
};

const CSS: &str = "
  * { font-family: Inter; }
  .titlebar { background: #F7F8FB; border: none; box-shadow: none; padding: 8px 14px; border-radius: 14px 14px 0 0; }
  .titlebar button, notebook tab button { background-image: none; background-color: transparent; border: none; box-shadow: none; text-shadow: none; border-radius: 10px; padding: 4px 9px; color: #16232B; }
  .titlebar button:hover, notebook tab button:hover { background-color: rgba(47,111,237,0.12); }
  .titlebar button:disabled label { color: #A8B0BA; }
  .titlebar button.wm { min-width: 14px; min-height: 14px; padding: 0; border-radius: 7px; font-size: 11px; }
  .titlebar button.wm label { color: transparent; }
  .titlebar button.wm:hover label { color: rgba(0,0,0,0.6); }
  .titlebar button.close { background-color: #FF5F57; }
  .titlebar button.hide { background-color: #FEBC2E; }
  .titlebar button.max { background-color: #28C840; }
  entry { background: rgba(22,35,43,0.06); border: none; box-shadow: none; border-radius: 14px; padding: 4px 10px; color: #16232B; }
  entry progress { border-color: #2F6FED; border-bottom-width: 2px; background: none; }
  notebook header { background: #F7F8FB; border-bottom: 1px solid rgba(22,35,43,0.10); }
  notebook tab { padding: 4px 8px; }
  notebook tab:checked { box-shadow: inset 0 -2px #2F6FED; }
  .note { padding: 6px 12px; background: #16232B; color: #ffffff; }
";

const START_PAGE: &str = "<!DOCTYPE html><meta charset=utf-8><title>New tab</title>
<body style='margin:0;height:100vh;display:flex;align-items:center;justify-content:center;\
background:linear-gradient(#F7F8FB,#C3D6FF);font:300 40px Inter,sans-serif;color:#16232B;letter-spacing:8px'>ANADOME";

struct Browser {
    window: gtk::Window,
    tabs: gtk::Notebook,
    address: gtk::Entry,
    back: gtk::Button,
    forward: gtk::Button,
    reload: gtk::Button,
    note: gtk::Label,
    context: WebContext,
    start: RefCell<Option<String>>,
}

fn data_file(name: &str) -> PathBuf {
    let folder = glib::user_data_dir().join("anadome");
    if let Err(error) = fs::create_dir_all(&folder) {
        eprintln!("could not create {}: {error}", folder.display());
    }
    folder.join(name)
}

/// Turns what was typed into an address, or into a web search.
fn address_for(typed: &str) -> String {
    let text = typed.trim();
    if ["http://", "https://", "file://", "about:"].iter().any(|start| text.starts_with(start)) {
        return text.to_string();
    }
    if !text.contains(' ') && (text.contains('.') || text.starts_with("localhost")) {
        return format!("https://{text}");
    }
    let query: String = text
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
                (byte as char).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect();
    format!("https://duckduckgo.com/?q={query}")
}

/// Saved bookmarks as (address, title).
fn bookmarks() -> Vec<(String, String)> {
    fs::read_to_string(data_file("bookmarks.tsv"))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(address, title)| (address.to_string(), title.to_string()))
        .collect()
}

impl Browser {
    fn current(&self) -> Option<WebView> {
        self.tabs.nth_page(self.tabs.current_page())?.downcast().ok()
    }

    /// Makes the toolbar describe the given page.
    fn describe(&self, view: &WebView) {
        let uri = view.uri().map(|u| u.to_string()).unwrap_or_default();
        let shown = if uri == "about:blank" { "" } else { uri.as_str() };
        if !self.address.has_focus() || shown.is_empty() {
            self.address.set_text(shown);
        }
        let lock = if uri.starts_with("https://") {
            Some("channel-secure-symbolic")
        } else if uri.starts_with("http://") {
            Some("channel-insecure-symbolic")
        } else {
            None
        };
        self.address.set_icon_from_icon_name(gtk::EntryIconPosition::Primary, lock);
        self.back.set_sensitive(view.can_go_back());
        self.forward.set_sensitive(view.can_go_forward());
        self.reload.set_label(if view.is_loading() { "×" } else { "⟳" });
        let progress = if view.is_loading() { view.estimated_load_progress() } else { 0.0 };
        self.address.set_progress_fraction(progress);
        let title = view.title().map(|t| t.to_string()).filter(|t| !t.is_empty());
        self.window.set_title(title.as_deref().unwrap_or("Anadome Web"));
    }

    fn describe_if_current(&self, view: &WebView) {
        if self.current().as_ref() == Some(view) {
            self.describe(view);
        }
    }

    fn new_tab(self: &Rc<Self>, address: Option<&str>) {
        let view = WebView::with_context(&self.context);

        let title = gtk::Label::new(Some("New tab"));
        title.set_width_chars(16);
        title.set_max_width_chars(16);
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let close = gtk::Button::with_label("×");
        let label = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        label.pack_start(&title, true, true, 0);
        label.pack_start(&close, false, false, 0);
        label.show_all();

        let (browser, page) = (self.clone(), view.clone());
        close.connect_clicked(move |_| browser.close_tab(&page));

        let browser = self.clone();
        view.connect_title_notify(move |view| {
            let text = view.title().map(|t| t.to_string()).unwrap_or_default();
            title.set_text(if text.is_empty() { "New tab" } else { &text });
            browser.describe_if_current(view);
        });
        let browser = self.clone();
        view.connect_uri_notify(move |view| browser.describe_if_current(view));
        let browser = self.clone();
        view.connect_estimated_load_progress_notify(move |view| browser.describe_if_current(view));
        let browser = self.clone();
        view.connect_load_changed(move |view, _| browser.describe_if_current(view));

        let browser = self.clone();
        view.connect_decide_policy(move |_, decision, kind| match kind {
            // Links that ask for a new window open as a new tab.
            PolicyDecisionType::NewWindowAction => {
                let target = decision
                    .downcast_ref::<NavigationPolicyDecision>()
                    .and_then(|d| d.navigation_action())
                    .and_then(|action| action.request())
                    .and_then(|request| request.uri());
                decision.ignore();
                if let Some(target) = target {
                    browser.new_tab(Some(target.as_str()));
                }
                true
            }
            // Files the engine cannot display are downloaded.
            PolicyDecisionType::Response => {
                let unsupported = decision
                    .downcast_ref::<ResponsePolicyDecision>()
                    .is_some_and(|d| !d.is_mime_type_supported());
                if unsupported {
                    decision.download();
                }
                unsupported
            }
            _ => false,
        });

        let number = self.tabs.append_page(&view, Some(&label));
        self.tabs.set_tab_reorderable(&view, true);
        match address {
            Some(address) => view.load_uri(address),
            None => view.load_html(START_PAGE, None),
        }
        view.show();
        self.tabs.set_current_page(Some(number));
        if address.is_none() {
            self.address.grab_focus();
        }
    }

    fn close_tab(&self, view: &WebView) {
        if self.tabs.n_pages() <= 1 {
            self.window.close();
        } else if let Some(number) = self.tabs.page_num(view) {
            self.tabs.remove_page(Some(number));
        }
    }

    fn say(&self, message: &str) {
        self.note.set_text(message);
        self.note.show();
        let note = self.note.clone();
        glib::timeout_add_seconds_local_once(6, move || note.hide());
    }

    fn add_bookmark(&self) {
        let Some(view) = self.current() else { return };
        let Some(address) = view.uri().filter(|u| u.starts_with("http")) else { return };
        if bookmarks().iter().any(|(saved, _)| saved == address.as_str()) {
            self.say("Already bookmarked");
            return;
        }
        let title = view.title().map(|t| t.replace(['\t', '\n'], " ")).unwrap_or_default();
        let saved = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(data_file("bookmarks.tsv"))
            .and_then(|mut file| writeln!(file, "{address}\t{title}"));
        match saved {
            Ok(()) => self.say("Bookmarked"),
            Err(error) => self.say(&format!("Could not save the bookmark: {error}")),
        }
    }

    fn menu(self: &Rc<Self>, anchor: &gtk::Button) {
        let menu = gtk::Menu::new();
        for (address, title) in bookmarks() {
            let item = gtk::MenuItem::with_label(if title.is_empty() { &address } else { &title });
            let browser = self.clone();
            item.connect_activate(move |_| {
                if let Some(view) = browser.current() {
                    view.load_uri(&address);
                }
            });
            menu.append(&item);
        }
        menu.append(&gtk::SeparatorMenuItem::new());
        // Firefox stays available for banking and anything that does not work here yet.
        let firefox = gtk::MenuItem::with_label("Open this page in Firefox");
        let browser = self.clone();
        firefox.connect_activate(move |_| {
            let address = browser.current().and_then(|v| v.uri()).filter(|u| u.starts_with("http"));
            let mut command = Command::new("firefox-esr");
            if let Some(address) = address {
                command.arg(address.as_str());
            }
            match command.spawn() {
                Ok(mut child) => {
                    std::thread::spawn(move || child.wait());
                }
                Err(error) => browser.say(&format!("Could not start Firefox: {error}")),
            }
        });
        menu.append(&firefox);
        menu.show_all();
        menu.popup_at_widget(anchor, gdk::Gravity::SouthEast, gdk::Gravity::NorthEast, None);
    }
}

fn button(label: &str, tip: &str) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.set_tooltip_text(Some(tip));
    button.set_valign(gtk::Align::Center);
    button
}

fn window_button(label: &str, class: &str) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.style_context().add_class("wm");
    button.style_context().add_class(class);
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

    let context = WebContext::default().expect("no web engine");
    // Web pages run walled off from the rest of the system. Must be set before the first page.
    context.set_sandbox_enabled(true);
    if let Some(cookies) = context.cookie_manager() {
        let file = data_file("cookies.sqlite");
        cookies.set_persistent_storage(&file.to_string_lossy(), CookiePersistentStorage::Sqlite);
    }

    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_default_size(1100, 700);

    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    bar.style_context().add_class("titlebar");
    let close = window_button("×", "close");
    let hide = window_button("−", "hide");
    let max = window_button("+", "max");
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
    let back = button("‹", "Back");
    let forward = button("›", "Forward");
    let reload = button("⟳", "Reload");
    let address = gtk::Entry::new();
    address.set_placeholder_text(Some("Search or enter address"));
    let star = button("☆", "Bookmark this page");
    let plus = button("+", "New tab");
    let more = button("⋯", "Bookmarks and more");
    for control in [&close, &hide, &max, &back, &forward, &reload] {
        bar.pack_start(control, false, false, 0);
    }
    bar.pack_start(&address, true, true, 8);
    for control in [&star, &plus, &more] {
        bar.pack_start(control, false, false, 0);
    }
    window.set_titlebar(Some(&bar));

    let tabs = gtk::Notebook::new();
    tabs.set_scrollable(true);
    tabs.set_show_border(false);
    let note = gtk::Label::new(None);
    note.style_context().add_class("note");
    note.set_no_show_all(true);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.pack_start(&tabs, true, true, 0);
    body.pack_start(&note, false, false, 0);
    window.add(&body);

    let browser = Rc::new(Browser {
        window: window.clone(),
        tabs: tabs.clone(),
        address: address.clone(),
        back: back.clone(),
        forward: forward.clone(),
        reload: reload.clone(),
        note,
        context: context.clone(),
        start: RefCell::new(std::env::args().nth(1)),
    });

    let this = browser.clone();
    context.connect_download_started(move |_, download| {
        this.say("Downloading…");
        let browser = this.clone();
        download.connect_finished(move |_| browser.say("Download finished. Look in your Downloads or Home folder."));
    });
    let this = browser.clone();
    back.connect_clicked(move |_| {
        if let Some(view) = this.current() {
            view.go_back();
        }
    });
    let this = browser.clone();
    forward.connect_clicked(move |_| {
        if let Some(view) = this.current() {
            view.go_forward();
        }
    });
    let this = browser.clone();
    reload.connect_clicked(move |_| {
        if let Some(view) = this.current() {
            if view.is_loading() {
                view.stop_loading();
            } else {
                view.reload();
            }
        }
    });
    let this = browser.clone();
    address.connect_activate(move |entry| {
        let typed = entry.text();
        if typed.trim().is_empty() {
            return;
        }
        if let Some(view) = this.current() {
            view.load_uri(&address_for(&typed));
            view.grab_focus();
        }
    });
    let this = browser.clone();
    star.connect_clicked(move |_| this.add_bookmark());
    let this = browser.clone();
    plus.connect_clicked(move |_| this.new_tab(None));
    let this = browser.clone();
    more.connect_clicked(move |button| this.menu(button));
    let this = browser.clone();
    tabs.connect_switch_page(move |_, page, _| {
        if let Some(view) = page.downcast_ref::<WebView>() {
            this.describe(view);
        }
    });

    let this = browser.clone();
    window.connect_key_press_event(move |_, event| {
        let control = event.state().contains(gdk::ModifierType::CONTROL_MASK);
        let key = event.keyval().to_unicode().map(|c| c.to_ascii_lowercase());
        match key {
            Some('t') if control => this.new_tab(None),
            Some('w') if control => {
                if let Some(view) = this.current() {
                    this.close_tab(&view);
                }
            }
            Some('l') if control => this.address.grab_focus(),
            Some('r') if control => {
                if let Some(view) = this.current() {
                    view.reload();
                }
            }
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    window.connect_destroy(|_| gtk::main_quit());

    window.show_all();
    let start = browser.start.take().map(|typed| address_for(&typed));
    browser.new_tab(start.as_deref());
    gtk::main();
}
