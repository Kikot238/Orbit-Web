use super::*;
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
    time::{Duration, Instant},
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler};

/// Uses only a disposable WebView2 directory and a synthetic extension. No
/// extensions, logins, or cookies from the running browser are involved.
#[test]
#[ignore = "Needs Windows WebView2 and a desktop session"]
fn unpacked_extension_lifecycle() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }
    let base = env::temp_dir().join(format!("orbit-extension-test-{}", std::process::id()));
    fs::create_dir(&base)?;
    let folder = base.join("fixture");
    fs::create_dir(&folder)?;
    fs::write(
        folder.join("manifest.json"),
        r#"{
        "name":"Orbit integration fixture","version":"1.0","manifest_version":3,
        "content_scripts":[{"matches":["http://127.0.0.1/*"],"js":["example.js"],"run_at":"document_end"}]
    }"#,
    )?;
    fs::write(
        folder.join("example.js"),
        "document.title='Extension active';",
    )?;
    let environment = view::environment(&base.join("profile"), false)?;
    let (hwnd, content) = window::create()?;
    let shell = View::shell(hwnd, &environment)?;
    let page = View::blank(content, &environment, false, false)?;
    page.configure(&Profile::default(), false)?;
    let api = page.profile()?.cast::<ICoreWebView2Profile7>()?;
    extensions::install(api, &folder)?;
    // Simulate opening the manager on a fresh start page, then navigating.
    drop(page);
    let page = View::blank(content, &environment, false, false)?;
    let list = extensions::manage(&page, hwnd, "extList", "")?;
    let fixture = |items: &serde_json::Value| {
        items["extensions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == "Orbit integration fixture")
            .cloned()
    };
    let first = fixture(&list).expect("Expected fixture");
    assert_eq!(first["name"], "Orbit integration fixture");
    assert_eq!(first["enabled"], true);
    assert!(fixture(&extensions::manage(&shell, hwnd, "extList", "")?).is_none());
    let id = first["id"].as_str().unwrap();
    check_page(&page, "Extension active")?;
    let disabled = extensions::manage(&page, hwnd, "extDisable", id)?;
    assert_eq!(fixture(&disabled).unwrap()["enabled"], false);
    check_page(&page, "Original")?;
    let enabled = extensions::manage(&page, hwnd, "extEnable", id)?;
    assert_eq!(fixture(&enabled).unwrap()["enabled"], true);
    check_page(&page, "Extension active")?;
    let removed = extensions::manage(&page, hwnd, "extRemove", id)?;
    assert!(fixture(&removed).is_none());
    check_page(&page, "Original")?;
    let sleep = page.web.cast::<ICoreWebView2_3>()?;
    page.simulate_idle_minute();
    let mut suspended = BOOL(0);
    let until = Instant::now() + Duration::from_secs(3);
    unsafe {
        while Instant::now() < until {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
            sleep.IsSuspended(&mut suspended)?;
            if suspended.as_bool() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(suspended.as_bool(), "idle fixture did not suspend");
        page.background(false);
        sleep.IsSuspended(&mut suspended)?;
        assert!(!suspended.as_bool(), "page did not resume");
    }
    drop(sleep);
    check_panel_components(&shell)?;
    if env::var_os("ORBIT_CAPTURE_WARNING").is_some() {
        unsafe {
            shell.controller.SetBounds(RECT {
                left: 0,
                top: 0,
                right: 1060,
                bottom: 740,
            })?;
            shell.controller.SetIsVisible(true)?;
        }
        shell_script(
            &shell,
            "profile.theme='Midnight';updateProfile(profile);active.url='';state.panel='settings';update(state);panel.querySelector('summary').click()",
        )?;
        capture_warning(&shell, "customize-dropdown.png")?;
    }
    {
        // Discard prior synthetic UI commands before running a real browser loop.
        EVENTS.with_borrow_mut(|q| q.clear());
        let mut browser = Browser {
            vault: vault::Vault::new(&base),
            mailbox: None,
            private: false,
            hwnd,
            content,
            env: environment,
            shell,
            tabs: vec![Tab::new(42)],
            active: 0,
            next_id: 43,
            closed: VecDeque::new(),
            panel: String::new(),
            profile: Profile {
                theme: "Midnight".into(),
                ..Profile::default()
            },
            path: base.join("profile.json"),
            ready: true,
        };
        check_task_manager(&mut browser)?;
        if let Ok(port) = env::var("ORBIT_TEST_TLS_PORT") {
            check_certificate_error(browser, page, port.parse()?)?;
        } else {
            drop(page);
            drop(browser);
        }
    }
    unsafe {
        DestroyWindow(hwnd)?;
        CoUninitialize();
    }
    Ok(())
}

fn check_task_manager(browser: &mut Browser) -> Result<()> {
    browser.sync_profile()?;
    let command = |action: &str| Command {
        action: action.into(),
        ..Command::default()
    };
    browser.command(command("tasks"))?;
    let until = Instant::now() + Duration::from_secs(5);
    while shell_script(
        &browser.shell,
        "state?.panel==='tasks' && document.querySelectorAll('.taskProcess').length>1",
    )? != "true"
    {
        ensure!(Instant::now() < until, "Task manager did not render");
        thread::sleep(Duration::from_millis(10));
    }
    let rows = tasks::snapshot(&browser.env)?;
    assert!(rows.len() > 1);
    assert_eq!(rows[0].pid, std::process::id());
    assert!(rows[0].memory.as_ref().unwrap().private > 0);
    shell_script(
        &browser.shell,
        "panel.querySelector('button[title=Refresh]').click()",
    )?;
    pump_until(browser, |_| true)?;
    browser.event(Event::Maintenance)?;
    if env::var_os("ORBIT_CAPTURE_WARNING").is_some() {
        capture_warning(&browser.shell, "task-manager.png")?;
    }
    shell_script(
        &browser.shell,
        "panel.querySelector('button[title=\"Manage tabs and free memory\"]').click()",
    )?;
    pump_until(browser, |_| true)?;
    // Web messages may arrive after the ExecuteScript callback.
    let until = Instant::now() + Duration::from_secs(3);
    while browser.panel != "tabs" {
        ensure!(
            Instant::now() < until,
            "Manage tabs button did not open tabs"
        );
        pump_until(browser, |_| true)?;
        thread::sleep(Duration::from_millis(10));
    }
    browser.command(command("dismiss"))?;
    assert!(browser.panel.is_empty());
    browser.event(Event::Maintenance)?;
    Ok(())
}

fn pump_until(browser: &mut Browser, done: impl Fn(&Tab) -> bool) -> Result<()> {
    let until = Instant::now() + Duration::from_secs(12);
    loop {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
        while let Some(event) = EVENTS.with_borrow_mut(|q| q.pop_front()) {
            browser.event(event)?;
        }
        let tab = &browser.tabs[browser.active];
        if done(tab) {
            return Ok(());
        }
        ensure!(
            Instant::now() < until,
            "Unexpected tab state: {}",
            json!(tab)
        );
        thread::sleep(Duration::from_millis(10));
    }
}

fn shell_script(shell: &View, script: &str) -> Result<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let web = shell.web.clone();
    let script = HSTRING::from(script);
    webview2_com::ExecuteScriptCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe { Ok(web.ExecuteScript(&script, &handler)?) }),
        Box::new(move |status, result| {
            status?;
            let _ = tx.send(result);
            Ok(())
        }),
    )?;
    Ok(rx.recv()?)
}

