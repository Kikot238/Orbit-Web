# Orbit

Orbit is an experimental Windows browser built with Rust and Microsoft Edge WebView2. The toolbar and new-tab interface use embedded HTML, CSS and JavaScript. Rust handles the Windows frame, tab lifecycle, navigation, settings and local files. Each website gets a separate WebView2 controller with the toolbar messaging bridge disabled.

This independent project has no affiliation with Google or Microsoft. Orbit supports a subset of Chromium extensions. It lacks Chrome Sync, automatic app updates, and some Chrome features. It has not received a security audit.

**Upgrading to 0.3.4** — Close older Orbit windows before starting this release. WebView2 requires compatible runtime options across all processes using one data directory.

**Browser task manager** now opens inside Orbit. Use the menu or Shift+Esc to see process IDs, private committed memory and resident memory. It refreshes every five seconds while open, with a manual Refresh button and a link to tab unloading. It includes the current Orbit process and WebView2 processes sharing its profile. It excludes crash reporting and other Orbit application processes. These memory measures differ from Windows Task Manager. CPU and network counters are not included.

## Certificate warnings

When WebView2 rejects an HTTPS page because of a server certificate error, Orbit shows the affected host and a way back. **Go back** returns to the previous page. **Back to new tab** starts fresh if there is no previous page. **Try again** reloads the address with the same certificate checks.

Expand **Certificate details** for the reported problem and suggested next step. Orbit adds no certificate exceptions. See the [design notes](DESIGN.md) for the tab state model.

Customize Orbit and tracking prevention use choices rendered inside the panel. Click the current value to expand them. Use arrow keys, Home or End to move between choices, Enter or Space to select, and Escape to close. The open control and keyboard focus survive page updates.

## Build on Windows

Use 64-bit Windows, a recent stable Rust MSVC toolchain with edition 2024 and let-chain support, Visual Studio C++ Build Tools with the Windows SDK, and a current [WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). The UI assets and icon are compiled into the executable.

```powershell
cargo test --locked --release
cargo test --locked --release unpacked_extension_lifecycle -- --ignored
cargo clippy --locked --release --all-targets -- -D warnings
.\build-release.ps1
.\target\release\Orbit.exe
```

The second command runs an optional desktop integration test. It creates a disposable profile under the Windows temporary directory, installs a synthetic extension there, and tests it against a loopback HTTP page. It also checks profile isolation, component rendering, suspension and resumption. The build script remaps common local paths in Rust diagnostics so they do not expose Windows usernames in the release executable. For local development, use `cargo build --locked --release`.

To include the full warning flow in the desktop test, set `ORBIT_TEST_TLS_PORT` to the port of a local HTTPS test server on `127.0.0.1` with an untrusted self-signed certificate. Set `ORBIT_CAPTURE_WARNING=1` to also save screenshots in `target`. The tests use a temporary browser profile.

An optional address or search query opens in the first tab. The private window accepts the same argument.

```powershell
.\target\release\Orbit.exe --incognito https://example.org/
```

## Controls

| Action | Shortcut or location |
| --- | --- |
| Move or maximize the window | Drag or double-click empty tab-strip space |
| Address bar | Ctrl+L |
| New tab or close tab | Ctrl+T or Ctrl+W |
| Next or previous tab | Ctrl+Tab or Ctrl+Shift+Tab |
| Reopen last closed address | Ctrl+Shift+T, with recent visits enabled |
| Incognito window | Ctrl+Shift+N |
| Privacy controls | Shield button or Ctrl+Shift+Delete |
| Bookmark or remove current page | Ctrl+D |
| Bookmarks or history | Ctrl+Shift+O or Ctrl+H |
| Downloads | Ctrl+J on a web page |
| Browser task manager | Shift+Esc |
| Extensions | Puzzle button or Ctrl+Shift+X |
| Password manager | Menu or Ctrl+Shift+P |
| Print, mute, duplicate, developer tools | Three-dot menu |

## Extensions

Choose **Extensions → Load unpacked** and select a folder containing a Manifest V3 `manifest.json`. Review the permissions and site patterns before approving. Install only code you trust. A permitted extension can access page data, including information you type. Keep the folder in place and protect it from untrusted changes.

Use the toggle beside an extension to enable or disable it. The trash button removes it from the WebView2 profile after confirmation. It leaves the original folder intact. Reload affected tabs after changes. Re-selecting the same folder reinstalls it. Orbit separates the toolbar and vault from the website profile. Incognito has extensions disabled.

The [WebView2 extension API](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2profile7) supports local unpacked extensions. Chrome Web Store installs, CRX packages and browser-action popups are unavailable. Some extensions rely on unsupported browser APIs. Extensions may run background workers and increase memory usage.

## Password manager

