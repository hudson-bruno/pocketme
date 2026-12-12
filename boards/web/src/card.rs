//! The card: the simulator's sample card, compiled into the program (see
//! `build.rs`). Read only, as the console reads the card.
//!
//! The same files as `boards/desktop/card`: one folder per linked game
//! with its INFO.TXT and tile picture. Each GAME.BIN there is a line of
//! text, not a game file; the games themselves are linked in (`games`).

use board_api::files::PATH_MAX;
use board_api::{DirEntry, Files, FsError};

mod files {
    include!(concat!(env!("OUT_DIR"), "/card_files.rs"));
}

/// Every file on the card: its path (`/CONSOLE/GAMES/...`) and bytes.
pub use files::FILES;

/// The card in its slot, read from memory.
#[derive(Clone, Copy, Debug)]
pub struct MemoryCard {
    /// The files (sorted by path).
    pub files: &'static [(&'static str, &'static [u8])],
    /// The card is in the slot.
    pub inserted: bool,
}

impl Default for MemoryCard {
    fn default() -> Self {
        MemoryCard {
            files: FILES,
            inserted: true,
        }
    }
}

impl MemoryCard {
    fn check(&self, path: &str) -> Result<(), FsError> {
        if !self.inserted {
            return Err(FsError::NoCard);
        }
        if path.len() > PATH_MAX || !path.starts_with('/') {
            return Err(FsError::BadName);
        }
        Ok(())
    }

    fn file(&self, path: &str) -> Result<&'static [u8], FsError> {
        self.check(path)?;
        self.files
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, b)| *b)
            .ok_or(FsError::NotFound)
    }
}

impl Files for MemoryCard {
    fn list<F: FnMut(&DirEntry<'_>) -> bool>(
        &mut self,
        dir: &str,
        mut each: F,
    ) -> Result<(), FsError> {
        self.check(dir)?;
        let dir = dir.trim_end_matches('/');
        let mut found = dir.is_empty();
        // The last name handed out: files are sorted, so a folder's
        // files follow each other and it is listed once.
        let mut last: &str = "";
        for (path, bytes) in self.files {
            let Some(rest) = path.strip_prefix(dir).and_then(|r| r.strip_prefix('/')) else {
                continue;
            };
            found = true;
            let (name, is_dir) = match rest.split_once('/') {
                Some((folder, _)) => (folder, true),
                None => (rest, false),
            };
            if name == last {
                continue;
            }
            last = name;
            let size = if is_dir { 0 } else { bytes.len() as u32 };
            if !each(&DirEntry { name, size, is_dir }) {
                break;
            }
        }
        if found {
            Ok(())
        } else {
            Err(FsError::NotFound)
        }
    }

    fn size(&mut self, path: &str) -> Result<u32, FsError> {
        Ok(self.file(path)?.len() as u32)
    }

    fn read_at(&mut self, path: &str, offset: u32, buf: &mut [u8]) -> Result<usize, FsError> {
        let bytes = self.file(path)?;
        let start = (offset as usize).min(bytes.len());
        let n = buf.len().min(bytes.len() - start);
        buf[..n].copy_from_slice(&bytes[start..start + n]);
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(card: &mut MemoryCard, dir: &str) -> Vec<(String, bool)> {
        let mut out = Vec::new();
        card.list(dir, |e| {
            out.push((e.name.to_string(), e.is_dir));
            true
        })
        .unwrap();
        out
    }

    #[test]
    fn folders_and_files_are_listed_once_each() {
        let mut card = MemoryCard::default();
        assert_eq!(names(&mut card, "/"), [("CONSOLE".to_string(), true)]);
        assert_eq!(names(&mut card, "/CONSOLE"), [("GAMES".to_string(), true)]);
        let games = names(&mut card, "/CONSOLE/GAMES");
        assert!(games.len() >= 14 && games.iter().all(|(_, d)| *d));
        let camber = names(&mut card, "/CONSOLE/GAMES/CAMBER/");
        assert!(camber.contains(&("INFO.TXT".to_string(), false)));
        assert_eq!(card.list("/NOPE", |_| true), Err(FsError::NotFound));
    }

    #[test]
    fn files_read_in_pieces_and_folders_are_not_files() {
        let mut card = MemoryCard::default();
        let path = "/CONSOLE/GAMES/CAMBER/INFO.TXT";
        let size = card.size(path).unwrap() as usize;
        let mut whole = vec![0; size + 10];
        assert_eq!(card.read_at(path, 0, &mut whole).unwrap(), size);
        let mut tail = [0; 4];
        assert_eq!(card.read_at(path, size as u32 - 2, &mut tail).unwrap(), 2);
        assert_eq!(tail[..2], whole[size - 2..size]);
        assert_eq!(card.read_at(path, size as u32 + 5, &mut tail).unwrap(), 0);
        assert_eq!(card.size("/CONSOLE/GAMES"), Err(FsError::NotFound));
        assert_eq!(card.size("NO/SLASH"), Err(FsError::BadName));
        card.inserted = false;
        assert_eq!(card.size(path), Err(FsError::NoCard));
    }
}
