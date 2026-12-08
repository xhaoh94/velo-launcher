//! UI adapter for optional, session-only file search. Disk and IPC work stays
//! on the bounded runtime workers; this controller only owns visible file state.
use crate::business::{owner, request_management};
use crate::platform::windows::interaction;
use crate::{AppWindow, FileEntry};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use velo_slint::core::config::Config;
use velo_slint::core::file_search::{self, FileHit, Provider, SearchError, Status as FileStatus};
use velo_slint::core::library;
use velo_slint::core::service::{Event, Manage, Runtime};
pub struct Controller {
    app: slint::Weak<AppWindow>,
    runtime: Rc<RefCell<Runtime>>,
    file_generation: Cell<u64>,
    file_visible: Cell<usize>,
    file_paths: RefCell<Vec<FileHit>>,
    file_status: Cell<FileStatus>,
    everything_enabled: Cell<bool>,
    provider: Cell<Provider>,
    file_restore_count: Cell<usize>,
    file_last_query: RefCell<String>,
}
impl Controller {
    pub fn connect(app: &AppWindow, runtime: Rc<RefCell<Runtime>>) -> Rc<Self> {
        let controller = Rc::new(Self {
            app: app.as_weak(),
            runtime,
            file_generation: Cell::new(0),
            file_visible: Cell::new(0),
            file_paths: RefCell::new(Vec::new()),
            file_status: Cell::new(FileStatus::Disabled),
            everything_enabled: Cell::new(false),
            provider: Cell::new(Provider::Off),
            file_restore_count: Cell::new(file_search::PAGE_SIZE as usize),
            file_last_query: RefCell::default(),
        });
        let weak = Rc::downgrade(&controller);
        app.on_file_load_more(move || {
            if let Some(controller) = weak.upgrade()
                && let Some(app) = controller.app.upgrade()
            {
                controller.load_more(&app);
            }
        });
        let weak = Rc::downgrade(&controller);
        app.on_file_chosen(move |id, locate| {
            if let Some(controller) = weak.upgrade() {
                controller.open(&id, locate);
            }
        });
        let weak = Rc::downgrade(&controller);
        app.on_file_context_menu(move |path| {
            if let Some(controller) = weak.upgrade() {
                controller.file_menu(&path);
            }
        });
        let weak = Rc::downgrade(&controller);
        app.on_file_menu_completed(move |path, action| {
            if let Some(controller) = weak.upgrade()
                && let Some(app) = controller.app.upgrade()
            {
                app.set_native_dialog_active(false);
                match action {
                    interaction::FILE_OPEN => controller.open(&path, false),
                    interaction::FILE_LOCATE => controller.open(&path, true),
                    interaction::FILE_COPY_PATH => {
                        app.set_selection_notice("已复制完整路径".into());
                    }
                    interaction::FILE_PIN_FOLDER | interaction::FILE_UNPIN_FOLDER
                        if controller.includes_files(&app)
                            && controller
                                .file_paths
                                .borrow()
                                .iter()
                                .any(|hit| hit.is_folder && hit.path == path.as_str()) =>
                    {
                        request_management(
                            &app,
                            &controller.runtime.borrow(),
                            Manage::SetFolderPinned(
                                path.as_str().into(),
                                action == interaction::FILE_PIN_FOLDER,
                            ),
                        );
                    }
                    -1 => app.set_selection_notice("无法打开菜单或复制路径，请重试。".into()),
                    _ => {}
                }
                app.invoke_native_interaction_finished();
            }
        });
        let weak = Rc::downgrade(&controller);
        app.on_file_start_requested(move || {
            if let Some(controller) = weak.upgrade() {
                controller.start_provider();
            }
        });
        let weak = Rc::downgrade(&controller);
        app.on_file_install_requested(move || {
            if let Some(controller) = weak.upgrade() {
                controller.open_provider_site();
            }
        });
        let weak = Rc::downgrade(&controller);
        app.on_file_browse_requested(move || {
            if let Some(controller) = weak.upgrade() {
                controller.browse_executable();
            }
        });
        let weak = Rc::downgrade(&controller);
        app.on_file_browse_completed(move |path, error| {
            if let Some(controller) = weak.upgrade()
                && let Some(app) = controller.app.upgrade()
            {
                app.set_native_dialog_active(false);
                if !path.is_empty() {
                    let mut draft = app.get_settings_draft();
                    if Provider::from_index(draft.file_search_provider) == Provider::Arke {
                        draft.arke_executable = path;
                    } else {
                        draft.everything_executable = path;
                    }
                    app.set_settings_draft(draft);
                }
                if !error.is_empty() {
                    app.set_settings_notice(error);
                }
                app.invoke_native_interaction_finished();
            }
        });
        let weak = Rc::downgrade(&controller);
        app.on_file_presentation_changed(move |presented| {
            if let Some(controller) = weak.upgrade()
                && let Some(app) = controller.app.upgrade()
                && controller.includes_files(&app)
            {
                if presented {
                    controller.activate(&app);
                } else {
                    controller.remember_file_view();
                    controller.suspend_file_search(&app);
                }
            }
        });

        controller
    }
    pub fn configure(&self, config: &Config) {
        let provider = config.file_search_provider();
        let enabled = provider != Provider::Off;
        let was_enabled = self.everything_enabled.replace(enabled);
        let provider_changed = self.provider.replace(provider) != provider;
        self.runtime.borrow_mut().configure_file_search(
            provider,
            config.everything.executable.clone(),
            config.file_search.arke_executable.clone(),
        );
        if let Some(app) = self.app.upgrade() {
            app.set_everything_enabled(enabled);
            app.set_file_search_provider(provider.index());
            app.set_everything_executable(config.everything.executable.as_str().into());
            app.set_arke_executable(config.file_search.arke_executable.as_str().into());
            if provider_changed {
                self.suspend_file_search(&app);
                app.set_file_status("".into());
            }
            if enabled && !was_enabled && app.get_search_filter() != 0 {
                app.set_search_filter(0);
            }
            if !enabled {
                self.suspend_file_search(&app);
                app.set_file_status("".into());
                if app.get_search_filter() != 1 {
                    app.set_search_filter(1);
                }
            }
        }
    }
    pub fn input(&self, query: &str) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if self.includes_files(&app) {
            self.queue_file_search(query.to_owned());
        }
    }
    pub fn activate(&self, app: &AppWindow) {
        let query = app.get_input_text().to_string();
        if query.is_empty() {
            self.suspend_file_search(app);
            app.set_file_status("".into());
        } else {
            self.queue_file_search(query);
        }
    }
    pub fn deactivate(&self, app: &AppWindow) {
        self.remember_file_view();
        self.suspend_file_search(app);
        app.set_file_status("".into());
    }
    fn remember_file_view(&self) {
        self.file_restore_count
            .set(self.file_visible.get().max(file_search::PAGE_SIZE as usize));
    }
    pub fn contains(&self, id: &str) -> bool {
        self.file_paths
            .borrow()
            .iter()
            .take(self.file_visible.get())
            .any(|hit| hit.path == id)
    }
    pub fn ids(&self) -> Vec<String> {
        self.file_paths
            .borrow()
            .iter()
            .take(self.file_visible.get())
            .map(|hit| hit.path.clone())
            .collect()
    }
    fn includes_files(&self, app: &AppWindow) -> bool {
        self.everything_enabled.get() && app.get_search_filter() != 1
    }

    fn suspend_file_search(&self, app: &AppWindow) {
        self.file_generation
            .set(self.file_generation.get().wrapping_add(1));
        self.runtime.borrow().cancel_file_search();
        self.file_visible.set(0);
        self.file_paths.borrow_mut().clear();
        app.set_file_items(ModelRc::default());
        app.set_file_total(0);
        app.set_file_loading(false);
        app.set_file_retryable(false);
    }
    pub fn receive(&self, event: Event) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        match event {
            Event::FileSearch {
                generation,
                query,
                offset,
                result,
            } => {
                if generation != self.file_generation.get()
                    || !self.includes_files(&app)
                    || !app.get_presented()
                    || !app.get_file_active()
                    || query != app.get_input_text().as_str()
                {
                    return;
                }
                match result {
                    Ok((hits, total)) => {
                        if offset != 0 {
                            return;
                        }
                        let mut paths = self.file_paths.borrow_mut();
                        paths.clear();
                        paths.extend(hits.into_iter().take(file_search::MAX_RESULTS));
                        let visible = self
                            .file_restore_count
                            .get()
                            .min(paths.len())
                            .max((file_search::PAGE_SIZE as usize).min(paths.len()));
                        self.file_visible.set(visible);
                        let status = if paths.is_empty() {
                            FileStatus::Empty
                        } else {
                            FileStatus::Ready
                        };
                        self.file_status.set(status);
                        app.set_file_status(status.message(false).into());
                        app.set_file_loading(false);
                        app.set_file_retryable(false);
                        self.update_file_rows(&app, &paths[..visible], total);
                    }
                    Err(error) => {
                        self.file_paths.borrow_mut().clear();
                        self.file_visible.set(0);
                        let status = match error {
                            SearchError::NotConfigured => FileStatus::NotConfigured,
                            SearchError::NotRunning => FileStatus::NotRunning,
                            SearchError::NotIndexed => FileStatus::NotIndexed,
                            SearchError::Unavailable => FileStatus::Unavailable,
                            SearchError::BadRequest => FileStatus::BadRequest,
                            SearchError::Incompatible => FileStatus::Incompatible,
                            SearchError::Timeout => FileStatus::Timeout,
                            SearchError::Protocol => FileStatus::Protocol,
                            SearchError::Ipc | SearchError::Cancelled => FileStatus::Error,
                        };
                        self.file_status.set(status);
                        app.set_file_loading(false);
                        app.set_file_retryable(true);
                        let provider = self.provider.get();
                        let executable_selected = if provider == Provider::Arke {
                            !app.get_arke_executable().is_empty()
                        } else {
                            !app.get_everything_executable().is_empty()
                        };
                        app.set_file_status(
                            status.message_for(provider, executable_selected).into(),
                        );
                        self.update_file_rows(&app, &[], 0);
                    }
                }
            }
            Event::FileOpened {
                generation,
                locate,
                result,
            } => {
                app.set_native_dialog_active(false);
                if generation != self.file_generation.get() {
                    return;
                }
                match result {
                    Ok(()) => {
                        app.invoke_clear_input();
                        app.set_file_items(ModelRc::default());
                        app.set_file_total(0);
                        app.set_file_status("".into());
                        app.set_search_filter(if app.get_everything_enabled() { 0 } else { 1 });
                        app.invoke_launch_started(true);
                        app.invoke_launch_finished(true);
                    }
                    Err(error) => {
                        app.set_file_status(
                            if locate {
                                "Windows 无法在资源管理器中显示该文件；它可能已被移动或删除。"
                            } else {
                                match error {
                                    velo_slint::platform::windows::launch::Failure::MissingTarget
                                    | velo_slint::platform::windows::launch::Failure::Unavailable => {
                                        "文件已移动或删除，请重试搜索。"
                                    }
                                    velo_slint::platform::windows::launch::Failure::Cancelled => {
                                        "已取消打开文件。"
                                    }
                                    velo_slint::platform::windows::launch::Failure::Shell => {
                                        "Windows 无法打开该文件，请检查权限或默认文件关联。"
                                    }
                                }
                            }
                            .into(),
                        );
                        app.set_selection_notice(app.get_file_status());
                        app.invoke_focus_input();
                    }
                }
            }
            Event::FileUtility { kind, success } => {
                let provider = if kind.ends_with("_arke") {
                    Provider::Arke
                } else {
                    Provider::Everything
                };
                if kind.starts_with("start") {
                    app.set_file_status(
                        if success {
                            format!("{} 已启动，请重试搜索。", provider.label())
                        } else {
                            format!("未找到 {}。请检查程序路径。", provider.label())
                        }
                        .into(),
                    );
                } else if !success {
                    app.set_file_status(
                        format!(
                            "无法打开浏览器，请访问 {}。",
                            if provider == Provider::Arke {
                                "github.com/Koimsurai/Arke/releases"
                            } else {
                                "www.voidtools.com/downloads"
                            }
                        )
                        .into(),
                    );
                }
            }

            _ => {}
        }
    }
    fn queue_file_search(&self, query: String) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if !self.includes_files(&app) {
            return;
        }
        let query_changed = *self.file_last_query.borrow() != query;
        if query_changed {
            self.file_restore_count.set(file_search::PAGE_SIZE as usize);
            *self.file_last_query.borrow_mut() = query.clone();
        }
        if !app.get_presented() || app.get_appearance_open() || app.get_import_open() {
            return;
        }
        if query.is_empty() {
            self.suspend_file_search(&app);
            app.set_file_status("".into());
            return;
        }
        self.file_generation
            .set(self.file_generation.get().wrapping_add(1));
        self.file_paths.borrow_mut().clear();
        self.file_visible.set(0);
        app.set_file_items(ModelRc::default());
        app.set_file_total(0);
        let selected = app.get_selected_id();
        if query_changed && !app.get_result_items().iter().any(|row| row.id == selected) {
            app.set_selected_id("".into());
        }
        self.file_status.set(FileStatus::Searching);
        app.set_file_loading(true);
        app.set_file_retryable(false);
        app.set_file_status("正在搜索文件…".into());
        app.invoke_layout_changed();
        app.invoke_icon_viewport_changed();
        if !self
            .runtime
            .borrow_mut()
            .file_search(query, self.file_generation.get(), 0)
        {
            self.file_status.set(FileStatus::Error);
            app.set_file_loading(false);
            app.set_file_retryable(true);
            app.set_file_status(
                format!(
                    "无法启动 {} 查询，请稍后重试。",
                    self.provider.get().label()
                )
                .into(),
            );
        }
    }

    fn load_more(&self, app: &AppWindow) {
        if !self.includes_files(app) || app.get_file_loading() {
            return;
        }
        let paths = self.file_paths.borrow();
        let visible = self
            .file_visible
            .get()
            .saturating_add(file_search::PAGE_SIZE as usize)
            .min(paths.len());
        if visible == self.file_visible.get() {
            return;
        }
        self.file_visible.set(visible);
        self.update_file_rows(app, &paths[..visible], app.get_file_total() as usize);
    }

    fn update_file_rows(&self, app: &AppWindow, paths: &[FileHit], total: usize) {
        let rows = paths
            .iter()
            .map(|hit| {
                let name = hit.name();
                FileEntry {
                    path: hit.path.as_str().into(),
                    name: name.into(),
                    directory: hit.parent().into(),
                    kind: hit.extension().to_uppercase().into(),
                    folder: hit.is_folder,
                }
            })
            .collect::<Vec<_>>();
        app.set_file_items(Rc::new(VecModel::from(rows)).into());
        app.set_file_total(total.min(i32::MAX as usize) as i32);
        let selected = app.get_selected_id();
        let app_selected = app.get_search_filter() != 2
            && app.get_result_items().iter().any(|row| row.id == selected);
        let file_selected = paths.iter().any(|hit| hit.path == selected.as_str());
        if !paths.is_empty() && !app_selected && !file_selected {
            app.set_selected_id(paths[0].path.as_str().into());
        }
        if paths.len() == file_search::MAX_RESULTS && total > file_search::MAX_RESULTS {
            app.set_selection_notice("已显示前 200 项，请缩小搜索范围。".into());
        } else {
            app.set_selection_notice("".into());
        }
        app.invoke_layout_changed();
        if let Some(index) = paths
            .iter()
            .position(|hit| hit.path == app.get_selected_id().as_str())
        {
            let offset = if app.get_search_filter() != 2 {
                app.get_result_items().row_count() as i32
            } else {
                0
            };
            app.invoke_ensure_selection_visible(offset + index as i32);
        }
    }

    pub fn open(&self, path: &str, locate: bool) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if !app.get_presented()
            || app.get_native_dialog_active()
            || !self.includes_files(&app)
            || !self.file_paths.borrow().iter().any(|hit| hit.path == path)
        {
            return;
        }
        let Some(owner) = owner(&app) else {
            app.set_file_status("Windows 窗口尚未就绪，请重试。".into());
            return;
        };
        app.set_native_dialog_active(true);
        app.invoke_suspend_input();
        if !self
            .runtime
            .borrow()
            .open_file(path.into(), self.file_generation.get(), locate, owner)
        {
            app.set_native_dialog_active(false);
            app.invoke_focus_input();
            app.set_file_status("其他操作正在进行，请稍后重试。".into());
        }
    }

    fn file_menu(self: &Rc<Self>, path: &str) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if !app.get_presented() || app.get_native_dialog_active() || app.get_management_busy() {
            return;
        }
        if !self.includes_files(&app) {
            return;
        }
        let Some(is_folder) = self
            .file_paths
            .borrow()
            .iter()
            .find(|hit| hit.path == path)
            .map(|hit| hit.is_folder)
        else {
            return;
        };
        let folder_pinned = if is_folder {
            library::folder_id(Path::new(path))
                .ok()
                .map(|id| self.runtime.borrow().is_pinned(&id))
        } else {
            None
        };
        let Some(owner) = owner(&app) else {
            return;
        };
        app.set_native_dialog_active(true);
        app.invoke_suspend_input();
        let weak = app.as_weak();
        let path = path.to_owned();
        if std::thread::Builder::new()
            .name("velo-file-menu".into())
            .spawn(move || {
                let action = interaction::file_menu(owner, &path, folder_pinned);
                let _ = weak.upgrade_in_event_loop(move |app| {
                    app.invoke_file_menu_completed(path.into(), action)
                });
            })
            .is_err()
        {
            app.set_native_dialog_active(false);
            app.set_file_status("无法打开文件菜单，请重试。".into());
            app.invoke_native_interaction_finished();
        }
    }

    fn browse_executable(&self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if !app.get_presented() || app.get_native_dialog_active() || !app.get_appearance_open() {
            return;
        }
        let Some(owner) = owner(&app) else {
            return;
        };
        app.set_native_dialog_active(true);
        app.invoke_suspend_input();
        let weak = app.as_weak();
        if std::thread::Builder::new()
            .name("velo-file-search-picker".into())
            .spawn(move || {
                let result = interaction::run(owner, interaction::BROWSE_EXECUTABLE);
                let path = result
                    .paths
                    .first()
                    .map_or(String::new(), |path| path.to_string_lossy().into_owned());
                let _ = weak.upgrade_in_event_loop(move |app| {
                    app.invoke_file_browse_completed(path.into(), result.error.into());
                });
            })
            .is_err()
        {
            app.set_native_dialog_active(false);
            app.set_settings_notice("无法打开文件选择器，请输入完整程序路径。".into());
            app.invoke_native_interaction_finished();
        }
    }

    fn start_provider(&self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let provider = self.provider.get();
        let executable = if provider == Provider::Arke {
            app.get_arke_executable().to_string()
        } else {
            app.get_everything_executable().to_string()
        };
        if self
            .runtime
            .borrow()
            .file_utility(true, executable, provider)
        {
            app.set_file_status(format!("正在启动 {}…", provider.label()).into());
        } else {
            app.set_file_status("其他操作正在进行，请稍后重试。".into());
        }
    }
    fn open_provider_site(&self) {
        if !self
            .runtime
            .borrow()
            .file_utility(false, String::new(), self.provider.get())
            && let Some(app) = self.app.upgrade()
        {
            app.set_file_status("其他操作正在进行，请稍后重试。".into());
        }
    }
}
