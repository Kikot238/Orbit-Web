//! Explicit, time-limited copies from the login editor. Never read clipboard text.
use anyhow::{Result, ensure};
use std::{
    cell::Cell,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        System::{DataExchange::*, Memory::*, Ole::CF_UNICODETEXT},
        UI::WindowsAndMessaging::{KillTimer, SetTimer},
    },
    core::w,
};
use zeroize::{Zeroize, Zeroizing};

pub const TIMER: usize = 2;
const LIFETIME: Duration = Duration::from_secs(30);

#[derive(Clone, Copy)]
struct Pending {
    sequence: u32,
    until: Instant,
}

thread_local! {
    static PENDING:Cell<Option<Pending>>=const {Cell::new(None)};
}

struct Open;
impl Open {
    fn acquire(hwnd: HWND) -> Result<Self> {
        unsafe {
            OpenClipboard(Some(hwnd))?;
        }
        Ok(Self)
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

// SetClipboardData transfers ownership of a movable allocation on success only.
struct Block(HGLOBAL, usize);
impl Block {
    fn new(data: &[u16]) -> Result<Self> {
        let block = Self(
            unsafe { GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(data))? },
            data.len(),
        );
        unsafe {
            let ptr = GlobalLock(block.0).cast::<u16>();
            ensure!(!ptr.is_null(), "Unable to lock clipboard memory");
            std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
            let _ = GlobalUnlock(block.0);
        }
        Ok(block)
    }
    fn publish(self, format: u32) -> Result<()> {
        unsafe {
            SetClipboardData(format, Some(HANDLE(self.0.0)))?;
        }
        std::mem::forget(self);
        Ok(())
    }
}
impl Drop for Block {
    fn drop(&mut self) {
        unsafe {
            let ptr = GlobalLock(self.0).cast::<u16>();
            if !ptr.is_null() {
                std::slice::from_raw_parts_mut(ptr, self.1).zeroize();
                let _ = GlobalUnlock(self.0);
            }
            let _ = GlobalFree(Some(self.0));
        }
    }
}

fn encode(secret: &str) -> Result<Zeroizing<Vec<u16>>> {
    ensure!(
        !secret.is_empty() && !secret.contains('\0') && secret.len() <= 4096,
        "Invalid password length or format"
    );
    let mut encoded = Zeroizing::new(Vec::with_capacity(secret.len() + 1));
    encoded.extend(secret.encode_utf16());
    encoded.push(0);
    Ok(encoded)
}

pub fn copy(hwnd: HWND, secret: &str) -> Result<()> {
    let text = Block::new(&encode(secret)?)?;
    let marker = Block::new(&[1])?;
    unsafe {
        let format = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        ensure!(format != 0, "Clipboard history exclusion unavailable");
        let _guard = Open::acquire(hwnd)?;
        EmptyClipboard()?;
        marker.publish(format)?;
        text.publish(CF_UNICODETEXT.0 as u32)?;
        let sequence = GetClipboardSequenceNumber();
        if sequence == 0 || SetTimer(Some(hwnd), TIMER, LIFETIME.as_millis() as u32, None) == 0 {
            EmptyClipboard()?;
            anyhow::bail!("Clipboard cleanup could not be scheduled");
        }
        PENDING.with(|slot| {
            slot.set(Some(Pending {
                sequence,
                until: Instant::now() + LIFETIME,
            }))
        });
    }
    Ok(())
}

fn still_ours(pending: Pending, sequence: u32, same_owner: bool) -> bool {
    same_owner && sequence != 0 && pending.sequence == sequence
}

pub fn expire(hwnd: HWND, closing: bool) {
    let Some(pending) = PENDING.with(Cell::get) else {
        return;
    };
    if !closing && Instant::now() < pending.until {
        return;
    }
    unsafe {
        // Check ownership and revision while holding the clipboard open. Never
        // clear a later copy, even if someone copied exactly the same string.
        let done = if let Ok(_guard) = Open::acquire(hwnd) {
            let ours = still_ours(
                pending,
                GetClipboardSequenceNumber(),
                GetClipboardOwner() == Ok(hwnd),
            );
            !ours || EmptyClipboard().is_ok()
        } else {
            false
        };
        if done || closing {
            PENDING.with(|slot| slot.set(None));
            let _ = KillTimer(Some(hwnd), TIMER);
        } else {
            let _ = SetTimer(Some(hwnd), TIMER, 1000, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn respects_subsequent_copies() {
        let pending = Pending {
            sequence: 42,
            until: Instant::now(),
        };
        assert!(still_ours(pending, 42, true));
        assert!(!still_ours(pending, 43, true));
        assert!(!still_ours(pending, 42, false));
        assert!(!still_ours(pending, 0, true));
    }
    #[test]
    fn password_text_round_trip() {
        let sample = "  測試🔒$\t'  ";
        let text = encode(sample).unwrap();
        assert_eq!(text.last(), Some(&0));
        assert_eq!(String::from_utf16(&text[..text.len() - 1]).unwrap(), sample);
        assert!(encode("").is_err());
        assert!(encode("a\0b").is_err());
    }
}
