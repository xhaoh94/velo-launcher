//! Everything results live in the file search session. Explicit folder pins are
//! registered separately in the application library.

use std::time::Duration;

pub const PAGE_SIZE: u32 = 50;
pub const MAX_RESULTS: usize = 200;
pub const QUERY_DEBOUNCE: Duration = Duration::from_millis(80);
pub const QUERY_TIMEOUT: Duration = Duration::from_secs(2);
pub const IDLE_SHUTDOWN: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileHit {
    pub path: String,
    pub is_folder: bool,
}

impl FileHit {
    pub fn name(&self) -> &str {
        self.path
            .trim_end_matches(['\\', '/'])
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(&self.path)
    }

    pub fn parent(&self) -> &str {
        self.path.rfind(['\\', '/']).map_or("", |separator| {
            if separator == 2 && self.path.as_bytes().get(1) == Some(&b':') {
                &self.path[..separator + 1]
            } else {
                &self.path[..separator]
            }
        })
    }

    pub fn extension(&self) -> &str {
        if self.is_folder {
            return "文件夹";
        }
        self.name()
            .rsplit_once('.')
            .map_or("文件", |(_, extension)| extension)
    }
}

/// Orders a bounded candidate set by how directly each result matches the
/// query. Everything itself only offers name/path/date sorting, so the ladder
/// below restores the expected exact > prefix > suffix > contains order while
/// preserving Everything's order for equally scored rows.
pub fn rank_hits(query: &str, hits: &mut [FileHit]) {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return;
    }
    hits.sort_by_key(|hit| std::cmp::Reverse(score(hit, &query)));
}

fn score(hit: &FileHit, query: &str) -> i64 {
    let name = hit.name().to_lowercase();
    if name == query {
        return 1_000_000;
    }
    let chars = name.chars().count() as i64;
    if !query.contains('.')
        && name
            .rsplit_once('.')
            .map_or(name.as_str(), |(stem, _)| stem)
            == query
    {
        return 950_000 - chars;
    }
    if name.starts_with(query) {
        return 900_000 - chars;
    }
    if name.ends_with(query) {
        return 850_000 - chars;
    }
    if let Some(position) = name.find(query) {
        return 700_000 - position as i64 * 1_000 - chars;
    }
    let path = hit.path.to_lowercase();
    if let Some(position) = path.find(query) {
        return 100_000 - position as i64 - chars;
    }
    0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Disabled,
    Ready,
    Searching,
    Empty,
    NotRunning,
    NotIndexed,
    Incompatible,
    Timeout,
    Error,
    Protocol,
    OpenError,
}

impl Status {
    pub fn message(&self, _executable_selected: bool) -> &'static str {
        match self {
            Self::Disabled | Self::Ready => "",
            Self::Searching => "正在搜索文件…",
            Self::Empty => "没有找到匹配的文件",
            Self::NotRunning => "Everything 未运行。可启动已安装的程序，或打开官方网站安装。",
            Self::NotIndexed => "Everything 索引尚未准备好；请在 Everything 中检查索引设置后重试。",
            Self::Incompatible => {
                "未检测到支持 Unicode Query2 IPC 的 Everything 实例。请运行受支持的稳定版。"
            }
            Self::Timeout => "Everything 暂时没有响应，请检查程序状态后重试。",
            Self::Error => "无法连接 Everything，请检查程序是否正在运行。",
            Self::Protocol => "Everything 返回了不兼容或无效的数据，请更新程序后重试。",
            Self::OpenError => "Windows 无法打开该文件或文件夹；它可能已被移动或删除。",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::JsonDocument;

    #[test]
    fn file_rows_keep_the_complete_unicode_path_and_derive_display_fields() {
        let file = FileHit {
            path: r"C:\数据\项目\报告.pdf".into(),
            is_folder: false,
        };
        assert_eq!(file.name(), "报告.pdf");
        assert_eq!(file.parent(), r"C:\数据\项目");
        assert_eq!(file.extension(), "pdf");
        let folder = FileHit {
            path: r"C:\数据\项目".into(),
            is_folder: true,
        };
        assert_eq!(folder.extension(), "文件夹");
        assert!(Status::Timeout.message(false).contains("没有响应"));
    }

    #[test]
    fn exact_prefix_suffix_and_contains_hits_rank_in_that_order() {
        let mut hits = vec![
            FileHit {
                path: "C:/work/call_function_019da_UIMgr.cs".into(),
                is_folder: false,
            },
            FileHit {
                path: "C:/work/FIRST_UIMgr.cs".into(),
                is_folder: false,
            },
            FileHit {
                path: "C:/work/UIMgr.cs.meta".into(),
                is_folder: false,
            },
            FileHit {
                path: "C:/work/UIMgr.cs".into(),
                is_folder: false,
            },
        ];
        rank_hits("uimgr.cs", &mut hits);
        assert_eq!(hits[0].name(), "UIMgr.cs");
        assert_eq!(hits[1].name(), "UIMgr.cs.meta");
        assert_eq!(hits[2].name(), "FIRST_UIMgr.cs");
        assert_eq!(hits[3].name(), "call_function_019da_UIMgr.cs");
    }

    #[test]
    fn extensionless_exact_stem_outranks_prefix_and_contains() {
        let mut hits = vec![
            FileHit {
                path: "C:/work/UIMgrBlur.cs".into(),
                is_folder: false,
            },
            FileHit {
                path: "C:/work/UIMgr.cs".into(),
                is_folder: false,
            },
        ];
        rank_hits("uimgr", &mut hits);
        assert_eq!(hits[0].name(), "UIMgr.cs");
        assert_eq!(hits[1].name(), "UIMgrBlur.cs");
    }

    #[test]
    fn default_everything_settings_remain_disabled_for_existing_configurations() {
        let config = super::super::config::Config::decode(
            br#"{"version":1,"hotkey":"Alt+Space","future_setting":{"preserved":true}}"#,
        )
        .expect("legacy config remains readable");
        assert!(!config.everything.enabled);
        assert!(config.everything.executable.is_empty());
        assert_eq!(config.unknown["future_setting"]["preserved"], true);
        assert!(config.validate().is_ok());
    }
}
