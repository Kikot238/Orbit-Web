#![windows_subsystem = "windows"]

mod certificate;
mod clipboard;
mod extensions;
mod mail;
mod profile;
#[cfg(test)]
mod runtime_tests;
mod tasks;
mod vault;
mod view;
mod window;

use anyhow::{Context, Result, bail, ensure};
use certificate::{NavigationResult, Page};
use profile::{Link, Profile, destination, web_url};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{cell::RefCell, collections::VecDeque, env, fs, path::PathBuf};
use view::View;
use webview2_com::{
    CreateCoreWebView2ControllerCompletedHandler, Microsoft::Web::WebView2::Win32::*, take_pwstr,
};
use windows::{
    Win32::{
        Foundation::*,
        System::Com::*,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::{BOOL, HSTRING, Interface, PWSTR, w},
};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Command {
    action: String,
    value: String,
    title: String,
    id: u32,
    links: Vec<Link>,
    secret: String,
}

enum Event {
    Maintenance,
    Lock,
    HistoryCleared,
    Layout,
    Command(Command),
    Created(u32, Option<ICoreWebView2Controller>),
    Starting(u32, u64),
    Changed(u32),
    Finished(u32, u64, NavigationResult),
    Notice(&'static str),
}

// Defer COM calls until the WebView2 callback returns. The window and all controllers
// belong to this single-threaded apartment, including their event handlers.
thread_local! {
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
}

fn enqueue(hwnd: HWND, event: Event) {
    EVENTS.with_borrow_mut(|q| q.push_back(event));
    unsafe {
        let _ = PostMessageW(Some(hwnd), window::WAKE, WPARAM(0), LPARAM(0));
    }
}

#[derive(Serialize)]
struct Tab {
    id: u32,
    title: String,
    url: String,
    loading: bool,
    back: bool,
    forward: bool,
    zoom: i32,
    muted: bool,
    discarded: bool,
    page: Page,
    #[serde(skip)]
    nav: u64,
    #[serde(skip)]
    view: Option<View>,
    #[serde(skip)]
    creating: bool,
}

impl Tab {
    fn new(id: u32) -> Self {
        Self {
            id,
            title: "New Tab".into(),
            url: String::new(),
            loading: false,
            back: false,
            forward: false,
            zoom: 100,
            muted: false,
            discarded: false,
            page: Page::Standard,
            nav: 0,
            view: None,
            creating: false,
        }
    }

    fn refresh(&mut self) -> Result<()> {
        let Some(view) = self.view.as_ref() else {
            return Ok(());
        };
        unsafe {
            let mut s = PWSTR::null();
            view.web.Source(&mut s)?;
            let source = take_pwstr(s);
            let mut b = BOOL(0);
            view.web.CanGoBack(&mut b)?;
            self.back = b.as_bool();
            view.web.CanGoForward(&mut b)?;
            self.forward = b.as_bool();
            view.web.DocumentTitle(&mut s)?;
            let title = take_pwstr(s);
            if source == "about:blank" || source.is_empty() {
                self.url.clear();
                self.title = "New Tab".into();
            } else {
                self.url = source;
                self.title = if self.page.blocked() {
                    "Privacy warning".into()
                } else if title.is_empty() {
                    self.url.chars().take(120).collect()
                } else {
                    title.chars().take(180).collect()
                };
            }
        }
        Ok(())
    }
}

struct Browser {
    vault: vault::Vault,
    mailbox: Option<mail::Archive>,
    private: bool,
    hwnd: HWND,
    content: HWND,
    env: ICoreWebView2Environment,
    shell: View,
    tabs: Vec<Tab>,
    active: usize,
    next_id: u32,
    closed: VecDeque<String>,
    panel: String,
    profile: Profile,
    path: PathBuf,
    ready: bool,
}

impl Browser {
    fn with_site_view<T>(&self, f: impl FnOnce(&View) -> Result<T>) -> Result<T> {
        if let Some(view) = self.tabs.iter().find_map(|t| t.view.as_ref()) {
            return f(view);
        }
        // Nothing stays resident just to manage extensions or clear an idle profile.
        let temporary = View::blank(self.content, &self.env, self.private, false)?;
        f(&temporary)
    }

    fn lock_vault(&mut self) -> Result<()> {
        self.vault.lock();
        if self.panel == "vault" && !self.private {
            let data = self.vault.handle("vaultState", 0, "", "", "")?;
            self.send(data)?;
        }
        Ok(())
    }
    fn layout(&self) -> Result<()> {
        unsafe {
            let minimized = IsIconic(self.hwnd).as_bool();
            self.shell.memory_target(minimized && self.profile.saver);
            if minimized {
                for t in &self.tabs {
                    if let Some(view) = &t.view {
                        view.background(self.profile.saver);
                        view.controller.SetIsVisible(false)?;
                    }
                }
                return Ok(());
            }
            let mut area = RECT::default();
            GetClientRect(self.hwnd, &mut area)?;
            self.shell.controller.SetBounds(area)?;
            let scale = |px: i32| (px * GetDpiForWindow(self.hwnd) as i32 + 48) / 96;
            let top = scale(92);
            let side = if self.panel.is_empty() { 0 } else { scale(324) };
            let width = (area.right - side).max(1);
            let height = (area.bottom - top).max(1);
            let active = &self.tabs[self.active];
            let visible = !active.url.is_empty() && active.view.is_some() && !active.page.blocked();
            for tab in &self.tabs {
                if let Some(view) = &tab.view {
                    let show = visible && tab.id == active.id;
                    if show {
                        view.controller.SetBounds(RECT {
                            left: 0,
                            top: 0,
                            right: width,
                            bottom: height,
                        })?;
                    }
                    view.background(!show && self.profile.saver);
                    view.controller.SetIsVisible(show)?;
                }
            }
            let flags = if visible {
                SWP_SHOWWINDOW
            } else {
                SWP_HIDEWINDOW
            };
            SetWindowPos(
                self.content,
                Some(HWND_TOP),
                0,
                top,
                width,
                height,
                flags | SWP_NOACTIVATE,
            )?;
        }
        Ok(())
    }

    fn send(&self, mut value: serde_json::Value) -> Result<()> {
        use zeroize::{Zeroize, Zeroizing};
        let raw = Zeroizing::new(value.to_string());
        if let Some(serde_json::Value::String(password)) = value.pointer_mut("/login/password") {
            password.zeroize();
        }
        unsafe {
            self.shell
                .web
                .PostWebMessageAsJson(&HSTRING::from(raw.as_str()))?;
        }
        Ok(())
    }

    fn render(&self) -> Result<()> {
        self.layout()?;
        if !self.ready {
            return Ok(());
        }
        let t = &self.tabs[self.active];
        unsafe {
            let title = if self.private {
                "Incognito - Orbit".to_string()
            } else {
                format!("{} - Orbit", t.title)
            };
            SetWindowTextW(self.hwnd, &HSTRING::from(title))?;
        }
        self.send(json!({"tabs":self.tabs, "active":t.id, "panel":self.panel, "private":self.private,
            "saved": self.profile.bookmarks.iter().any(|l|l.url == t.url),
            "canReopen":!self.closed.is_empty(), "maximized":unsafe {IsZoomed(self.hwnd).as_bool()} }))?;
        self.sync_tasks()
    }

    fn sync_tasks(&self) -> Result<()> {
        if self.ready && self.panel == "tasks" {
            let data = match tasks::snapshot(&self.env) {
                Ok(rows) => json!({"tasks":rows}),
                Err(_) => json!({"taskError":"Process information is unavailable. Try Refresh."}),
            };
            self.send(data)?;
        }
        Ok(())
    }

    fn sync_profile(&self) -> Result<()> {
        // Keep large bookmark collections and browsing history out of the UI
        // until their respective panels are opened.
        let p = &self.profile;
        let bookmarks: &[Link] = if self.panel == "bookmarks" {
            &p.bookmarks
        } else {
            &[]
        };
        let history: &[Link] = if self.panel == "history" {
            &p.history
        } else {
            &[]
        };
        self.send(json!({"profile":{
            "bookmarks":bookmarks,"history":history,"shortcuts":p.shortcuts,
            "theme":p.theme,"engine":p.engine,"tracking":p.tracking,
            "passwords":p.passwords,"autofill":p.autofill,"remember":p.remember,"saver":p.saver
        }}))
    }

    fn save(&self) -> Result<()> {
        self.sync_profile()?;
        if self.private {
            return Ok(());
        }
        self.profile
            .save(&self.path)
            .context("Could not save the local profile")
    }

    fn focus(&self) -> Result<()> {
        let tab = &self.tabs[self.active];
        if tab.page.blocked() {
            self.shell.focus();
            self.send(json!({"focusWarning":true}))?;
        } else if !tab.url.is_empty()
            && let Some(page) = &tab.view
        {
            page.focus();
        } else {
            self.shell.focus();
            self.send(json!({"focus":true}))?;
        }
        Ok(())
    }

    fn navigate(&mut self, url: String) -> Result<()> {
        let tab = &mut self.tabs[self.active];
        if let Some(view) = &tab.view {
            unsafe {
                view.web.Navigate(&HSTRING::from(url))?;
            }
        } else {
            if !tab.creating {
                let hwnd = self.hwnd;
                let id = tab.id;
                let callback = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
                    move |_, ctl| {
                        enqueue(hwnd, Event::Created(id, ctl));
                        Ok(())
                    },
                ));
                view::create_controller(&self.env, self.content, self.private, &callback)?;
                tab.creating = true;
            }
            tab.title = "Loading…".into();
            tab.url = url;
            tab.loading = true;
        }
        Ok(())
    }

    fn event(&mut self, event: Event) -> Result<()> {
        match event {
            Event::Lock => return self.lock_vault(),
            Event::Maintenance => {
                self.sync_tasks()?;
                if self.vault.expire() {
                    self.lock_vault()?;
                }
                if self.profile.saver && self.tabs.len() > 1 {
                    for (i, t) in self.tabs.iter().enumerate() {
                        if i != self.active
                            && !t.loading
                            && let Some(page) = &t.view
                        {
                            page.sleep_if_idle();
                        }
                    }
                }
                return Ok(());
            }
            Event::HistoryCleared => {
                self.profile.history.clear();
                self.closed.clear();
                self.save()?;
                self.send(json!({"notice":"Browsing history cleared."}))?;
            }
            Event::Layout => {
                self.layout()?;
                unsafe {
                    self.shell.controller.NotifyParentWindowPositionChanged()?;
                    if let Some(view) = &self.tabs[self.active].view {
                        view.controller.NotifyParentWindowPositionChanged()?;
                    }
                }
                return Ok(());
            }
            Event::Command(command) => return self.command(command),
            Event::Notice(msg) => return self.send(json!({"notice":msg})),
            Event::Created(id, ctl) => {
                let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else {
                    if let Some(c) = ctl {
                        unsafe {
                            c.Close()?;
                        }
                    }
                    return Ok(());
                };
                let pending = std::mem::replace(tab, Tab::new(id)).url;
                let view = View::new(self.hwnd, ctl.context("Unable to open a web page")?)?;
                view.configure(&self.profile, self.private)?;
                view.page(self.hwnd, id)?;
                unsafe {
                    view.web.Navigate(&HSTRING::from(&pending))?;
                }
                tab.url = pending;
                tab.title = "Loading…".into();
                tab.loading = true;
                tab.view = Some(view);
                self.render()?;
                if self.tabs[self.active].id == id {
                    self.focus()?;
                }
                return Ok(());
            }
            Event::Starting(id, nav) => {
                let restore_focus = self.tabs[self.active].id == id
                    && self.tabs[self.active].page.blocked()
                    && self.panel.is_empty();
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                    tab.nav = nav;
                    tab.loading = true;
                    tab.page = Page::Standard;
                }
                if restore_focus {
                    self.render()?;
                    return self.focus();
                }
            }
            Event::Changed(id) => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                    tab.refresh()?;
                }
            }
            Event::Finished(id, nav, result) => {
                let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id && t.nav == nav) else {
                    return Ok(());
                };
                tab.loading = false;
                tab.refresh()?;
                if let NavigationResult::Certificate(reason) = result {
                    tab.page = Page::for_error(&tab.url, nav, reason);
                    if tab.page.blocked() {
                        tab.title = "Privacy warning".into();
                        if self.tabs[self.active].id == id && self.panel.is_empty() {
                            self.shell.focus();
                        }
                    }
                } else if result == NavigationResult::Loaded
                    && !self.private
                    && self.profile.remember
                    && web_url(&tab.url).is_ok()
                    && tab.url.len() < 16384
                {
                    self.profile.visit(Link::new(&tab.title, &tab.url));
                    self.save()?;
                }
            }
        }
        self.render()
    }

    fn command(&mut self, mut cmd: Command) -> Result<()> {
        let secret = zeroize::Zeroizing::new(std::mem::take(&mut cmd.secret));
        let action = cmd.action.as_str();
        if action == "vaultTouch" {
            if self.panel == "vault" && !self.private {
                if self.vault.expire() {
                    return self.lock_vault();
                }
                self.vault.touch();
            }
            return Ok(());
        }
        if action.starts_with("vault") && action != "vault" {
            ensure!(
                self.panel == "vault" && !self.private,
                "Password manager unavailable."
            );
            if self.vault.expire() {
                return self.lock_vault();
            }
            if action == "vaultCopy" {
                ensure!(self.vault.unlocked(), "Unlock the vault first.");
                self.vault.touch();
                return match clipboard::copy(self.hwnd, &secret) {
                    Ok(()) => {
                        self.send(json!({"notice":"Password copied. Paste within 30 seconds."}))
                    }
                    Err(_) => {
                        self.send(json!({"vaultError":"Could not copy the password. Try again."}))
                    }
                };
            }
            return match self
                .vault
                .handle(action, cmd.id, &cmd.value, &cmd.title, &secret)
            {
                Ok(data) => self.send(data),
                Err(error) => self.send(json!({"vaultError":error.to_string()})),
            };
        }
        if action.starts_with("ext") && action != "extensions" {
            ensure!(
                !self.private && self.panel == "extensions",
                "Extensions unavailable."
            );
            return match self
                .with_site_view(|page| extensions::manage(page, self.hwnd, action, &cmd.value))
            {
                Ok(result) => self.send(result),
                Err(error) => self.send(json!({"extensionError":error.to_string()})),
            };
        }
        let was_vault = self.panel == "vault";
        let previous_tab = self.tabs[self.active].id;
        let count = self.tabs.len();
        let t = &self.tabs[self.active];
        let mut focus = false;
        let mut save = false;
        match action {
            "certLeave" | "certRetry" => {
                if t.id != cmd.id || !t.page.accepts(&cmd.value) {
                    return Ok(());
                }
                let Some(view) = &t.view else { return Ok(()) };
                match action {
                    "certLeave" if t.back => unsafe { view.web.GoBack()? },
                    "certLeave" => {
                        self.tabs[self.active] = Tab::new(self.next_id);
                        self.next_id += 1;
                        focus = true;
                    }
                    _ => unsafe { view.web.Reload()? },
                }
            }
            "openMail" if !self.private && self.panel == "transfer" => {
                if let Some(mut archive) = mail::Archive::pick(self.hwnd)? {
                    let page = archive.page("")?;
                    self.mailbox = Some(archive);
                    self.panel = "mail".into();
                    self.send(page)?;
                }
            }
            "mailPage" | "readMail" if self.panel == "mail" => {
                let archive = self.mailbox.as_mut().context("Reopen the mailbox")?;
                let data = if action == "readMail" {
                    archive.read(cmd.id as usize)?
                } else {
                    archive.page(&cmd.value)?
                };
                return self.send(data);
            }
            "google" if !self.private => {
                use windows::Win32::UI::Shell::ShellExecuteW;
                let address = match cmd.value.as_str() {
                    "gmail" => w!("https://mail.google.com/"),
                    "takeout" => w!("https://takeout.google.com/"),
                    "account" => w!("https://myaccount.google.com/"),
                    _ => bail!("Unknown Google service"),
                };
                let result = unsafe {
                    ShellExecuteW(Some(self.hwnd), w!("open"), address, None, None, SW_SHOW)
                };
                ensure!(
                    result.0 as usize > 32,
                    "Unable to open the default browser."
                );
                return Ok(());
            }
            "ready" => {
                self.ready = true;
                self.sync_profile()?;
                if let Some(arg) = env::args().skip(1).find(|s| s != "--incognito") {
                    self.navigate(destination(&arg, &self.profile.engine)?)?;
                }
            }
            "incognito" => {
                std::process::Command::new(env::current_exe()?)
                    .arg("--incognito")
                    .spawn()?;
                self.panel.clear();
            }
            "tasks" => {
                self.panel = "tasks".into();
                self.shell.focus();
            }
            "tasksRefresh" => return self.sync_tasks(),
            "discard" => {
                let Some(index) = self.tabs.iter().position(|tab| tab.id == cmd.id) else {
                    return Ok(());
                };
                let tab = &mut self.tabs[index];
                ensure!(
                    index != self.active
                        && tab.view.is_some()
                        && !tab.loading
                        && !tab.url.is_empty(),
                    "Choose a loaded background tab."
                );
                let url = web_url(&tab.url)?;
                let title = tab.title.clone();
                // Retire the old ID so that pending events cannot affect the restored page.
                *tab = Tab {
                    title,
                    url,
                    discarded: true,
                    ..Tab::new(self.next_id)
                };
                self.next_id += 1;
            }
            "print" | "mute" | "inspect" if !t.url.is_empty() => {
                if let Some(view) = &t.view {
                    unsafe {
                        match action {
                            "print" => view
                                .web
                                .cast::<ICoreWebView2_16>()?
                                .ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER)?,
                            "inspect" => view.web.OpenDevToolsWindow()?,
                            _ => {
                                let muted = !t.muted;
                                view.web.cast::<ICoreWebView2_8>()?.SetIsMuted(muted)?;
                                self.tabs[self.active].muted = muted;
                            }
                        }
                    }
                }
            }
            "focus" => {
                self.shell.focus();
                return self.send(json!({"focus":true}));
            }
            "new" | "reopen" | "duplicate" => {
                let url = if action == "reopen" {
                    let Some(last) = self.closed.pop_back() else {
                        return Ok(());
                    };
                    last
                } else if action == "duplicate" {
                    t.url.clone()
                } else {
                    cmd.value
                };
                self.tabs.push(Tab::new(self.next_id));
                self.next_id += 1;
                self.active = count;
                self.panel.clear();
                if !url.is_empty() {
                    self.navigate(web_url(&url)?)?;
                }
                focus = true;
            }
            "close" => {
                let i = if cmd.id == 0 {
                    self.active
                } else {
                    let Some(i) = self.tabs.iter().position(|t| t.id == cmd.id) else {
                        return Ok(());
                    };
                    i
                };
                if count == 1 {
                    unsafe {
                        PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0))?;
                    }
                    return Ok(());
                }
                let removed = self.tabs.remove(i);
                if !self.private && self.profile.remember {
                    self.closed.push_back(removed.url);
                }
                if self.closed.len() > 25 {
                    self.closed.pop_front();
                }
                focus = i == self.active;
                if i < self.active || self.active == count - 1 {
                    self.active -= 1;
                }
            }
            "select" | "next" | "prev" | "number" => {
                self.active = match action {
                    "next" => (self.active + 1) % count,
                    "prev" => (self.active + count - 1) % count,
                    "number" if cmd.id == 9 => count - 1,
                    "number" if cmd.id > 0 && cmd.id as usize <= count => cmd.id as usize - 1,
                    _ => self
                        .tabs
                        .iter()
                        .position(|t| t.id == cmd.id && action == "select")
                        .unwrap_or(self.active),
                };
                focus = true;
            }
            "go" => {
                let dest = destination(&cmd.value, &self.profile.engine)?;
                self.panel.clear();
                self.navigate(dest)?;
                focus = true;
            }
            "back" | "forward" | "home" | "reload" | "stop" | "downloads" | "zoomIn"
            | "zoomOut" | "zoomReset" => {
                if let Some(view) = &t.view {
                    unsafe {
                        match action {
                            "back" if t.back => view.web.GoBack()?,
                            "forward" if t.forward => view.web.GoForward()?,
                            "home" => view.web.Navigate(w!("about:blank"))?,
                            "reload" => view.web.Reload()?,
                            "stop" => view.web.Stop()?,
                            "downloads" if !t.url.is_empty() => view
                                .web
                                .cast::<ICoreWebView2_9>()?
                                .OpenDefaultDownloadDialog()?,
                            "zoomIn" | "zoomOut" | "zoomReset" => {
                                let z = match action {
                                    "zoomIn" => t.zoom + 10,
                                    "zoomOut" => t.zoom - 10,
                                    _ => 100,
                                }
                                .clamp(30, 300);
                                view.controller.SetZoomFactor(z as f64 / 100.)?;
                                self.tabs[self.active].zoom = z;
                            }
                            _ => {}
                        }
                    }
                } else if action == "stop" || action == "home" {
                    self.tabs[self.active] = Tab::new(self.next_id);
                    self.next_id += 1;
                }
                focus = true;
            }
            "star" if !t.url.is_empty() => {
                self.profile
                    .bookmark(Link::new(&t.title, &web_url(&t.url)?));
                save = true;
            }
            "unstar" => {
                self.profile.bookmarks.retain(|l| l.url != cmd.value);
                save = true;
            }
            "clear" => return self.with_site_view(|page| page.clear(self.hwnd, &cmd.value)),
            "import" if !self.private => {
                ensure!(
                    cmd.links.len() <= 20000,
                    "Import up to 20,000 bookmarks at once."
                );
                let count = self.profile.import(cmd.links);
                self.panel = "bookmarks".into();
                self.send(json!({"notice":format!("Added {count} new bookmarks.")}))?;
                save = true;
            }
            "passwords" | "autofill" | "remember" | "tracking" | "saver" => {
                let enabled = cmd.value == "on";
                match action {
                    "passwords" if !self.private => self.profile.passwords = enabled,
                    "autofill" if !self.private => self.profile.autofill = enabled,
                    "remember" if !self.private => {
                        self.profile.remember = enabled;
                        if !enabled {
                            self.closed.clear();
                        }
                    }
                    "tracking" => self.profile.tracking = cmd.value,
                    "saver" => self.profile.saver = enabled,
                    _ => return Ok(()),
                }
                if let Some(page) = self.tabs.iter().find_map(|t| t.view.as_ref()) {
                    page.configure(&self.profile, self.private)?;
                }
                save = true;
            }
            "settings" | "history" | "bookmarks" | "menu" | "tabs" | "dismiss" | "privacy"
            | "vault" | "transfer" | "extensions" => {
                if action == "dismiss" || action == self.panel {
                    self.panel.clear();
                } else {
                    self.panel = cmd.action;
                }
                self.sync_profile()?;
                self.shell.focus();
            }
            "theme" | "engine" => {
                if action == "theme" {
                    self.profile.theme = cmd.value;
                } else {
                    self.profile.engine = cmd.value;
                }
                save = true;
            }
            "shortcut" => {
                let url = destination(&cmd.value, "")?;
                ensure!(!cmd.title.trim().is_empty(), "Enter a name.");
                let link = Link::new(cmd.title.trim(), &url);
                let shortcuts = &mut self.profile.shortcuts;
                if let Some(old) = shortcuts.get_mut(cmd.id as usize) {
                    *old = link;
                } else {
                    ensure!(shortcuts.len() < 10, "Remove a shortcut first.");
                    shortcuts.push(link);
                }
                self.send(json!({"closeEditor":true}))?;
                save = true;
            }
            "remove" if (cmd.id as usize) < self.profile.shortcuts.len() => {
                self.profile.shortcuts.remove(cmd.id as usize);
                self.send(json!({"closeEditor":true}))?;
                save = true;
            }
            "minimize" => unsafe {
                let _ = ShowWindow(self.hwnd, SW_MINIMIZE);
            },
            "maximize" => unsafe {
                let _ = ShowWindow(
                    self.hwnd,
                    if IsZoomed(self.hwnd).as_bool() {
                        SW_RESTORE
                    } else {
                        SW_MAXIMIZE
                    },
                );
            },
            "exit" => unsafe {
                PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0))?;
            },
            _ => return Ok(()),
        }
        if was_vault && (self.panel != "vault" || previous_tab != self.tabs[self.active].id) {
            self.lock_vault()?;
        }
        if self.panel != "mail" {
            self.mailbox = None;
        }
        if self.tabs[self.active].discarded {
            let url = self.tabs[self.active].url.clone();
            self.navigate(url)?;
            self.tabs[self.active].discarded = false;
        }
        if save {
            self.save()?;
        }
        self.render()?;
        if focus {
            self.focus()?;
        }
        Ok(())
    }
}

