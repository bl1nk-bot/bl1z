//! ภาพรวมของ vault สำหรับแดชบอร์ด

use crate::notes;
use crate::DocumentStore;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// จำนวนวันของกราฟความเคลื่อนไหว
pub const DAYS: usize = 14;
const TOP: usize = 6;

/// งานที่ยังไม่เสร็จหนึ่งรายการ
#[derive(Debug, Clone, PartialEq)]
pub struct OpenTask {
    /// ไฟล์ของงาน
    pub path: PathBuf,
    /// บรรทัดในเนื้อหา (ไม่นับ frontmatter) เริ่มที่ 1
    pub line: usize,
    /// ข้อความงาน
    pub text: String,
}

/// ตัวเลขและรายการของแดชบอร์ด
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Overview {
    /// จำนวนโน้ต
    pub notes: usize,
    /// (วันที่ `YYYY-MM-DD`, จำนวนโน้ตที่แก้ล่าสุดวันนั้น) เก่าไปใหม่
    pub activity: Vec<(String, usize)>,
    /// งานที่ค้าง (ตัวอย่างจากโน้ตที่แก้ล่าสุดก่อน)
    pub tasks: Vec<OpenTask>,
    /// จำนวนงานค้างทั้งหมด
    pub open_tasks: usize,
    /// จำนวนงานที่เสร็จแล้ว
    pub done_tasks: usize,
    /// โน้ตที่แก้ล่าสุด
    pub recent: Vec<PathBuf>,
    /// แท็กที่ใช้มากสุด
    pub tags: Vec<(String, usize)>,
    /// ไฟล์ตาราง (`.base`, `.csv`, `.tsv`)
    pub tables: Vec<PathBuf>,
    /// ลิงก์ที่หาปลายทางไม่เจอ
    pub unresolved: usize,
    /// โน้ตที่อ่านไม่ได้ (ไม่ถูกนับในตัวเลขอื่นนอกจาก `notes`)
    pub unreadable: usize,
}

impl Overview {
    /// จำนวนโน้ตที่แก้ใน 7 วันล่าสุด
    ///
    /// # Arguments
    ///
    /// ไม่มี
    ///
    /// # Returns
    ///
    /// ผลรวมของ 7 ช่องท้ายของ `activity`
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(bl1z_core::overview::Overview::default().edited_this_week(), 0);
    /// ```
    pub fn edited_this_week(&self) -> usize {
        self.activity.iter().rev().take(7).map(|(_, n)| n).sum()
    }
}

/// ปลายทางของลิงก์ในโน้ต
///
/// # Arguments
///
/// * `store` - vault
/// * `files` - โน้ตทั้งหมด
/// * `source` - โน้ตที่ลิงก์อยู่
/// * `target` - ข้อความเป้าหมายของลิงก์
///
/// # Returns
///
/// `None` = ลิงก์ภายนอก; `Some(None)` = หาปลายทางไม่เจอ
///
/// # Examples
///
/// ```
/// let store = bl1z_core::DocumentStore::new(".");
/// let found = bl1z_core::overview::link_target(&store, &[], "a.md".as_ref(), "https://x.y");
/// assert_eq!(found, None);
/// ```
pub fn link_target(
    store: &DocumentStore,
    files: &[PathBuf],
    source: &Path,
    target: &str,
) -> Option<Option<PathBuf>> {
    let name = target.split('#').next().unwrap_or_default();
    if name.contains("://") || name.starts_with("mailto:") {
        return None;
    }
    if name.is_empty() {
        return Some(Some(source.to_path_buf()));
    }
    if let Some(found) = notes::resolve(files, name).first() {
        return Some(Some((*found).clone()));
    }
    // ไฟล์แนบที่ไม่ใช่โน้ต (รูป ฯลฯ) อ้างด้วย path
    let path = PathBuf::from(name);
    Some(store.has_file(&path).then_some(path))
}

