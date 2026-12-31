use crate::{
    Command, Event,
    certificate::NavigationResult,
    enqueue,
    profile::{Profile, web_url},
};
use std::{
    cell::Cell,
    path::Path,
    sync::mpsc,
    time::{Duration, Instant},
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::*},
    core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR},
};

pub fn environment(directory: &Path, private: bool) -> anyhow::Result<ICoreWebView2Environment> {
    let (tx, rx) = mpsc::channel();
    let folder = HSTRING::from(directory.as_os_str());
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            // DirectComposition can leave both child surfaces blank even after
            // navigation completes. Apply this only to Orbit's WebView2 process.
            let options: ICoreWebView2EnvironmentOptions =
                CoreWebView2EnvironmentOptions::default().into();
            options
                .cast::<ICoreWebView2EnvironmentOptions6>()?
                .SetAreBrowserExtensionsEnabled(!private)?;
            options
                .SetAdditionalBrowserArguments(windows::core::w!("--disable-direct-composition"))?;
            Ok(CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                &folder,
                &options,
                &handler,
            )?)
        }),
        Box::new(move |result, env| {
            result?;
            let _ = tx.send(env);
            Ok(())
        }),
    )?;
    rx.recv()?
        .ok_or_else(|| anyhow::anyhow!("WebView2 runtime unavailable"))
}

pub struct View {
    pub controller: ICoreWebView2Controller,
    pub web: ICoreWebView2,
    inactive: Cell<Option<Instant>>,
}

pub fn create_controller(
    env: &ICoreWebView2Environment,
    parent: HWND,
    private: bool,
    handler: &ICoreWebView2CreateCoreWebView2ControllerCompletedHandler,
) -> windows::core::Result<()> {
    unsafe {
        if !private {
            return env.CreateCoreWebView2Controller(parent, handler);
        }
        let environment = env.cast::<ICoreWebView2Environment10>()?;
        let options = environment.CreateCoreWebView2ControllerOptions()?;
        options.SetProfileName(windows::core::w!("OrbitPrivate"))?;
        options.SetIsInPrivateModeEnabled(true)?;
        environment.CreateCoreWebView2ControllerWithOptions(parent, &options, handler)
    }
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            let _ = self.controller.Close();
        }
    }
}

impl View {
    pub fn profile(&self) -> windows::core::Result<ICoreWebView2Profile> {
        unsafe { self.web.cast::<ICoreWebView2_13>()?.Profile() }
    }

    pub fn configure(&self, settings: &Profile, private: bool) -> anyhow::Result<()> {
        unsafe {
            let profile = self.profile()?;
            let mut actual = BOOL(0);
            profile.IsInPrivateModeEnabled(&mut actual)?;
            anyhow::ensure!(
                actual.as_bool() == private,
                "Unexpected WebView2 profile mode"
            );
            let forms = profile.cast::<ICoreWebView2Profile6>()?;
            forms.SetIsPasswordAutosaveEnabled(!private && settings.passwords)?;
            forms.SetIsGeneralAutofillEnabled(!private && settings.autofill)?;
            profile
                .cast::<ICoreWebView2Profile3>()?
                .SetPreferredTrackingPreventionLevel(match settings.tracking.as_str() {
                    "Strict" => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT,
                    "Basic" => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BASIC,
                    _ => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BALANCED,
                })?;
        }
        Ok(())
    }

    pub fn memory_target(&self, low: bool) {
        if let Ok(view) = self.web.cast::<ICoreWebView2_19>() {
            let level = if low {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            };
            unsafe {
                let _ = view.SetMemoryUsageTargetLevel(level);
            }
        }
    }

    pub fn background(&self, inactive: bool) {
        if self.inactive.get().is_some() == inactive {
            return;
        }
        self.inactive.set(inactive.then(Instant::now));
        self.memory_target(inactive);
        if !inactive && let Ok(web) = self.web.cast::<ICoreWebView2_3>() {
            unsafe {
                let _ = web.Resume();
            }
        }
    }

