use crate::view::View;
use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use serde_json::Value;
use std::{fs, path::Path, sync::mpsc};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::{
        Foundation::{ERROR_CANCELLED, HWND},
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{BOOL, HSTRING, Interface, PWSTR, w},
};

#[derive(Serialize)]
struct Extension {
    id: String,
    name: String,
    enabled: bool,
    #[serde(skip)]
    handle: ICoreWebView2BrowserExtension,
}

fn list(profile: ICoreWebView2Profile7) -> Result<Vec<Extension>> {
    let (tx, rx) = mpsc::channel();
    ProfileGetBrowserExtensionsCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe { Ok(profile.GetBrowserExtensions(&handler)?) }),
        Box::new(move |status, items| {
            status?;
            let _ = tx.send(items);
            Ok(())
        }),
    )?;
    let items = rx.recv()?.context("No extension list returned.")?;
    let mut result = Vec::new();
    unsafe {
        let mut count = 0;
        items.Count(&mut count)?;
        for i in 0..count {
            let handle = items.GetValueAtIndex(i)?;
            let mut enabled = BOOL(0);
            let mut s = PWSTR::null();
            handle.IsEnabled(&mut enabled)?;
            handle.Id(&mut s)?;
            let id = take_pwstr(s);
            // Runtime-owned clipboard and PDF components are not user extensions.
            if matches!(
                id.as_str(),
                "dgiklkfkllikcanfonkcabmbdfmgleag" | "mhjfbmdgcfjbbpaeojofohoefgiehjai"
            ) {
                continue;
            }
            handle.Name(&mut s)?;
            result.push(Extension {
                id,
                name: take_pwstr(s),
                enabled: enabled.as_bool(),
                handle,
            });
        }
    }
    Ok(result)
}

pub(crate) fn install(profile: ICoreWebView2Profile7, folder: &Path) -> Result<()> {
    let path = HSTRING::from(folder.as_os_str());
    ProfileAddBrowserExtensionCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe { Ok(profile.AddBrowserExtension(&path, &handler)?) }),
        Box::new(|status, _| status),
    )
    .context("WebView2 could not load this extension. Check its manifest and supported APIs.")?;
    Ok(())
}

fn change(extension: Extension, operation: &str) -> Result<()> {
    let handle = extension.handle;
    match operation {
        "extRemove" => BrowserExtensionRemoveCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| unsafe { Ok(handle.Remove(&handler)?) }),
            Box::new(|status| status),
        )?,
        "extEnable" | "extDisable" => {
            let enable = operation == "extEnable";
            BrowserExtensionEnableCompletedHandler::wait_for_async_operation(
                Box::new(move |handler| unsafe { Ok(handle.Enable(enable, &handler)?) }),
                Box::new(|status| status),
            )?;
        }
        _ => bail!("Unsupported extension action."),
    }
    Ok(())
}

fn summary(folder: &Path) -> Result<String> {
    let file = folder.join("manifest.json");
    ensure!(
        file.is_file(),
        "Choose the unpacked folder containing manifest.json."
    );
    ensure!(
        file.metadata()?.len() <= 1024 * 1024,
        "Extension manifest exceeds 1 MiB."
    );
    let raw = fs::read_to_string(file)?;
    let m: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
        .context("Invalid manifest.json")?;
    let name = m["name"].as_str().context("Missing extension name.")?;
    let version = m["version"]
        .as_str()
        .context("Missing extension version.")?;
    ensure!(
        m["manifest_version"] == 3,
        "Orbit supports Manifest V3 folders."
    );
    let mut permissions = Vec::new();
    for key in [
        "permissions",
        "host_permissions",
        "optional_permissions",
        "optional_host_permissions",
    ] {
        if let Some(array) = m[key].as_array() {
            permissions.extend(array.iter().filter_map(Value::as_str));
        }
    }
    if let Some(scripts) = m["content_scripts"].as_array() {
        for script in scripts {
            if let Some(matches) = script["matches"].as_array() {
                permissions.extend(matches.iter().filter_map(Value::as_str));
            }
        }
    }
    permissions.sort_unstable();
    permissions.dedup();
    let clean = |s: &str| {
        s.chars()
            .filter(|c| {
                !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
            .collect::<String>()
    };
    let declared = if permissions.is_empty() {
        "None listed".into()
    } else {
        clean(&permissions.join(", "))
    };
    ensure!(
        declared.len() < 1400 && name.len() < 140 && version.len() < 60,
        "Permissions or metadata too long to review. Inspect the manifest first."
    );
    Ok(format!(
        "Load this unpacked extension?\n\nExtensions may read or change data on pages you visit. Only load code you trust. Keep its folder in place. Future changes there may change what runs.\n\n{}  {}\n{}\n\nDeclared permissions, optional access and page matches\n{}",
        clean(name),
        clean(version),
        folder.display(),
        declared
    ))
}

fn pick_and_confirm(hwnd: HWND, profile: ICoreWebView2Profile7) -> Result<()> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(
            dialog.GetOptions()?
                | FOS_PICKFOLDERS
                | FOS_FORCEFILESYSTEM
                | FOS_PATHMUSTEXIST
                | FOS_DONTADDTORECENT,
        )?;
        dialog.SetTitle(w!(
            "Select the unpacked extension folder containing manifest.json"
        ))?;
        if let Err(err) = dialog.Show(Some(hwnd)) {
            if err.code() == ERROR_CANCELLED.to_hresult() {
                return Ok(());
            }
            return Err(err.into());
        }
        let path = take_pwstr(dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?);
        let folder = Path::new(&path);
        let message = summary(folder)?;
        if MessageBoxW(
            Some(hwnd),
            &HSTRING::from(message),
            w!("Orbit extensions"),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        ) == IDYES
        {
            install(profile, folder)?;
        }
    }
    Ok(())
}

pub fn manage(view: &View, hwnd: HWND, action: &str, id: &str) -> Result<Value> {
    let profile = view.profile()?.cast::<ICoreWebView2Profile7>()?;
    match action {
        "extList" => {}
        "extInstall" => pick_and_confirm(hwnd, profile.clone())?,
        _ => {
            let target = list(profile.clone())?
                .into_iter()
                .find(|item| item.id == id)
                .context("Extension no longer installed.")?;
            change(target, action)?;
        }
    }
    Ok(serde_json::json!({"extensions":list(profile)?}))
}