// ExecuteScript can run ahead of a queued PostWebMessageAsJson.
fn wait_for_shell(browser: &Browser) -> Result<()> {
    let tab = &browser.tabs[browser.active];
    let script = format!(
        "active?.id==={} && JSON.stringify(active.page)===JSON.stringify({}) && $('#certificate').hidden==={}",
        tab.id,
        json!(tab.page),
        !tab.page.blocked()
    );
    let until = Instant::now() + Duration::from_secs(3);
    while shell_script(&browser.shell, &script)? != "true" {
        ensure!(
            Instant::now() < until,
            "Shell did not render tab {}",
            tab.id
        );
        thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

// Optional self-signed HTTPS fixture. Only loopback is allowed.
fn check_certificate_error(mut browser: Browser, page: View, port: u16) -> Result<()> {
    let url = format!("https://127.0.0.1:{port}/fixture");
    page.page(browser.hwnd, 42)?;
    unsafe {
        browser.shell.controller.SetIsVisible(true)?;
    }
    browser.tabs[0].view = Some(page);
    browser.tabs[0].refresh()?;
    browser.sync_profile()?;
    browser.navigate(url.clone())?;
    pump_until(&mut browser, |t| t.page.blocked())?;
    assert!(browser.tabs[0].back);
    let original = browser.tabs[0].nav;
    wait_for_shell(&browser)?;
    assert_eq!(
        shell_script(
            &browser.shell,
            "!$('#certificate').hidden && $('#certHost').textContent==='127.0.0.1' && $('#certCode').textContent==='CERTIFICATE_IS_INVALID' && !$('#certDetails').open"
        )?,
        "true"
    );
    if env::var_os("ORBIT_CAPTURE_WARNING").is_some() {
        capture_warning(&browser.shell, "warning.png")?;
        shell_script(&browser.shell, "$('#certDetails summary').click()")?;
        capture_warning(&browser.shell, "warning-details.png")?;
    }
    shell_script(&browser.shell, "$('#certRetry').click()")?;
    pump_until(&mut browser, |t| t.nav != original && t.page.blocked())?;
    let retry = browser.tabs[0].nav;
    let command = |action: &str, id, value: u64| Command {
        action: action.into(),
        id,
        value: value.to_string(),
        ..Command::default()
    };
    browser.command(command("certLeave", 42, original))?;
    assert!(browser.tabs[0].page.blocked());
    browser.command(Command {
        action: "new".into(),
        ..Command::default()
    })?;
    browser.command(command("certLeave", 42, retry))?;
    assert!(browser.tabs[0].page.blocked());
    wait_for_shell(&browser)?;
    browser.command(command("select", 42, 0))?;
    wait_for_shell(&browser)?;
    shell_script(&browser.shell, "$('#certLeave').click()")?;
    pump_until(&mut browser, |t| {
        !t.loading && t.url.starts_with("http://127.0.0.1:")
    })?;
    assert!(!browser.tabs[0].page.blocked());
    assert_eq!(browser.tabs[0].title, "Original");
    browser.command(command("select", 43, 0))?;
    browser.navigate(url)?;
    pump_until(&mut browser, |t| t.page.blocked())?;
    assert!(!browser.tabs[1].back);
    wait_for_shell(&browser)?;
    shell_script(&browser.shell, "$('#certLeave').click()")?;
    pump_until(&mut browser, |t| t.id != 43 && t.url.is_empty())?;
    browser.command(command("select", 42, 0))?;
    browser.command(command("forward", 0, 0))?;
    pump_until(&mut browser, |t| t.page.blocked())?;
    wait_for_shell(&browser)?;
    shell_script(&browser.shell, "$('#certDetails summary').click()")?;
    assert!(browser.tabs[0].page.blocked());
    let mut visible = BOOL(0);
    unsafe {
        browser.tabs[0]
            .view
            .as_ref()
            .unwrap()
            .controller
            .IsVisible(&mut visible)?;
    }
    assert!(!visible.as_bool());
    wait_for_shell(&browser)?;
    assert!(
        browser
            .profile
            .history
            .iter()
            .all(|l| !l.url.starts_with("https:"))
    );
    Ok(())
}

fn capture_warning(shell: &View, file: &str) -> Result<()> {
    use windows::Win32::UI::Shell::SHCreateStreamOnFileW;
    let file = env::current_dir()?.join("target").join(file);
    let stream = unsafe {
        SHCreateStreamOnFileW(
            &HSTRING::from(file.as_os_str()),
            (STGM_CREATE | STGM_WRITE | STGM_SHARE_EXCLUSIVE).0,
        )?
    };
    let web = shell.web.clone();
    thread::sleep(Duration::from_millis(200));
    webview2_com::CapturePreviewCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            Ok(web.CapturePreview(
                COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                &stream,
                &handler,
            )?)
        }),
        Box::new(|status| status),
    )?;
    Ok(())
}

