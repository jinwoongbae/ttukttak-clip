//! The fonts installed on this computer: found once in the background, by
//! reading only each file's name and character tables.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Debug)]
pub struct FontInfo {
    /// The full name, in Korean when the font gives one (맑은 고딕 Bold).
    pub name: String,
    pub path: PathBuf,
    /// The face within a collection (.ttc).
    pub index: u32,
    /// Has Hangul syllables.
    pub hangul: bool,
}

static LIST: OnceLock<Vec<FontInfo>> = OnceLock::new();
static STARTED: OnceLock<()> = OnceLock::new();

/// The installed fonts, Hangul ones first, or None while still looking
/// (the first call starts the search).
pub fn list() -> Option<&'static [FontInfo]> {
    STARTED.get_or_init(|| {
        std::thread::spawn(|| {
            list_now();
        });
    });
    LIST.get().map(Vec::as_slice)
}

/// The installed fonts, waiting for the search if it is still running.
pub fn list_now() -> &'static [FontInfo] {
    LIST.get_or_init(scan)
}

fn dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(w) = std::env::var("WINDIR") {
        v.push(PathBuf::from(w).join("Fonts"));
    }
    if let Ok(l) = std::env::var("LOCALAPPDATA") {
        v.push(PathBuf::from(l).join("Microsoft").join("Windows").join("Fonts"));
    }
    v.extend(["/usr/share/fonts", "/usr/local/share/fonts", "/Library/Fonts", "/System/Library/Fonts"].map(PathBuf::from));
    v
}

fn scan() -> Vec<FontInfo> {
    let mut files = Vec::new();
    for d in dirs() {
        walk(&d, &mut files, 0);
    }
    let mut out: Vec<FontInfo> = files.iter().flat_map(|p| read_faces(p).unwrap_or_default()).collect();
    out.sort_by(|a, b| b.hangul.cmp(&a.hangul).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out.dedup_by(|a, b| a.name == b.name);
    out
}

fn walk(d: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    let Ok(rd) = std::fs::read_dir(d) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth < 3 {
                walk(&p, out, depth + 1);
            }
        } else if p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["ttf", "otf", "ttc"].contains(&e.to_ascii_lowercase().as_str())) {
            out.push(p);
        }
    }
}

fn be16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn read_at(f: &mut File, at: u64, len: usize) -> Option<Vec<u8>> {
    f.seek(SeekFrom::Start(at)).ok()?;
    let mut b = vec![0; len];
    f.read_exact(&mut b).ok()?;
    Some(b)
}

fn read_faces(path: &Path) -> Option<Vec<FontInfo>> {
    let mut f = File::open(path).ok()?;
    let head = read_at(&mut f, 0, 12)?;
    let starts: Vec<u32> = if &head[0..4] == b"ttcf" {
        let n = be32(&head, 8)?.min(64) as usize;
        let t = read_at(&mut f, 12, n * 4)?;
        (0..n).filter_map(|i| be32(&t, i * 4)).collect()
    } else {
        vec![0]
    };
    let mut out = Vec::new();
    for (index, start) in starts.into_iter().enumerate() {
        if let Some(fi) = read_face(&mut f, start as u64, path, index as u32) {
            out.push(fi);
        }
    }
    Some(out)
}

fn read_face(f: &mut File, start: u64, path: &Path, index: u32) -> Option<FontInfo> {
    let head = read_at(f, start, 12)?;
    let n = be16(&head, 4)? as usize;
    let dir = read_at(f, start + 12, n * 16)?;
    let table = |tag: &[u8; 4]| (0..n).find(|i| &dir[i * 16..i * 16 + 4] == tag).and_then(|i| Some((be32(&dir, i * 16 + 8)? as u64, be32(&dir, i * 16 + 12)? as usize)));
    let (no, nl) = table(b"name")?;
    let names = read_at(f, no, nl.min(1 << 20))?;
    let name = full_name(&names)?;
    let hangul = table(b"cmap").and_then(|(co, cl)| read_at(f, co, cl.min(4 << 20))).and_then(|c| ttf_parser::cmap::Table::parse(&c).map(|t| t.subtables.into_iter().any(|s| s.glyph_index('가' as u32).is_some()))).unwrap_or(false);
    Some(FontInfo { name, path: path.to_path_buf(), index, hangul })
}

/// The full name (id 4), Korean first, then English, then any.
fn full_name(data: &[u8]) -> Option<String> {
    let t = ttf_parser::name::Table::parse(data)?;
    let mut best: Option<(u8, String)> = None;
    for n in t.names {
        if n.name_id != 4 || !n.is_unicode() {
            continue;
        }
        let Some(s) = n.to_string() else { continue };
        let rank = match n.language_id {
            0x0412 => 0,
            0x0409 => 1,
            _ => 2,
        };
        if best.as_ref().is_none_or(|b| rank < b.0) && !s.trim().is_empty() {
            best = Some((rank, s));
        }
    }
    best.map(|b| b.1)
}

/// A font file's bytes, read once and kept for the program's life.
pub fn bytes(path: &Path) -> Option<&'static [u8]> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    type Cache = Mutex<HashMap<PathBuf, Option<&'static [u8]>>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let mut c = CACHE.get_or_init(Default::default).lock().ok()?;
    *c.entry(path.to_path_buf()).or_insert_with(|| std::fs::read(path).ok().map(|v| &*Box::leak(v.into_boxed_slice())))
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_installed_fonts_with_names() {
        let list = super::scan();
        if cfg!(windows) {
            assert!(list.iter().any(|f| f.hangul && f.name.contains("맑은 고딕")), "{} fonts", list.len());
        }
        assert!(list.iter().all(|f| !f.name.is_empty()));
    }
}
