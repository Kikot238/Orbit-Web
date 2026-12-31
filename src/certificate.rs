use serde::Serialize;
use webview2_com::Microsoft::Web::WebView2::Win32::*;

#[derive(Debug, PartialEq)]
pub enum NavigationResult {
    Loaded,
    Failed,
    Certificate(CertIssue),
}

impl NavigationResult {
    pub fn failure(status: COREWEBVIEW2_WEB_ERROR_STATUS) -> Self {
        use CertIssue::*;
        Self::Certificate(match status {
            COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT => NameMismatch,
            COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED => Expired,
            COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED => Revoked,
            COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID => Invalid,
            _ => return Self::Failed,
        })
    }
}

#[derive(Debug, PartialEq, Serialize)]
pub enum CertIssue {
    NameMismatch,
    Expired,
    Revoked,
    Invalid,
}

#[derive(Serialize)]
pub struct Warning {
    host: String,
    reason: CertIssue,
    // Pass the full u64 through JavaScript without loss of precision.
    navigation: String,
}

#[derive(Serialize)]
pub enum Page {
    Standard,
    Warning(Box<Warning>),
}

impl Page {
    pub fn for_error(source: &str, nav: u64, reason: CertIssue) -> Self {
        let Ok(url) = url::Url::parse(source) else {
            return Self::Standard;
        };
        let Some(host) = url.host_str().filter(|_| url.scheme() == "https") else {
            return Self::Standard;
        };
        Self::Warning(Box::new(Warning {
            host: host.to_owned(),
            navigation: nav.to_string(),
            reason,
        }))
    }

    pub fn blocked(&self) -> bool {
        matches!(self, Self::Warning(_))
    }

    pub fn accepts(&self, nav: &str) -> bool {
        matches!(self, Self::Warning(w) if w.navigation == nav)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_server_certificate_errors_use_the_warning() {
        use CertIssue::*;
        use NavigationResult::*;
        for (status, issue) in [
            (COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED, Expired),
            (COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED, Revoked),
            (
                COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT,
                NameMismatch,
            ),
            (
                COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID,
                Invalid,
            ),
        ] {
            assert_eq!(NavigationResult::failure(status), Certificate(issue));
        }
        for status in [
            COREWEBVIEW2_WEB_ERROR_STATUS_CLIENT_CERTIFICATE_CONTAINS_ERRORS,
            COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT,
            COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED,
        ] {
            assert_eq!(NavigationResult::failure(status), Failed);
        }
    }

    #[test]
    fn only_the_https_host_is_shown_and_navigation_must_match() {
        let page = Page::for_error(
            "https://other.test@EXAMPLE.test:8443/private?token=1#fragment",
            u64::MAX,
            CertIssue::Invalid,
        );
        assert!(page.accepts(&u64::MAX.to_string()));
        assert!(!page.accepts("1"));
        assert!(!Page::Standard.accepts(&u64::MAX.to_string()));
        assert_eq!(
            serde_json::to_value(page).unwrap(),
            serde_json::json!({
                "Warning":{"host":"example.test","reason":"Invalid","navigation":u64::MAX.to_string()}
            })
        );
        for source in ["", "about:blank", "http://example.test", "invalid"] {
            assert!(!Page::for_error(source, 1, CertIssue::Invalid).blocked());
        }
    }
}