// Component checks against the local embedded HTML, with synthetic data only.
fn check_panel_components(shell: &View) -> Result<()> {
    let script = r#"(()=>{
      try {
        active={url:'https://example.org/'};
        state={panel:'vault',private:false};
        profile={};
        drawVault({locked:true,exists:false});
        if(panel.querySelectorAll('input[type=password]').length!==2)return 'create';
        const master=panel.querySelector('input[type=password]');
        if(!master.dispatchEvent(new Event('paste',{cancelable:true,bubbles:true})))return 'paste prevented';
        drawVault({locked:false,items:[{id:1,site:'https://example.org',user:'fixture'}]});
        if(!panel.querySelector('.login'))return 'list';
        editLogin({id:1,site:'https://example.org',user:'fixture',password:'dummy'});
        if(panel.querySelector('#vaultPassword').type!=='password')return 'mask';
        panel.querySelector('button[title="Copy password"]').click();
        if(panel.querySelector('#vaultPassword').type!=='password')return 'copy revealed password';
        drawVault({locked:true,exists:true});
        if(panel.querySelector('#vaultPassword'))return 'lock';
        drawExtensions([{id:'test',name:'Sample',enabled:true}]);
        if(!panel.querySelector('.extension input').checked)return 'extensions';
        const cert=$('#certificate');
        cert.style.width='280px';
        const host=('a'.repeat(60)+'.').repeat(3)+'example.test';
        for(const reason of ['NameMismatch','Expired','Invalid','Revoked']){
          active={id:2,back:false,page:{Warning:{navigation:'1',host,reason}}};
          drawWarning();
          $('#certDetails').open=true;
          if($('#certHost').textContent!==host || !$('#certReason').textContent ||
             $('#certBackLabel').textContent!=='Back to new tab')return 'warning';
          if(cert.scrollWidth>cert.clientWidth)return 'warning overflow';
        }
        cert.style.width='';
        active={id:3,page:'Standard'};
        drawWarning();
        if(!cert.hidden || $('#certHost').textContent)return 'warning reset';
        if($('#certNative'))return 'old warning button';
        active={id:1,title:'Fixture',url:'https://example.org/',zoom:100,page:'Standard'};
        state={active:1,tabs:[active],panel:'settings',private:false,canReopen:true};
        profile={theme:'Sky',engine:'Google',tracking:'Balanced',saver:true,bookmarks:[],history:[],shortcuts:[]};
        for(const type of ['settings','privacy']){
          state.panel=type;drawPanel(true);
          for(const action of type==='settings'?['theme','engine']:['tracking']){
            let dropdown=panel.querySelector('[data-setting="'+action+'"]');
            dropdown.querySelector('summary').click();
            if(!dropdown.open)return action+' did not open';
            const options=[...dropdown.querySelectorAll('button')];
            if(options.some(b=>!b.getBoundingClientRect().height))return action+' invisible';
            dropdown.querySelector('summary').dispatchEvent(new KeyboardEvent('keydown',{key:'End',bubbles:true}));
            if(document.activeElement!==options.at(-1))return action+' keyboard';
            drawPanel(false);
            dropdown=panel.querySelector('[data-setting="'+action+'"]');
            if(!dropdown.open || document.activeElement!==dropdown.querySelector('button:last-child'))return action+' update lost focus';
            dropdown.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}));
            if(dropdown.open)return action+' escape';
            for(const option of dropdown.querySelectorAll('button')){
              dropdown.open=true;option.click();
              if(dropdown.open)return action+' selection did not close';
            }
          }
        }
        for(const type of ['menu','settings','privacy','bookmarks','history','tabs','extensions','vault']){
          state.panel=type;drawPanel(true);
          for(const button of [...panel.querySelectorAll('button')]){
            if(button.disabled)continue;
            if(!button.title && !button.textContent.trim() && !button.getAttribute('aria-label'))return type+' unnamed button';
            button.click();
          }
        }
        for(const button of document.querySelectorAll('header button')){
          if(!button.disabled)button.click();
        }
        return 'ok';
      } catch(e){return e.message;}
    })()"#;
    assert_eq!(shell_script(shell, script)?, r#""ok""#);
    // Inspect the synthetic request without running the clipboard writer on the
    // desktop. The integration test never replaces a user's clipboard contents.
    let copied = EVENTS.with_borrow(|q| {
        q.iter().any(|event| {
            matches!(event,
        Event::Command(c) if c.action=="vaultCopy" && c.secret=="dummy")
        })
    });
    assert!(
        copied,
        "Expected an explicit copy request from the test form"
    );
    for (action, values) in [
        ("theme", vec!["Sky", "Mint", "Lilac", "Midnight"]),
        ("engine", vec!["Google", "DuckDuckGo", "Bing"]),
        ("tracking", vec!["Basic", "Balanced", "Strict"]),
    ] {
        for value in values {
            assert!(
                EVENTS.with_borrow(|q| q
                    .iter()
                    .any(|e| matches!(e,Event::Command(c) if c.action==action && c.value==value))),
                "Missing {action} selection {value}"
            );
        }
    }
    Ok(())
}