1. Open **Menu → Password manager** in a regular window. Create a unique master password of at least 12 characters. Store it safely. There is no reset or recovery service.
2. Choose **Add login**. Enter a web address, username and password, or generate a random password. Orbit saves the website origin, dropping the path and query.
3. Search by site or username. Open an entry to edit it. The eye button reveals the password for 15 seconds. Save changes or select **Delete** and confirm. Changing a vault entry does not change the password on the website.
4. To use a login, select **Copy password** beside the eye and paste with **Ctrl+V** into the intended site's password field. You can also paste into the master password fields. Use a different password for each site.
5. Select **Lock** before leaving the computer. The vault also locks on app deactivation, tab or panel changes and after about two minutes without vault interaction. Unsaved changes are discarded. Only one instance may unlock the vault at a time.

The Copy button works while the login is masked. It requests [Windows clipboard history and sync exclusion](https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats). Orbit tries to clear its own copy after 30 seconds or on normal window close. A subsequent copy takes priority. Locking the vault leaves this short paste window open. Other apps and clipboard utilities can still read or retain the password. Cleanup can fail after a crash. These protections do not apply to text copied from outside Orbit.

The local file `%LOCALAPPDATA%\OrbitBrowser\logins.orbit` contains an encrypted collection of site names, usernames and passwords. The v1 format uses Argon2id with a 16-byte random salt, 19 MiB of memory, two passes and one lane. XChaCha20-Poly1305 authenticates the contents with a fresh random nonce for each write. The master password is never written by Orbit. The vault is limited to 8 MiB. Back up the encrypted file with the vault locked. Secrets may exist in application and WebView2 memory during use. The vault does not protect against malware running as the user.

Orbit vault entries are added manually and are separate from WebView2 autofill. Orbit does not read or migrate passwords from other stores, capture web forms or automatically fill vault entries. The vault has not been independently audited. Evaluate it with test data before trusting it with sensitive accounts.

## Memory

Memory saver is enabled by default. It requests a lower [WebView2 memory target](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/winrt/microsoft_web_webview2_core/corewebview2memoryusagetargetlevel) for inactive pages and minimized windows. The runtime decides how much memory it can release. Include the WebView2 subprocesses when measuring usage.

After a minute in the background, eligible silent tabs are [suspended](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_3) until selected. This can pause page timers and background updates. Turn off **Customize Orbit → Memory saver** if a site needs continuous updates.

To release a background page, open **All tabs** at the top left, choose the activity icon and confirm **Unload this tab**. This closes the web view, so form input, playback, page history and scroll position are lost. Selecting the tab reloads its URL. Orbit never automatically discards an open form.

Orbit disables DirectComposition for its own WebView2 environment to work around a blank window on some Windows systems.

## Profile and privacy

- Regular windows store settings, bookmarks, shortcuts and up to 500 recent visits in plain JSON under `%LOCALAPPDATA%\OrbitBrowser\profile.json`. URLs can contain sensitive information. Use one regular Orbit instance at a time because concurrent instances can overwrite profile changes.
- **Privacy and security** controls tracking prevention, recent visits and clearing individual categories of data. Turning off recent visits only stops Orbit's own recent and closed-tab lists. It does not isolate site storage.
- **WebView2 autofill** can offer to save or update logins on supported sites. [Previously saved logins may still autofill](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2profile6) if new saving is switched off. Clear these logins together from the locked password manager panel. This leaves the encrypted Orbit vault intact. General form autofill defaults to off.
- Incognito uses a separate [InPrivate controller](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2controlleroptions) for the interface and for each page, with a separate WebView2 data directory. It starts with strict tracking prevention, DuckDuckGo search and the Midnight theme. Orbit skips profile JSON reads and writes, saved logins, general autofill and recently closed addresses. Bookmarks and settings are temporary. Close all private windows to end the session. Downloaded files remain. Incognito does not hide traffic from sites or network operators.
- The normal and private runtime folders are under `%LOCALAPPDATA%\OrbitBrowser`. Keep all runtime data, credentials and personal exports outside the repository.

## Move data from Chrome and Gmail

Open **Menu → Google and import** in a regular window.

1. [Export Chrome bookmarks](https://support.google.com/chrome/answer/96816) as HTML. Select **Import bookmarks** in Orbit. The importer flattens folders, skips duplicate addresses, and accepts HTTP and HTTPS links only. The limit is 32 MiB and 20,000 links per file. Use search to narrow large lists.
2. For live mail use **Gmail in Orbit**. [Google may decline sign-in in embedded browsers](https://support.google.com/accounts/answer/7675428). **Open Gmail** launches the default browser instead. Orbit does not copy cookies, account sessions or Google credentials.
3. To read an offline archive, export Mail from [Google Takeout](https://takeout.google.com/), extract the archive, and choose **Open mailbox file**. Orbit reads the selected MBOX in pages of 30 messages and displays text previews. Previews use the first 2 MiB of the encoded message and up to 100,000 text characters. Attachments and active HTML are not opened. Large files may take time to scan. Reopen the file to read it again. This is a read-only viewer with no live synchronization.

Google [limits access to the private Chrome Sync APIs](https://blog.chromium.org/2021/01/limiting-private-api-availability-in.html). Orbit does not integrate with those APIs.

## Before distributing

Review the source, dependency licenses, release signing and runtime requirements. Publish only project files. Keep generated executables separate from source and exclude test profiles and mail exports. No project license is selected in this snapshot.