    pub fn sleep_if_idle(&self) {
        if self
            .inactive
            .get()
            .is_none_or(|start| start.elapsed() < Duration::from_secs(60))
        {
            return;
        }
        self.inactive.set(Some(Instant::now()));
        let Ok(view) = self.web.cast::<ICoreWebView2_3>() else {
            return;
        };
        let Ok(audio) = self.web.cast::<ICoreWebView2_8>() else {
            return;
        };
        unsafe {
            let mut skip = BOOL(0);
            if view.IsSuspended(&mut skip).is_err()
                || skip.as_bool()
                || audio.IsDocumentPlayingAudio(&mut skip).is_err()
                || skip.as_bool()
            {
                return;
            }
            let _ = view.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))));
        }
    }

    #[cfg(test)]
    pub fn simulate_idle_minute(&self) {
        self.background(true);
        self.inactive
            .set(Some(Instant::now() - Duration::from_secs(61)));
        self.sleep_if_idle();
    }

    pub fn clear(&self, hwnd: HWND, kind: &str) -> anyhow::Result<()> {
        let kinds = match kind {
            "history" => COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY,
            "sites" => COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_SITE,
            "cache" => COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE,
            "passwords" => COREWEBVIEW2_BROWSING_DATA_KINDS_PASSWORD_AUTOSAVE,
            "forms" => COREWEBVIEW2_BROWSING_DATA_KINDS_GENERAL_AUTOFILL,
            _ => anyhow::bail!("Unknown data category"),
        };
        let history = kind == "history";
        let profile = self.profile()?.cast::<ICoreWebView2Profile2>()?;
        ClearBrowsingDataCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| unsafe { Ok(profile.ClearBrowsingData(kinds, &handler)?) }),
            Box::new(|status| status),
        )?;
        enqueue(
            hwnd,
            if history {
                Event::HistoryCleared
            } else {
                Event::Notice("Data cleared.")
            },
        );
        Ok(())
    }

    pub fn new(hwnd: HWND, ctl: ICoreWebView2Controller) -> windows::core::Result<Self> {
        unsafe {
            let web = ctl.CoreWebView2()?;
            ctl.SetIsVisible(false)?;
            web.Settings()?.SetAreHostObjectsAllowed(false)?;
            ctl.add_AcceleratorKeyPressed(
                &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                    if let Some(a) = args {
                        let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                        let mut key = 0;
                        a.KeyEventKind(&mut kind)?;
                        a.VirtualKey(&mut key)?;
                        if (kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                            || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN)
                            && let Some(cmd) = shortcut(key)
                        {
                            a.SetHandled(true)?;
                            enqueue(hwnd, Event::Command(cmd));
                        }
                    }
                    Ok(())
                })),
                &mut 0,
            )?;
            Ok(Self {
                controller: ctl,
                web,
                inactive: Cell::new(None),
            })
        }
    }

    pub fn focus(&self) {
        unsafe {
            let _ = self
                .controller
                .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
    }

    pub fn blank(
        hwnd: HWND,
        env: &ICoreWebView2Environment,
        private: bool,
        controls: bool,
    ) -> anyhow::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let env = env.clone();
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| unsafe {
                if controls {
                    // The trusted toolbar gets its own ephemeral profile. Never install a
                    // site extension into the profile that handles password editing.
                    let env = env.cast::<ICoreWebView2Environment10>()?;
                    let options = env.CreateCoreWebView2ControllerOptions()?;
                    options.SetProfileName(windows::core::w!("OrbitControls"))?;
                    options.SetIsInPrivateModeEnabled(true)?;
                    env.CreateCoreWebView2ControllerWithOptions(hwnd, &options, &handler)?;
                } else {
                    create_controller(&env, hwnd, private, &handler)?;
                }
                Ok(())
            }),
            Box::new(move |result, ctl| {
                result?;
                let _ = tx.send(ctl);
                Ok(())
            }),
        )?;
        Ok(Self::new(
            hwnd,
            rx.recv()?
                .ok_or_else(|| anyhow::anyhow!("Unable to create toolbar"))?,
        )?)
    }

    pub fn shell(hwnd: HWND, env: &ICoreWebView2Environment) -> anyhow::Result<Self> {
        let view = Self::blank(hwnd, env, true, true)?;
        view.configure(&Profile::private(), true)?;
        unsafe {
            let settings = view.web.Settings()?;
            settings
                .cast::<ICoreWebView2Settings9>()?
                .SetIsNonClientRegionSupportEnabled(true)?;
            settings.SetAreDefaultContextMenusEnabled(false)?;
            settings.SetAreDevToolsEnabled(false)?;
            settings.SetIsZoomControlEnabled(false)?;
            settings.SetIsStatusBarEnabled(false)?;
            settings
                .cast::<ICoreWebView2Settings5>()?
                .SetIsPinchZoomEnabled(false)?;
            settings
                .cast::<ICoreWebView2Settings3>()?
                .SetAreBrowserAcceleratorKeysEnabled(false)?;
            view.controller
                .cast::<ICoreWebView2Controller4>()?
                .SetAllowExternalDrop(false)?;
            // Allow exactly one host-initiated NavigateToString, then lock this view.
            let mut initial = true;
            view.web.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    if let Some(a) = args {
                        if !initial {
                            a.SetCancel(true)?;
                        }
                        initial = false;
                    }
                    Ok(())
                })),
                &mut 0,
            )?;
            view.web.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                    if let Some(a) = args {
                        a.SetHandled(true)?;
                    }
                    Ok(())
                })),
                &mut 0,
            )?;
            view.web.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                    if let Some(a) = args {
                        let mut source = PWSTR::null();
                        a.Source(&mut source)?;
                        if take_pwstr(source) != "about:blank" {
                            return Ok(());
                        }
                        let mut json = PWSTR::null();
                        a.WebMessageAsJson(&mut json)?;
                        let raw = zeroize::Zeroizing::new(take_pwstr(json));
                        if let Ok(cmd) = serde_json::from_str::<Command>(&raw) {
                            enqueue(hwnd, Event::Command(cmd));
                        }
                    }
                    Ok(())
                })),
                &mut 0,
            )?;
            let html = include_str!("../ui/index.html")
                .replace("/*STYLE*/", include_str!("../ui/style.css"))
                .replace("/*SCRIPT*/", include_str!("../ui/browser.js"));
            view.web.NavigateToString(&HSTRING::from(html))?;
        }
        Ok(view)
    }

    pub fn page(&self, hwnd: HWND, id: u32) -> windows::core::Result<()> {
        unsafe {
            // Remote documents never receive a native command channel.
            self.web.Settings()?.SetIsWebMessageEnabled(false)?;
            self.web.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    if let Some(a) = args {
                        let mut uri = PWSTR::null();
                        a.Uri(&mut uri)?;
                        let url = take_pwstr(uri);
                        if url != "about:blank" && web_url(&url).is_err() {
                            a.SetCancel(true)?;
                            enqueue(
                                hwnd,
                                Event::Notice(
                                    "Unsupported address. Only HTTP and HTTPS links can open.",
                                ),
                            );
                        } else {
                            let mut nav = 0;
                            a.NavigationId(&mut nav)?;
                            enqueue(hwnd, Event::Starting(id, nav));
                        }
                    }
                    Ok(())
                })),
                &mut 0,
            )?;
            self.web.add_SourceChanged(
                &SourceChangedEventHandler::create(Box::new(move |_, _| {
                    enqueue(hwnd, Event::Changed(id));
                    Ok(())
                })),
                &mut 0,
            )?;
            self.web.add_DocumentTitleChanged(
                &DocumentTitleChangedEventHandler::create(Box::new(move |_, _| {
                    enqueue(hwnd, Event::Changed(id));
                    Ok(())
                })),
                &mut 0,
            )?;
            self.web.add_HistoryChanged(
                &HistoryChangedEventHandler::create(Box::new(move |_, _| {
                    enqueue(hwnd, Event::Changed(id));
                    Ok(())
                })),
                &mut 0,
            )?;
            self.web.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                    if let Some(a) = args {
                        let mut ok = BOOL(0);
                        let mut nav = 0;
                        a.IsSuccess(&mut ok)?;
                        a.NavigationId(&mut nav)?;
                        let result = if ok.as_bool() {
                            NavigationResult::Loaded
                        } else {
                            let mut status = COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN;
                            let _ = a.WebErrorStatus(&mut status);
                            NavigationResult::failure(status)
                        };
                        enqueue(hwnd, Event::Finished(id, nav, result));
                    }
                    Ok(())
                })),
                &mut 0,
            )?;
            self.web.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                    if let Some(a) = args {
                        a.SetHandled(true)?;
                        let mut user = BOOL(0);
                        a.IsUserInitiated(&mut user)?;
                        if user.as_bool() {
                            let mut uri = PWSTR::null();
                            a.Uri(&mut uri)?;
                            if let Ok(url) = web_url(&take_pwstr(uri)) {
                                enqueue(
                                    hwnd,
                                    Event::Command(Command {
                                        action: "new".into(),
                                        value: url,
                                        ..Default::default()
                                    }),
                                );
                            } else {
                                enqueue(
                                    hwnd,
                                    Event::Notice("This pop-up needs a supported web address."),
                                );
                            }
                        }
                    }
                    Ok(())
                })),
                &mut 0,
            )?;
        }
        Ok(())
    }
}