fn check_page(view: &View, expected: &str) -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = format!("http://{}/test", listener.local_addr()?);
    listener.set_nonblocking(true)?;
    let server = thread::spawn(move || -> Result<()> {
        let until = Instant::now() + Duration::from_secs(12);
        while Instant::now() < until {
            if let Ok((mut socket, _)) = listener.accept() {
                socket.set_nonblocking(false)?;
                socket.set_read_timeout(Some(Duration::from_secs(3)))?;
                let mut request = [0; 4096];
                if socket.read(&mut request)? == 0 {
                    continue;
                }
                // Back from a warning must restore a working page after the fixture exits.
                socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: max-age=120\r\nConnection: close\r\n\r\n<title>Original</title><link rel=icon href=data:,>Test")?;
                return Ok(());
            }
            thread::sleep(Duration::from_millis(10));
        }
        bail!("Fixture was not requested.")
    });
    unsafe {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut token = 0;
        view.web.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, _| {
                let _ = tx.send(());
                Ok(())
            })),
            &mut token,
        )?;
        view.web.Navigate(&HSTRING::from(address))?;
        webview2_com::wait_with_pump(rx)?;
        view.web.remove_NavigationCompleted(token)?;
        server.join().unwrap()?;
        let mut title = PWSTR::null();
        view.web.DocumentTitle(&mut title)?;
        assert_eq!(take_pwstr(title), expected);
    }
    Ok(())
}
