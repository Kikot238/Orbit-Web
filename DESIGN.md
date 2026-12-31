# Orbit certificate warning

## 1. Three divergent concepts

| Approach | Complexity | Latency | Interaction |
| --- | --- | --- | --- |
| Native Windows dialog | Low. A single Win32 prompt. | Fast to open, blocks the window while visible. | Familiar to keyboard users. It gets in the way when comparing tabs. |
| Certificate inspector in a side pane | High. Correlate requests, chain data, redirects and tabs. | Additional COM queries before showing the chain. | Useful to administrators. The risk and exit action compete with technical detail. |
| Inline warning in the existing shell | Small. One state transition and a local template. | Reuses the loaded UI. No renderer startup, polling or certificate fetch. | A clear way out, with a disclosure for people who need the technical explanation. |

## 2. Selected architecture and crate stack

Use the inline warning. The dark canvas and coral shield identify a security interruption. A high-contrast back button gets priority over retry. A keyboard-operable disclosure keeps the explanation close to the affected host.

Ownership flows from WebView2's top-level navigation callback through Orbit's queue to the tab identified by both tab ID and navigation ID. The tab owns its warning. The window hides the site surface and sends the trusted shell a serialized snapshot. The shell displays the host as isolated text. Actions return through the shell channel and must match that tab and navigation.

- `webview2-com 0.39.1` supplies [navigation error categories](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/webview2-idl#corewebview2_web_error_status) and the original error page.
- `windows 0.62` controls the existing child window and focus.
- `url 2` extracts an ASCII host without URL credentials, paths or query parameters.
- `serde 1` and `serde_json 1` carry structured state to the shell. The SVG and UI are built into the executable.

## 3. Core types and state machine

```rust
enum NavigationResult { Loaded, Failed, Certificate(CertIssue) }
enum CertIssue { NameMismatch, Expired, Revoked, Invalid }
struct Warning { host: String, reason: CertIssue, navigation: String }
enum Page { Standard, Warning(Box<Warning>) }
```

A matching failed HTTPS navigation can move the tab to `Warning`. A fresh top-level navigation returns to `Standard`. Late completions are ignored. A background tab cannot commandeer the foreground. Normal errors, client authentication failures and subresources stay under WebView2 control.

Back uses browser history or replaces an empty-history tab with a fresh start page. Retry reloads through WebView2. WebView2 retains certificate enforcement. No additional trust decisions or certificates are stored by Orbit.