pub(crate) fn shortcut(key: u32) -> Option<Command> {
    let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) < 0 };
    let ctrl = down(VK_CONTROL);
    let shift = down(VK_SHIFT);
    let alt = down(VK_MENU);
    let mut cmd = Command::default();
    cmd.action = match (ctrl, alt, key) {
        (false, true, 115) => "exit",
        (true, false, 78) if shift => "incognito",
        (true, false, 88) if shift => "extensions",
        (true, false, 80) if shift => "vault",
        (true, false, 46) if shift => "privacy",
        (false, false, 27) if shift => "tasks",
        (true, false, 84) if shift => "reopen",
        (true, false, 84) => "new",
        (true, false, 87) => "close",
        (true, false, 76 | 75 | 69) | (false, true, 68) | (false, false, 117) => "focus",
        (true, false, 9) if shift => "prev",
        (true, false, 9) => "next",
        (true, false, 49..=57) => {
            cmd.id = key - 48;
            "number"
        }
        (true, false, 82) | (false, false, 116) => "reload",
        (false, true, 37) => "back",
        (false, true, 39) => "forward",
        (false, true, 36) => "home",
        (true, false, 68) => "star",
        (true, false, 72) => "history",
        (true, false, 79) if shift => "bookmarks",
        (true, false, 74) => "downloads",
        (true, false, 187 | 107) => "zoomIn",
        (true, false, 189 | 109) => "zoomOut",
        (true, false, 48) => "zoomReset",
        _ => return None,
    }
    .into();
    Some(cmd)
}