fn tables(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(root.join(dir))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let path = dir.join(entry.file_name());
        if kind.is_dir() {
            tables(root, &path, out);
        } else if kind.is_file()
            && path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "base" | "csv" | "tsv"))
        {
            out.push(path);
        }
    }
}

/// `DAYS` วันล่าสุด เก่าไปใหม่
fn last_days() -> Vec<String> {
    let mut date = jiff::ZonedDateTime::now().date();
    let mut days = vec![date.to_string()];
    while days.len() < DAYS {
        let Ok(previous) = date.yesterday() else {
            break;
        };
        date = previous;
        days.push(date.to_string());
    }
    days.reverse();
    days
}

fn day_of(time: std::time::SystemTime) -> Option<String> {
    let ms = time.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
    let stamp = jiff::Timestamp::from_millisecond(i64::try_from(ms).ok()?).ok()?;
    Some(
        stamp
            .to_zoned_datetime(jiff::tz::TimeZone::system())
            .date()
            .to_string(),
    )
}

/// อ่านทั้ง vault แล้วสรุป
///
/// shortcut: อ่านทุกโน้ตทุกครั้ง ต้องมี index เมื่อ vault ใหญ่จนรอนาน
///
/// # Arguments
///
/// * `root` - โฟลเดอร์ vault
///
/// # Returns
///
/// ภาพรวม หรือข้อความ error เมื่ออ่านรายการไฟล์ไม่ได้
///
/// # Examples
///
/// ```
/// let dir = tempfile::tempdir().unwrap();
/// std::fs::write(dir.path().join("a.md"), "- [ ] x #t [[b]]").unwrap();
/// let found = bl1z_core::overview::collect(dir.path()).unwrap();
/// assert_eq!((found.notes, found.open_tasks, found.unresolved), (1, 1, 1));
/// assert_eq!(found.tags, [("t".to_owned(), 1)]);
/// ```
pub fn collect(root: &Path) -> Result<Overview, String> {
    let store = DocumentStore::new(root);
    let files = store.markdown_files().map_err(|e| e.to_string())?;
    let mut overview = Overview {
        notes: files.len(),
        activity: last_days().into_iter().map(|day| (day, 0)).collect(),
        ..Overview::default()
    };
    let mut newest: Vec<_> = files
        .iter()
        .map(|path| {
            let modified = store.fingerprint(path).and_then(|f| f.modified);
            (modified, path.clone())
        })
        .collect();
    newest.sort_by(|a, b| b.cmp(a));
    let mut tags: BTreeMap<String, usize> = BTreeMap::new();
    for (modified, path) in &newest {
        if let Some(day) = modified.and_then(day_of) {
            if let Some((_, count)) = overview.activity.iter_mut().find(|(d, _)| *d == day) {
                *count += 1;
            }
        }
        let Ok(document) = store.read(path) else {
            overview.unreadable += 1;
            continue;
        };
        for task in notes::tasks(&document.body) {
            if task.is_done() {
                overview.done_tasks += 1;
            } else if task.status == ' ' {
                overview.open_tasks += 1;
                if overview.tasks.len() < TOP {
                    overview.tasks.push(OpenTask {
                        path: path.clone(),
                        line: task.line,
                        text: task.text,
                    });
                }
            }
        }
        for tag in notes::tags(&document.body, &document.frontmatter) {
            *tags.entry(tag).or_default() += 1;
        }
        overview.unresolved += document
            .links
            .iter()
            .filter(|l| link_target(&store, &files, path, &l.target) == Some(None))
            .count();
    }
    overview.recent = newest.into_iter().take(TOP).map(|(_, p)| p).collect();
    overview.tags = tags.into_iter().collect();
    overview
        .tags
        .sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    overview.tags.truncate(TOP);
    tables(root, Path::new(""), &mut overview.tables);
    overview.tables.sort();
    Ok(overview)
}