fn run() -> Result<()> {
    let root = PathBuf::from(env::var_os("LOCALAPPDATA").context("Local app data unavailable")?)
        .join("OrbitBrowser");
    fs::create_dir_all(&root)?;
    let path = root.join("profile.json");
    let private = env::args().skip(1).any(|arg| arg == "--incognito");
    let profile = if private {
        Profile::private()
    } else {
        Profile::load(&path).context("Could not load profile.json")?
    };
    let env = view::environment(
        &root.join(if private {
            "PrivateWebView2"
        } else {
            "WebView2"
        }),
        private,
    )
    .context("Could not start Microsoft Edge WebView2")?;
    let (hwnd, content) = window::create()?;
    let shell = View::shell(hwnd, &env)?;
    let mut browser = Browser {
        vault: vault::Vault::new(&root),
        mailbox: None,
        private,
        hwnd,
        content,
        env,
        shell,
        profile,
        path,
        tabs: vec![Tab::new(1)],
        next_id: 2,
        active: 0,
        panel: String::new(),
        closed: VecDeque::new(),
        ready: false,
    };
    browser.layout()?;
    unsafe {
        browser.shell.controller.SetIsVisible(true)?;
        ensure!(
            SetTimer(Some(hwnd), 1, 5000, None) != 0,
            "Could not start maintenance timer."
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        browser.shell.focus();
        let mut msg = MSG::default();
        loop {
            match GetMessageW(&mut msg, None, 0, 0).0 {
                0 => break,
                -1 => bail!("Window message loop failed"),
                // Windows can leave keyboard focus on the frame after a title-bar drag.
                _ if (msg.hwnd == hwnd || msg.hwnd == content)
                    && matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN)
                    && let Some(cmd) = view::shortcut(msg.wParam.0 as u32) =>
                {
                    enqueue(hwnd, Event::Command(cmd));
                }
                _ => {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            while let Some(event) = EVENTS.with_borrow_mut(|q| q.pop_front()) {
                if let Err(error) = browser.event(event) {
                    let _ = browser.render();
                    let _ = browser.send(json!({"notice":error.to_string()}));
                }
            }
        }
    }
    Ok(())
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let result = CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(anyhow::Error::from)
            .and_then(|_| {
                let result = run();
                CoUninitialize();
                result
            });
        if let Err(error) = result {
            MessageBoxW(
                None,
                &HSTRING::from(format!("{error:#}")),
                w!("Orbit could not start"),
                MB_ICONERROR,
            );
        }
    }
}
