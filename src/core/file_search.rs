//! Everything results live in the file search session. Explicit folder pins are
//! registered separately in the application library.

use std::time::Duration;

pub const PAGE_SIZE: u32 = 50;
pub const MAX_RESULTS: usize = 200;
pub const QUERY_DEBOUNCE: Duration = Duration::from_millis(80);
pub const QUERY_TIMEOUT: Duration = Duration::from_secs(2);
pub const IDLE_SHUTDOWN: Duration = Duration::from_secs(30);

/// The provider selected by settings. `Off` keeps the launcher app-only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Provider {
    #[default]
    Off,
    Everything,
    Arke,
}

impl Provider {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "文件搜索",
            Self::Everything => "Everything",
            Self::Arke => "Arke",
        }
    }
    pub fn index(self) -> i32 {
        match self {
            Self::Off => 0,
            Self::Everything => 1,
            Self::Arke => 2,
        }
    }
    pub fn from_index(index: i32) -> Self {
        match index {
            1 => Self::Everything,
            2 => Self::Arke,
            _ => Self::Off,
        }
    }
}

/// Provider-neutral failure returned by the bounded file-search workers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchError {
    NotConfigured,
    NotRunning,
    NotIndexed,
    Unavailable,
    BadRequest,
    Timeout,
    Incompatible,
    Ipc,
    Protocol,
    Cancelled,
}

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
/// query. File providers only offer name/path/date sorting, so the ladder below
/// restores the expected exact > prefix > suffix > contains order while
/// preserving the provider's order for equally scored rows.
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
    NotConfigured,
    NotRunning,
    NotIndexed,
    Unavailable,
    BadRequest,
    Incompatible,
    Timeout,
    Error,
    Protocol,
    OpenError,
}

impl Status {
    pub fn message(&self, executable_selected: bool) -> &'static str {
        self.message_for(Provider::Everything, executable_selected)
    }
    pub fn message_for(&self, provider: Provider, _executable_selected: bool) -> &'static str {
        match self {
            Self::Disabled | Self::Ready => "",
            Self::Searching => "正在搜索文件…",
            Self::Empty => "没有找到匹配的文件",
            Self::NotConfigured => {
                if provider == Provider::Arke {
                    "未找到 Arke。请在设置 → 搜索与文件中选择 arke.exe 的完整路径。"
                } else {
                    "未找到 Everything。请安装或选择便携版程序。"
                }
            }
            Self::NotRunning => match provider {
                Provider::Arke => "Arke 未运行。请先启动 Arke。",
                _ => "Everything 未运行。可启动已安装的程序，或打开官方网站安装。",
            },
            Self::NotIndexed => match provider {
                Provider::Arke => "Arke 全盘索引尚未就绪；请在 Arke 中开启并等待索引建立后重试。",
                _ => "Everything 索引尚未准备好；请在 Everything 中检查索引设置后重试。",
            },
            Self::Unavailable => "Arke 未运行，或全盘索引尚未就绪；请启动 Arke 后重试。",
            Self::BadRequest => "Arke 无法理解搜索条件，请简化查询后重试。",
            Self::Incompatible => match provider {
                Provider::Arke => "当前 Arke 版本不支持 search API，请升级到 v0.12.0 或更高版本。",
                _ => "未检测到支持 Unicode Query2 IPC 的 Everything 实例。请运行受支持的稳定版。",
            },
            Self::Timeout => match provider {
                Provider::Arke => "Arke 搜索超时，请缩小搜索范围后重试。",
                _ => "Everything 暂时没有响应，请检查程序状态后重试。",
            },
            Self::Error => match provider {
                Provider::Arke => "无法连接 Arke，请检查程序是否正在运行。",
                _ => "无法连接 Everything，请检查程序是否正在运行。",
            },
            Self::Protocol => match provider {
                Provider::Arke => "Arke 返回了不兼容或无效的数据，请更新程序后重试。",
                _ => "Everything 返回了不兼容或无效的数据，请更新程序后重试。",
            },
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
        assert_eq!(config.file_search_provider(), Provider::Off);
    }

    #[test]
    fn legacy_everything_enable_falls_back_until_the_new_provider_is_saved() {
        let mut config = super::super::config::Config::default();
        config.everything.enabled = true;
        assert_eq!(config.file_search_provider(), Provider::Everything);
        config.file_search.provider = "arke".into();
        config.file_search.arke_executable = "C:/Tools/Arke.exe".into();
        config.everything.enabled = false;
        assert_eq!(config.file_search_provider(), Provider::Arke);
        assert!(config.validate().is_ok());
        assert_eq!(Provider::from_index(2), Provider::Arke);
        assert_eq!(Provider::Arke.index(), 2);
    }

    #[test]
    fn invalid_or_hidden_provider_paths_are_rejected() {
        let mut config = super::super::config::Config::default();
        config.file_search.provider = "arke".into();
        config.file_search.arke_executable = "relative/Arke.exe".into();
        assert!(config.validate().is_err());
        config.file_search.arke_executable = "C:/Tools/Arke.txt".into();
        assert!(config.validate().is_err());
    }
}
