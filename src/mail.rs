use anyhow::{Context, Result, ensure};
use mail_parser::MessageParser;
use serde_json::{Value, json};
use std::{
    ffi::OsString,
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    os::windows::ffi::OsStringExt,
};
use windows::{
    Win32::{Foundation::HWND, UI::Controls::Dialogs::*},
    core::{PWSTR, w},
};

const PAGE: usize = 30;
const HEADER_LIMIT: usize = 64 * 1024;
const PREVIEW_LIMIT: u64 = 2 * 1024 * 1024;

pub struct Archive {
    file: BufReader<File>,
    pages: Vec<u64>,
    ranges: Vec<(u64, u64)>,
    next: Option<u64>,
}

impl Archive {
    pub fn pick(hwnd: HWND) -> Result<Option<Self>> {
        let mut name = vec![0u16; 32768];
        let mut dialog = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: hwnd,
            lpstrFile: PWSTR(name.as_mut_ptr()),
            nMaxFile: name.len() as u32,
            lpstrTitle: w!("Open a Google Takeout mailbox"),
            lpstrFilter: w!("Mailbox files (*.mbox)\0*.mbox\0\0"),
            Flags: OFN_FILEMUSTEXIST
                | OFN_PATHMUSTEXIST
                | OFN_NOCHANGEDIR
                | OFN_DONTADDTORECENT
                | OFN_EXPLORER,
            ..Default::default()
        };
        if !unsafe { GetOpenFileNameW(&mut dialog) }.as_bool() {
            return Ok(None);
        }
        let end = name
            .iter()
            .position(|n| *n == 0)
            .context("Invalid file name")?;
        let path = OsString::from_wide(&name[..end]);
        Ok(Some(Self::new(File::open(path)?)))
    }

    fn new(file: File) -> Self {
        Self {
            file: BufReader::with_capacity(128 * 1024, file),
            pages: vec![0],
            ranges: vec![],
            next: None,
        }
    }

    // Retain only the current page's offsets. Attachments and complete mailboxes
    // never enter the toolbar or the browser's profile.
    pub fn page(&mut self, direction: &str) -> Result<Value> {
        match direction {
            "next" => self.pages.push(self.next.context("End of archive")?),
            "prev" if self.pages.len() > 1 => {
                self.pages.pop();
            }
            _ => {}
        }
        let f = &mut self.file;
        let mut pos = *self.pages.last().unwrap();
        f.seek(SeekFrom::Start(pos))?;
        let mut start = None;
        let mut header = Vec::new();
        let mut line = Vec::new();
        let mut items = Vec::new();
        let mut in_header = false;
        let parser = MessageParser::default();
        self.ranges.clear();
        self.next = None;
        loop {
            line.clear();
            let n = f
                .by_ref()
                .take(HEADER_LIMIT as u64)
                .read_until(b'\n', &mut line)?;
            let separator = line.starts_with(b"From ");
            if n == 0 || separator {
                if let Some(offset) = start {
                    self.ranges.push((offset, pos));
                    let parsed = parser.parse_headers(&header);
                    let subject = parsed
                        .as_ref()
                        .and_then(|m| m.subject())
                        .unwrap_or("(No subject)");
                    let sender = parsed
                        .as_ref()
                        .and_then(|m| m.from())
                        .and_then(|a| a.first())
                        .and_then(|a| a.address().or_else(|| a.name()))
                        .unwrap_or("Unknown sender");
                    let date = parsed
                        .as_ref()
                        .and_then(|m| m.date())
                        .map(|d| d.to_rfc3339());
                    items.push(
                        json!({"subject":subject.chars().take(300).collect::<String>(),
                        "sender":sender.chars().take(240).collect::<String>(),"date":date}),
                    );
                }
                if n == 0 {
                    break;
                }
                if items.len() == PAGE {
                    self.next = Some(pos);
                    break;
                }
                in_header = true;
                header.clear();
            } else if in_header && header.len() + n <= HEADER_LIMIT {
                header.extend_from_slice(&line);
                in_header = line != b"\n" && line != b"\r\n";
            }
            pos += n as u64;
            if !line.ends_with(b"\n") {
                pos += f.skip_until(b'\n')? as u64;
            }
            if separator {
                start = Some(pos);
            }
            ensure!(
                start.is_some(),
                "Choose an unzipped MBOX file from Google Takeout."
            );
        }
        ensure!(!items.is_empty(), "No messages found in this mailbox.");
        Ok(json!({"mailPage":{"items":items,"number":self.pages.len(),"more":self.next.is_some()}}))
    }

    pub fn read(&mut self, id: usize) -> Result<Value> {
        let &(start, end) = self
            .ranges
            .get(id)
            .context("Choose a message from this page")?;
        let mut bytes = Vec::new();
        self.file.seek(SeekFrom::Start(start))?;
        self.file
            .by_ref()
            .take((end - start).min(PREVIEW_LIMIT))
            .read_to_end(&mut bytes)?;
        let message = MessageParser::default()
            .parse(&bytes)
            .context("Could not decode message")?;
        let text = message
            .body_text(0)
            .unwrap_or_else(|| "No text preview available.".into());
        let preview: String = text.chars().take(100000).collect();
        Ok(
            json!({"mailItem":{"id":id,"text":preview,"limited":end-start>PREVIEW_LIMIT || text.len()>preview.len()}}),
        )
    }
}

#[test]
fn paged_archive() {
    use std::io::Write;
    let path = std::env::temp_dir().join(format!("orbit-sample-{}.mbox", std::process::id()));
    let mut output = File::create_new(&path).unwrap();
    for i in 0..31 {
        writeln!(output,"From example@test.invalid Sat Jan 01 12:00:00 2022\nFrom: A <example@test.invalid>\nSubject: Item {i}\nContent-Type: text/plain\n\nHello {i}\n").unwrap();
    }
    drop(output);
    let mut archive = Archive::new(File::open(&path).unwrap());
    let first = archive.page("").unwrap();
    assert_eq!(first["mailPage"]["items"][0]["subject"], "Item 0");
    assert_eq!(first["mailPage"]["items"].as_array().unwrap().len(), 30);
    let last = archive.page("next").unwrap();
    assert_eq!(last["mailPage"]["more"], false);
    assert!(
        archive.read(0).unwrap()["mailItem"]["text"]
            .as_str()
            .unwrap()
            .contains("Hello 30")
    );
    assert!(archive.read(1).is_err());
    assert_eq!(
        archive.page("prev").unwrap()["mailPage"]["items"][29]["subject"],
        "Item 29"
    );
    drop(archive);
    std::fs::remove_file(path).unwrap();
}
