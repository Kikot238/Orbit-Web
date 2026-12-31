use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, time::SystemTime};
use url::Url;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Link {
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub time: u64,
}

impl Link {
    pub fn new(title: &str, url: &str) -> Self {
        Self {
            title: title
                .chars()
                .filter(|c| !c.is_control())
                .take(180)
                .collect(),
            url: url.to_string(),
            time: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub bookmarks: Vec<Link>,
    pub history: Vec<Link>,
    pub shortcuts: Vec<Link>,
    pub theme: String,
    pub engine: String,
    pub tracking: String,
    pub passwords: bool,
    pub autofill: bool,
    pub remember: bool,
    pub saver: bool,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            bookmarks: vec![],
            history: vec![],
            shortcuts: [
                ("YouTube", "https://www.youtube.com/"),
                ("GitHub", "https://github.com/"),
                ("Wikipedia", "https://www.wikipedia.org/"),
                ("Maps", "https://maps.google.com/"),
                ("Reddit", "https://www.reddit.com/"),
            ]
            .map(|(name, url)| Link::new(name, url))
            .into(),
            theme: "Sky".into(),
            engine: "Google".into(),
            tracking: "Balanced".into(),
            passwords: true,
            autofill: false,
            remember: true,
            saver: true,
        }
    }
}

impl Profile {
    pub fn private() -> Self {
        Self {
            passwords: false,
            autofill: false,
            remember: false,
            tracking: "Strict".into(),
            theme: "Midnight".into(),
            engine: "DuckDuckGo".into(),
            ..Self::default()
        }
    }

    pub fn import(&mut self, links: Vec<Link>) -> usize {
        use std::collections::HashSet;
        let mut seen: HashSet<_> = self.bookmarks.iter().map(|l| l.url.clone()).collect();
        let before = self.bookmarks.len();
        for link in links {
            if let Ok(url) = web_url(&link.url)
                && url.len() <= 8192
                && seen.insert(url.clone())
            {
                let title = if link.title.trim().is_empty() {
                    &url
                } else {
                    &link.title
                };
                self.bookmarks.push(Link::new(title, &url));
            }
        }
        self.bookmarks.len() - before
    }

    pub fn load(path: &Path) -> Result<Self> {
        match fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec(self)?)?;
        fs::rename(tmp, path)?;
        Ok(())
    }

    pub fn visit(&mut self, link: Link) {
        if !self.remember {
            return;
        }
        if let Some(last) = self.history.first_mut().filter(|l| l.url == link.url) {
            *last = link;
        } else {
            self.history.insert(0, link);
            self.history.truncate(500);
        }
    }

    pub fn bookmark(&mut self, link: Link) {
        if let Some(i) = self.bookmarks.iter().position(|l| l.url == link.url) {
            self.bookmarks.remove(i);
        } else {
            self.bookmarks.insert(0, link);
        }
    }
}

pub fn web_url(input: &str) -> Result<String> {
    let url = Url::parse(input)?;
    ensure!(
        matches!(url.scheme(), "http" | "https") && url.host().is_some(),
        "Only HTTP and HTTPS addresses are supported."
    );
    ensure!(
        url.username().is_empty() && url.password().is_none(),
        "Remove the username or password from the address."
    );
    Ok(url.into())
}

fn address(input: &str) -> Result<Option<String>> {
    let lower = input.to_ascii_lowercase();
    if lower.starts_with("http:") || lower.starts_with("https:") {
        return web_url(input).map(Some);
    }
    let host = lower.split(['/', '?', '#']).next().unwrap_or("");
    let local = host == "localhost"
        || host.starts_with("localhost:")
        || host.starts_with("127.")
        || host.starts_with("[::1]");
    if !host.contains(char::is_whitespace)
        && (local || host.contains('.') || host.starts_with('['))
        && !host.contains('@')
        && !host.ends_with(':')
    {
        let scheme = if local { "http" } else { "https" };
        return web_url(&format!("{scheme}://{input}")).map(Some);
    }
    if Url::parse(input).is_ok() || input.starts_with("//") {
        bail!("Only HTTP and HTTPS addresses are supported.");
    }
    Ok(None)
}

