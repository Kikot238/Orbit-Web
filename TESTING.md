# Orbit 0.3.4 verification

The automated checks use synthetic data and disposable WebView2 profiles. No personal browser profile is used.

Passed checks include 14 Rust tests for the vault lifecycle, clipboard ownership, profile settings, imported links, URL handling, mailbox reading, certificate categories and process memory counters.

The task manager test uses actual process information from a disposable WebView2 environment. It verifies a nonzero private memory reading for Orbit, renders multiple processes in the panel, exercises Refresh and the maintenance update, opens tab management and dismisses the panel. A screenshot is captured for visual inspection.

The desktop integration test covers installation, disabling, enabling and removal of a synthetic extension, shell profile isolation, page navigation, suspension and resumption, password form rendering and copying while masked, and certificate warning layouts.

For the settings controls it opens every theme, search engine and tracking dropdown, checks that options have visible bounds, verifies keyboard navigation and Escape, confirms that page updates preserve open state and focus, selects every value and checks its native command. The Customize Orbit rendering is also captured for visual inspection.

The component test clicks enabled buttons in the toolbar, menu, settings, privacy, bookmarks, history, tabs, extensions and vault panels with synthetic state. These component clicks enqueue commands without executing external effects. This covers button wiring, while the dedicated integration checks cover the operations listed above.

A self-signed loopback HTTPS fixture verifies rejection, retry, history back and forward, stale-command rejection, switching tabs and leaving a tab with no history. Expanding details keeps the new warning visible.

JavaScript syntax, Rust formatting, release compilation and Clippy checks pass.

This is not exhaustive manual testing of every workflow. OS print and file dialogs, downloads from external websites, Google sign-in, third-party extensions and every website remain outside this test run. The certificate bypass requested for Continue was not implemented.
