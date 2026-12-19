//! Project files (.ttv): JSON. Media paths are kept as they were and also
//! relative to the project file, so a folder moved as a whole still opens.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::model::Project;

pub const EXT: &str = "ttv";

#[derive(Serialize, Deserialize)]
struct File {
    program: String,
    version: u32,
    project: Project,
    /// Each media file's path relative to the project file, in `media` order.
    #[serde(default)]
    relative: Vec<Option<String>>,
}

pub fn save(p: &Project, path: &Path) -> Result<(), String> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let relative = p.media.iter().map(|m| relative_to(&m.path, dir)).collect();
    let f = File { program: "뚝딱클립".into(), version: 1, project: p.clone(), relative };
    let json = serde_json::to_string_pretty(&f).map_err(|e| e.to_string())?;
    // Written beside and then moved over, so a failed write leaves the old file.
    let tmp = path.with_extension("ttv.tmp");
    std::fs::write(&tmp, json).map_err(|e| format!("저장하지 못했습니다: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("저장하지 못했습니다: {e}"))
}

pub fn load(path: &Path) -> Result<Project, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("열지 못했습니다: {e}"))?;
    let f: File = serde_json::from_str(&text).map_err(|e| format!("뚝딱클립 프로젝트가 아닙니다: {e}"))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut p = f.project;
    for (i, m) in p.media.iter_mut().enumerate() {
        if !m.path.exists()
            && let Some(Some(rel)) = f.relative.get(i)
        {
            let alt = dir.join(rel);
            if alt.exists() {
                m.path = alt;
            }
        }
    }
    Ok(p)
}

/// `path` relative to `dir`, when they share a drive.
fn relative_to(path: &Path, dir: &Path) -> Option<String> {
    let a: Vec<_> = path.components().collect();
    let b: Vec<_> = dir.components().collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if common == 0 {
        return None;
    }
    let mut r = PathBuf::new();
    for _ in common..b.len() {
        r.push("..");
    }
    for c in &a[common..] {
        r.push(c);
    }
    Some(r.to_string_lossy().replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths() {
        assert_eq!(relative_to(Path::new("D:/a/b/c.mp4"), Path::new("D:/a/p")).as_deref(), Some("../b/c.mp4"));
        assert_eq!(relative_to(Path::new("D:/a/c.mp4"), Path::new("D:/a")).as_deref(), Some("c.mp4"));
    }

    #[test]
    fn saves_and_loads_the_same_project() {
        let dir = std::env::temp_dir().join("ttv-io-test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("t.ttv");
        let mut p = Project::new();
        p.place_generated(super::super::model::Source::Text(Default::default()), "글자", 1.0, 3.0);
        save(&p, &path).unwrap();
        assert_eq!(load(&path).unwrap(), p);
    }
}