pub fn destination(input: &str, engine: &str) -> Result<String> {
    let input = input.trim();
    ensure!(
        !input.is_empty() && !input.contains(char::is_control),
        "Enter a valid address or search term."
    );
    if let Some(url) = address(input)? {
        return Ok(url);
    }
    ensure!(!engine.is_empty(), "Enter a website address.");
    let mut url = Url::parse(match engine {
        "DuckDuckGo" => "https://duckduckgo.com/",
        "Bing" => "https://www.bing.com/search",
        _ => "https://www.google.com/search",
    })?;
    url.query_pairs_mut().append_pair("q", input);
    Ok(url.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_window_has_no_saved_visits_or_autofill() {
        let mut profile = Profile::private();
        profile.visit(Link::new("Test", "https://example.org/"));
        assert!(profile.history.is_empty());
        assert!(!profile.passwords && !profile.autofill && !profile.remember);
        assert_eq!(profile.tracking, "Strict");
    }

    #[test]
    fn old_profile_gets_new_defaults() {
        let profile: Profile = serde_json::from_str(r#"{"theme":"Mint","engine":"Bing"}"#).unwrap();
        assert_eq!(profile.theme, "Mint");
        assert_eq!(profile.engine, "Bing");
        assert!(profile.saver && profile.remember);
        assert_eq!(profile.tracking, "Balanced");
    }

    #[test]
    fn import_only_unique_web_bookmarks() {
        let mut profile = Profile::default();
        let entries: Vec<Link> = serde_json::from_str(
            r#"[
          {"title":"Sample","url":"https://EXAMPLE.org"},
          {"title":"Duplicate","url":"https://example.org/"},
          {"title":"Script","url":"javascript:alert(1)"},
          {"title":"Credentials","url":"https://user:password@example.net/"},
          {"title":"Local","url":"file:///C:/example"}
        ]"#,
        )
        .unwrap();
        assert_eq!(profile.import(entries.clone()), 1);
        assert_eq!(profile.import(entries), 0);
        assert_eq!(profile.bookmarks[0].url, "https://example.org/");
        assert!(profile.history.is_empty());
    }
    #[test]
    fn urls_and_local_servers() {
        for (input, expected) in [
            (" example.org ", "https://example.org/"),
            ("localhost:8101/a", "http://localhost:8101/a"),
            ("[::1]:80", "http://[::1]/"),
            ("http://EXAMPLE.net/a b", "http://example.net/a%20b"),
            ("bücher.de", "https://xn--bcher-kva.de/"),
        ] {
            assert_eq!(destination(input, "Google").unwrap(), expected);
        }
    }

    #[test]
    fn search_encodes_queries() {
        assert_eq!(
            destination("rust & c++?", "Google").unwrap(),
            "https://www.google.com/search?q=rust+%26+c%2B%2B%3F"
        );
        assert_eq!(
            destination("a b", "DuckDuckGo").unwrap(),
            "https://duckduckgo.com/?q=a+b"
        );
        assert!(destination("a b", "").is_err());
    }

    #[test]
    fn unsupported_schemes_and_credentials() {
        for input in [
            "javascript:alert(1)",
            "file:///a.txt",
            "data:text/html,x",
            "https://user:secret@example.org",
            "",
            "ftp://host.net",
            "chrome://settings",
            "https://",
        ] {
            assert!(destination(input, "Google").is_err(), "{input}");
        }
    }

    #[test]
    fn saved_links() {
        let mut p = Profile::default();
        let link = Link::new("A", "https://a.org/");
        p.bookmark(link.clone());
        let path = std::env::temp_dir().join(format!("orbit-test-{}.json", std::process::id()));
        p.save(&path).unwrap();
        p.visit(link.clone());
        p.visit(link.clone());
        p.save(&path).unwrap();
        let mut p = Profile::load(&path).unwrap();
        fs::remove_file(path).unwrap();
        assert_eq!(p.history.len(), 1);
        assert_eq!(p.bookmarks.len(), 1);
        p.bookmark(link);
        assert!(p.bookmarks.is_empty());
        for i in 0..510 {
            p.visit(Link::new("B", &format!("https://b.org/{i}")));
        }
        assert_eq!(p.history.len(), 500);
        assert_eq!(p.history[0].url, "https://b.org/509");
    }
}
