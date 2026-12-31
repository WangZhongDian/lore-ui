use gpui_kit::prelude::FluentBuilder;
use gpui_kit::base::StyledExt;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName};
pub mod changes;
pub mod console_view;
pub mod history_view;
pub mod modals;
pub mod sidebar;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::Sizable as _;
use gpui_kit::*;

use modals::drain_toasts;

fn subscribe_input<F>(input: &gpui::Entity<InputState>, cx: &mut Context<LoreApp>, f: F) -> gpui::Subscription
where
    F: 'static + Fn(&mut LoreApp, &gpui_kit::component::input::InputEvent, &mut Context<LoreApp>),
{
    cx.subscribe(input, move |this, _, ev, cx| f(this, ev, cx))
}

use crate::lore::{self, CommandOutput, LoreBackend, ProgressEvent};
use crate::model::{Branch, DeltaFile, HistoryEntry, RepoInfo, RepoStatus};
use crate::store::{AppSettings, PersistedState, SavedRepo, StateStore};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffTarget {
    Working(String),
    CommitFile { revision: String, path: String },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MainTab {
    Changes,
    History,
}

gpui_kit::actions!(lore_desktop, [CloseModal]);

pub struct Palette {
    pub bg: Hsla,
    pub panel: Hsla,
    pub card: Hsla,
    pub sidebar: Hsla,
    pub bg_soft: Hsla,
    pub hover: Hsla,
    pub border: Hsla,
    pub border_subtle: Hsla,
    pub text: Hsla,
    pub text_dim: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub accent_fg: Hsla,
    pub accent_soft: Hsla,
    pub success: Hsla,
    pub success_soft: Hsla,
    pub warning: Hsla,
    pub warning_soft: Hsla,
    pub danger: Hsla,
    pub danger_soft: Hsla,
    pub add_bg: Hsla,
    pub add_fg: Hsla,
    pub del_bg: Hsla,
    pub del_fg: Hsla,
    pub hunk_bg: Hsla,
}

#[allow(dead_code)]
pub fn darken(c: Hsla, amount: f32) -> Hsla {
    let mut c = c;
    c.l = (c.l - amount).max(0.0);
    c
}

impl Palette {
    pub fn from_dark(dark: bool) -> Self {
        if dark {
            Self {
                bg: rgb(0x10131c).into(),
                panel: rgb(0x171b26).into(),
                card: rgb(0x1b202d).into(),
                sidebar: rgb(0x131722).into(),
                bg_soft: rgb(0x1e2433).into(),
                hover: rgb(0x22293b).into(),
                border: rgb(0x2a3145).into(),
                border_subtle: rgb(0x202636).into(),
                text: rgb(0xe8ecf5).into(),
                text_dim: rgb(0xb7c0d4).into(),
                muted: rgb(0x7e89a3).into(),
                accent: rgb(0x6c8cff).into(),
                accent_fg: rgb(0xffffff).into(),
                accent_soft: rgba(0x6c8cff26).into(),
                success: rgb(0x4cd58a).into(),
                success_soft: rgba(0x4cd58a22).into(),
                warning: rgb(0xf2b84b).into(),
                warning_soft: rgba(0xf2b84b22).into(),
                danger: rgb(0xf36c7b).into(),
                danger_soft: rgba(0xf36c7b22).into(),
                add_bg: rgba(0x2ecc7122).into(),
                add_fg: rgb(0x7ce8a3).into(),
                del_bg: rgba(0xf8514926).into(),
                del_fg: rgb(0xff8a91).into(),
                hunk_bg: rgba(0x6c8cff1f).into(),
            }
        } else {
            Self {
                bg: rgb(0xf4f6fa).into(),
                panel: rgb(0xffffff).into(),
                card: rgb(0xffffff).into(),
                sidebar: rgb(0xf8f9fc).into(),
                bg_soft: rgb(0xedf0f7).into(),
                hover: rgb(0xe8edf7).into(),
                border: rgb(0xdde3ee).into(),
                border_subtle: rgb(0xebeff6).into(),
                text: rgb(0x1c2333).into(),
                text_dim: rgb(0x374158).into(),
                muted: rgb(0x6d788f).into(),
                accent: rgb(0x3b62e3).into(),
                accent_fg: rgb(0xffffff).into(),
                accent_soft: rgba(0x3b62e31a).into(),
                success: rgb(0x16985a).into(),
                success_soft: rgba(0x16985a1a).into(),
                warning: rgb(0xb87708).into(),
                warning_soft: rgba(0xf2b84b24).into(),
                danger: rgb(0xd93549).into(),
                danger_soft: rgba(0xd935491a).into(),
                add_bg: rgba(0x1f883d1a).into(),
                add_fg: rgb(0x116932).into(),
                del_bg: rgba(0xcf222e1c).into(),
                del_fg: rgb(0xa40e26).into(),
                hunk_bg: rgba(0x3b62e314).into(),
            }
        }
    }
}

#[allow(dead_code)]
pub struct Inputs {
    pub clone_url: Entity<InputState>,
    pub clone_dest: Entity<InputState>,
    pub clone_name: Entity<InputState>,
    pub add_path: Entity<InputState>,
    pub new_branch: Entity<InputState>,
    pub commit_message: Entity<TextareaState>,
    pub file_search: Entity<InputState>,
    pub lore_binary: Entity<InputState>,
    pub sync_target: Entity<InputState>,
}

pub struct LoreApp {
    pub win_handle: gpui::AnyWindowHandle,
    pub focus_handle: gpui::FocusHandle,
    pub backend: Arc<LoreBackend>,
    pub backend_ok: bool,
    pub store: StateStore,
    pub settings: AppSettings,
    pub repos: Vec<SavedRepo>,
    pub repo_summaries: HashMap<String, String>,
    pub selected_repo: Option<PathBuf>,

    pub status: Option<RepoStatus>,
    pub repo_info: Option<RepoInfo>,
    pub branches: Vec<Branch>,
    pub current_branch_name: Option<String>,
    pub history: Vec<HistoryEntry>,
    pub history_loading: bool,
    pub history_branch_filter: Option<String>,
    pub selected_commit: Option<String>,
    pub commit_files: Vec<DeltaFile>,
    pub commit_detail_loading: bool,

    pub selected_diff_target: Option<DiffTarget>,
    pub diff_patch: String,
    pub diff_loading: bool,
    pub diff_generation: u64,

    pub active_tab: MainTab,
    pub refreshing: bool,
    pub refresh_pending: bool,
    pub refresh_pending_scan: bool,
    pub refresh_generation: u64,
    pub busy: bool,
    pub cancel_flag: Option<Arc<std::sync::atomic::AtomicBool>>,
    pub busy_label: String,
    pub progress_label: String,
    pub progress_ratio: Option<f32>,
    pub logs: Vec<String>,
    pub console_expanded: bool,
    pub hist_scroll_handle: gpui::ScrollHandle,
    pub changes_scroll_handle: gpui::ScrollHandle,
    pub diff_scroll_handle: gpui::ScrollHandle,
    pub commit_files_scroll_handle: gpui::ScrollHandle,
    pub console_scroll_handle: gpui::ScrollHandle,
    #[allow(dead_code)]
    pub sidebar_repo_scroll_handle: gpui::ScrollHandle,
    pub viewport_height: Pixels,
    pub commit_and_push: bool,

    pub show_add_modal: bool,
    pub show_clone_modal: bool,
    pub show_branch_modal: bool,
    pub show_sync_modal: bool,
    pub sync_reset_local: bool,
    pub show_settings_modal: bool,
    pub show_branch_dropdown: bool,
    pub last_focused_modal: Option<String>,
    pub confirm_discard: Option<String>,
    pub confirm_remove_repo: Option<String>,
    pub branch_switch_after: bool,
    pub clone_use_shared_store: bool,
    pub modal_error: String,
    pub folder_picker_open: bool,
    pub pending_toasts: Vec<(String, bool)>,
    pub inputs: Inputs,

    _subscriptions: Vec<Subscription>,
}

impl LoreApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let win_handle = window.window_handle();
        let focus_handle = cx.focus_handle();
        let (store, persisted) = StateStore::load();
        let backend = LoreBackend::new(persisted.settings.lore_binary.clone());

        let clone_url = cx.new(|cx| InputState::new(window, cx).placeholder("lore://jiuji-ubuntu.netbird.selfhosted:41337/Eternal-Night-Garden-Blender"));
        let default_parent = dirs::home_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let clone_dest = cx.new(|cx| InputState::new(window, cx).placeholder("本地父目录，例如 /home/jiuji/project").default_value(default_parent));
        let clone_name = cx.new(|cx| InputState::new(window, cx).placeholder("留空使用仓库默认目录名"));
        let add_path = cx.new(|cx| InputState::new(window, cx).placeholder("/path/to/initialized-lore-repo"));
        let new_branch = cx.new(|cx| InputState::new(window, cx).placeholder("feature/my-feature"));
        let commit_message = cx.new(|cx| {
            let mut s = TextareaState::new(window, cx);
            s = s.placeholder("输入 Commit 提交说明…");
            s.set_auto_grow(2, 4, cx);
            s
        });
        let file_search = cx.new(|cx| InputState::new(window, cx).placeholder("筛选文件…"));
        let lore_binary = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("lore")
                .default_value(persisted.settings.lore_binary.clone())
        });
        let sync_target = cx.new(|cx| InputState::new(window, cx).placeholder("留空同步最新版本，或输入 branch@number / hash"));

        let mut subs = Vec::new();
        subs.push(subscribe_input(&clone_url, cx, |this, ev, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.submit_clone_via_window(cx);
            }
        }));
        subs.push(subscribe_input(&add_path, cx, |this, ev, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.submit_add_repo(cx);
            }
        }));
        subs.push(subscribe_input(&new_branch, cx, |this, ev, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.submit_new_branch(cx);
            }
        }));
        subs.push(subscribe_input(&sync_target, cx, |this, ev, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.submit_sync_modal_via_window(cx);
            }
        }));

        cx.bind_keys([
            KeyBinding::new("escape", CloseModal, None),
            KeyBinding::new("escape", CloseModal, Some("Input")),
        ]);
        let mut app = Self {
            win_handle,
            focus_handle,
            backend,
            backend_ok: true,
            store,
            settings: persisted.settings,
            repos: persisted.repos,
            repo_summaries: HashMap::new(),
            selected_repo: persisted.selected_path.map(PathBuf::from),
            status: None,
            repo_info: None,
            branches: Vec::new(),
            current_branch_name: None,
            history: Vec::new(),
            history_loading: false,
            history_branch_filter: None,
            selected_commit: None,
            commit_files: Vec::new(),
            commit_detail_loading: false,
            selected_diff_target: None,
            diff_patch: String::new(),
            diff_loading: false,
            diff_generation: 0,
            active_tab: MainTab::Changes,
            refreshing: false,
            refresh_pending: false,
            refresh_pending_scan: false,
            refresh_generation: 0,
            busy: false,
            cancel_flag: None,
            busy_label: String::new(),
            progress_label: String::new(),
            progress_ratio: None,
            logs: Vec::new(),
            console_expanded: false,
            hist_scroll_handle: gpui::ScrollHandle::new(),
            changes_scroll_handle: gpui::ScrollHandle::new(),
            diff_scroll_handle: gpui::ScrollHandle::new(),
            commit_files_scroll_handle: gpui::ScrollHandle::new(),
            console_scroll_handle: gpui::ScrollHandle::new(),
            sidebar_repo_scroll_handle: gpui::ScrollHandle::new(),
            viewport_height: px(900.),
            commit_and_push: false,
            show_add_modal: false,
            show_clone_modal: false,
            show_branch_modal: false,
            show_sync_modal: false,
            sync_reset_local: false,
            show_settings_modal: false,
            show_branch_dropdown: false,
            last_focused_modal: None,
            confirm_discard: None,
            confirm_remove_repo: None,
            branch_switch_after: true,
            clone_use_shared_store: true,
            modal_error: String::new(),
            folder_picker_open: false,
            pending_toasts: Vec::new(),
            inputs: Inputs {
                clone_url,
                clone_dest,
                clone_name,
                add_path,
                new_branch,
                commit_message,
                file_search,
                lore_binary,
                sync_target,
            },
            _subscriptions: subs,
        };

        // Ensure first open auto-selects a valid saved repository.
        if app.selected_repo.is_none() {
            if let Some(first) = app.repos.first() {
                app.selected_repo = Some(PathBuf::from(&first.path));
            }
        }

        Theme::change(
            if app.settings.dark_theme { ThemeMode::Dark } else { ThemeMode::Light },
            None,
            cx,
        );

        app.push_log(format!("Lore Desktop 已启动，CLI: {}", app.settings.lore_binary));
        app.check_cli_version(cx);
        app.refresh_status(cx, true);
        app.schedule_auto_refresh(cx);
        app
    }

    pub fn rebuild_backend(&mut self) {
        self.backend = LoreBackend::new(self.settings.lore_binary.clone());
        self.check_cli_version_inner();
    }

    pub fn check_cli_version(&mut self, cx: &mut Context<Self>) {
        self.check_cli_version_inner();
        cx.notify();
    }

    fn check_cli_version_inner(&mut self) {
        let mut ver_cmd = std::process::Command::new(&self.settings.lore_binary);
        ver_cmd.env("LORE_LOG_FILE", "0").arg("-V");
        let out = lore::configure_child_command(&mut ver_cmd).output();
        match out {
            Ok(o) if o.status.success() => {
                self.backend_ok = true;
                let ver = String::from_utf8_lossy(&o.stdout).trim().to_string();
                self.push_log(format!("已连接 {ver}"));
            }
            _ => {
                self.backend_ok = false;
                self.push_log(format!("✘ 找不到 lore CLI（{}），请在设置中指定路径", self.settings.lore_binary));
            }
        }
    }

    pub fn bottom_panel_height(&self) -> Pixels {
        px(if self.console_expanded { 34. + 190. } else { 34. })
    }

    pub fn content_area_height(&self) -> Pixels {
        self.viewport_height - px(40.0 + 28.0) - self.bottom_panel_height()
    }

    pub fn selected_repo_path(&self) -> Option<PathBuf> {
        self.selected_repo.clone().filter(|p| p.exists())
    }

    pub fn persist(&self) {
        let state = PersistedState {
            repos: self.repos.clone(),
            settings: self.settings.clone(),
            selected_path: self.selected_repo.as_ref().map(|p| p.to_string_lossy().to_string()),
        };
        let _ = self.store.save(&state);
    }

    pub fn push_log(&mut self, line: impl Into<String>) {
        let line = line.into();
        self.logs.push(line);
        if self.logs.len() > 1500 {
            let drain = self.logs.len() - 1200;
            self.logs.drain(0..drain);
        }
    }

    pub fn add_or_select_repo(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let path_str = path.to_string_lossy().to_string();
        let exists = self.repos.iter().any(|r| r.path == path_str);
        if !exists {
            let name = path
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| path_str.clone());
            self.repos.insert(
                0,
                SavedRepo {
                    path: path_str.clone(),
                    name,
                    remote_url: String::new(),
                },
            );
        }
        self.select_repo(path, cx);
        self.persist();
    }

    pub fn select_repo_by_index(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(r) = self.repos.get(idx) {
            let p = PathBuf::from(&r.path);
            self.select_repo(p, cx);
        }
    }

    pub fn select_repo(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let changed = self.selected_repo.as_ref() != Some(&path);
        self.selected_repo = Some(path.clone());
        self.persist();
        if changed {
            self.status = None;
            self.repo_info = None;
            self.branches.clear();
            self.history.clear();
            self.selected_commit = None;
            self.commit_files.clear();
            self.selected_diff_target = None;
            self.diff_patch.clear();
            self.current_branch_name = None;
            self.show_branch_dropdown = false;
        }
        self.refresh_status(cx, true);
        self.refresh_history(cx);
    }

    pub fn confirm_remove_saved_repo(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.confirm_remove_repo.take() else { return };
        self.repos.retain(|r| r.path != path);
        if self.selected_repo.as_ref().map(|p| p.to_string_lossy().to_string()) == Some(path.clone()) {
            self.selected_repo = self.repos.first().map(|r| PathBuf::from(&r.path));
            self.status = None;
            self.history.clear();
            self.branches.clear();
            self.repo_info = None;
            self.diff_patch.clear();
            self.selected_diff_target = None;
            if self.selected_repo.is_some() {
                self.refresh_status(cx, true);
                self.refresh_history(cx);
            }
        }
        self.persist();
        self.close_all_modals(cx);
    }

    // -----------------------------------------------------------------------
    // Generic background command runner
    // -----------------------------------------------------------------------

    pub fn spawn_background<F, G>(
        &mut self,
        label: impl Into<String> + Clone,
        show_busy: bool,
        work: F,
        on_done: G,
        cx: &mut Context<Self>,
    ) where
        F: 'static + Send + FnOnce(Arc<LoreBackend>, std::sync::mpsc::Sender<ProgressEvent>) -> CommandOutput,
        G: 'static + FnOnce(&mut LoreApp, CommandOutput, &mut Context<Self>),
    {
        if show_busy {
            self.busy = true;
            let label: String = label.into();
        self.busy_label = label.clone();
            self.progress_label = String::new();
            self.progress_ratio = None;
        }
        let backend = self.backend.clone();
        let (tx, rx) = std::sync::mpsc::channel::<BgMsg>();

        std::thread::spawn(move || {
            let (ptx, prx) = std::sync::mpsc::channel::<ProgressEvent>();
            let tx_for_logs = tx.clone();
            let relay = std::thread::spawn(move || {
                while let Ok(ev) = prx.recv() {
                    match ev {
                        ProgressEvent::Log(line) => {
                            let _ = tx_for_logs.send(BgMsg::Log(line));
                        }
                        ProgressEvent::Progress { label, ratio } => {
                            let _ = tx_for_logs.send(BgMsg::Progress { label, ratio });
                        }
                        ProgressEvent::FileDone(f) => {
                            let _ = tx_for_logs.send(BgMsg::Log(format!("  处理: {f}")));
                        }
                    }
                }
            });
            let out = work(backend, ptx.clone());
            drop(ptx);
            let _ = relay.join();
            let _ = tx.send(BgMsg::Done(Box::new(out)));

        });

        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            loop {
                executor.timer(Duration::from_millis(60)).await;
                let mut done: Option<Box<CommandOutput>> = None;
                while let Ok(msg) = rx.try_recv() {
                    match msg {
                        BgMsg::Log(line) => {
                            let _ = this.update(cx, |app, cx| {
                                app.push_log(line);
                                cx.notify();
                            });
                        }
                        BgMsg::Progress { label, ratio } => {
                            let _ = this.update(cx, |app, cx| {
                                app.progress_label = label;
                                app.progress_ratio = ratio;
                                cx.notify();
                            });
                        }
                        BgMsg::Done(out) => {
                            done = Some(out);
                            break;
                        }
                    }
                }
                if let Some(out) = done {
                    let _ = this.update(cx, |app, cx| {
                        app.busy = false;
                        app.cancel_flag = None;
                        if let Ok(mut g) = app.backend.active_cancel.lock() {
                            *g = None;
                        }
                        app.busy_label.clear();
                        app.progress_label.clear();
                        app.progress_ratio = None;
                        on_done(app, *out, cx);
                        cx.notify();
                    });
                    break;
                }
            }
        })
        .detach();
    }

    /// Run a command on the selected repository (or explicit `repo`), with auto status refresh on completion.
    pub fn run_repo_op<F>(
        &mut self,
        label: &str,
        repo: PathBuf,
        offline: bool,
        build_args: F,
        success_msg: &'static str,
        refresh_after: bool,
        window_hint: Option<String>,
        cx: &mut Context<Self>,
    ) where
        F: 'static + Send + FnOnce() -> Vec<String>,
    {
        let repo_for_cmd = repo.clone();
        let args = build_args();
        self.push_log(format!("$ lore (in {}) {}", repo.display(), args.join(" ")));
        self.spawn_background(
            label,
            true,
            move |backend, ptx| {
                backend.run(Some(&repo_for_cmd), Some(&repo_for_cmd), offline, &args, None, Some(&ptx))
            },
            move |app, out, cx| {
                app.push_log(format!("退出码: {}", out.exit_code));
                let msg = out.summary(success_msg);
                if out.success {
                    app.push_log(format!("✔ {msg}"));
                    app.push_toast(msg, true);
                } else {
                    app.push_log(format!("✘ {msg}"));
                    app.push_toast(msg, false);
                    app.console_expanded = true;
                }
                if let Some(w) = window_hint {
                    app.push_log(w);
                }
                if refresh_after {
                    app.refresh_status(cx, true);
                    app.refresh_history(cx);
                }
                cx.notify();
            },
            cx,
        );
    }

    // -----------------------------------------------------------------------
    // Status, History, Diff loading
    // -----------------------------------------------------------------------

    pub fn refresh_status(&mut self, cx: &mut Context<Self>, scan: bool) {
        let Some(path) = self.selected_repo_path() else { return };
        if self.refreshing {
            self.refresh_pending = true;
            self.refresh_pending_scan |= scan;
            return;
        }
        self.refresh_pending = false;
        self.refresh_pending_scan = false;
        self.refresh_generation += 1;
        let cur_gen = self.refresh_generation;
        self.refreshing = true;
        let path_clone = path.clone();
        cx.spawn(async move |this, cx| {
            let backend_holder = this.update(cx, |app, _| app.backend.clone()).ok();
            let Some(backend) = backend_holder else { return };
            let b_status = backend.clone();
            let out = cx
                .background_executor()
                .spawn({
                    let path = path_clone.clone();
                    async move { lore::query_repo_status(&b_status, &path, scan) }
                })
                .await;

            let b_info = backend.clone();
            let p_info = path_clone.clone();
            let need_meta = this.update(cx, |app, _| app.repo_info.is_none() || app.branches.is_empty()).unwrap_or(true);
            let (info_res, branches) = if need_meta {
                cx.background_executor()
                    .spawn(async move {
                        let info = if need_meta {
                            Some(lore::query_repo_info(&b_info, &p_info))
                        } else {
                            None
                        };
                        let branches = lore::query_branches(&b_info, &p_info, false);
                        (info, branches)
                    })
                    .await
            } else {
                (None, Vec::new())
            };

            let mut rerun_refresh = false;
            let _ = this.update(cx, |app, cx| {
                app.refreshing = false;
                if app.refresh_pending {
                    rerun_refresh = true;
                    app.refresh_pending = false;
                }
                if cur_gen != app.refresh_generation {
                    return;
                }
                if let Some(st) = lore::parse_status_output(&out) {
                    let summary = format!(
                        "{} · {}",
                        st.branch_name,
                        if st.staged.len() + st.unstaged.len() == 0 {
                            "干净".to_string()
                        } else {
                            format!("{} 项变更", st.staged.len() + st.unstaged.len())
                        }
                    );
                    app.repo_summaries.insert(path_clone.to_string_lossy().to_string(), summary);
                    app.current_branch_name = Some(st.branch_name.clone());
                    app.status = Some(st);
                } else if !out.success {
                    let msg = out.summary("状态读取失败");
                    if !msg.contains("No remote") {
                        app.push_log(format!("status: {msg}"));
                    }
                }
                if let Some((info, url)) = info_res {
                    if let Some(r) = app.repos.iter_mut().find(|r| PathBuf::from(&r.path) == path_clone) {
                        r.name = info.name.clone();
                        r.remote_url = url;
                    }
                    app.repo_info = Some(info);
                    app.persist();
                }
                if !branches.is_empty() {
                    app.branches = branches;
                }
                cx.notify();
                if rerun_refresh {
                    app.refresh_status(cx, true);
                }
            });
        })
        .detach();
    }

        pub fn schedule_auto_refresh(&self, cx: &mut Context<Self>) {
        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            loop {
                executor.timer(Duration::from_secs(8)).await;
                let should = this
                    .update(cx, |app, _| app.settings.auto_refresh && !app.busy && !app.refreshing)
                    .unwrap_or(false);
                if should {
                    let _ = this.update(cx, |app, cx| app.refresh_status(cx, true));
                }
            }
        })
        .detach();
    }

    pub fn refresh_history(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.selected_repo_path() else { return };
        self.history_loading = true;
        let branch = self.history_branch_filter.clone();
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let b2 = backend.clone();
            let p2 = path.clone();
            let br2 = branch.clone();
            let history = cx
                .background_executor()
                .spawn(async move { lore::query_history(&b2, &p2, br2.as_deref(), 80, false) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.history_loading = false;
                app.history = history;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn load_working_diff(&mut self, rel_path: String, cx: &mut Context<Self>) {
        let Some(repo) = self.selected_repo_path() else { return };
        self.diff_generation += 1;
        let cur_gen = self.diff_generation;
        self.diff_loading = true;
        self.diff_patch.clear();
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let patch = cx
                .background_executor()
                .spawn({
                    let rel_path = rel_path.clone();
                    async move { lore::query_working_diff(&backend, &repo, &rel_path) }
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                if cur_gen == app.diff_generation {
                    app.diff_loading = false;
                    app.diff_patch = patch;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn select_commit(&mut self, revision: String, cx: &mut Context<Self>) {
        let Some(repo) = self.selected_repo_path() else { return };
        self.selected_commit = Some(revision.clone());
        self.commit_detail_loading = true;
        self.commit_files.clear();
        self.selected_diff_target = None;
        self.diff_patch.clear();
        let backend = self.backend.clone();
        let parent = self
            .history
            .iter()
            .find(|h| h.revision == revision)
            .and_then(|h| h.parents.first().cloned());
        cx.spawn(async move |this, cx| {
            let p_parent = parent.clone();
            let rev_c = revision.clone();
            let (info, deltas, patches) = cx
                .background_executor()
                .spawn({
                    let b = backend.clone();
                    let repo = repo.clone();
                    async move {
                        let (info, deltas, patches, _) =
                            lore::query_revision_details(&b, &repo, &rev_c, p_parent.as_deref());
                        (info, deltas, patches)
                    }
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.commit_detail_loading = false;
                if info.is_some() && info.as_ref().map(|i| i.message.is_empty()).unwrap_or(false) {
                    // keep history entry message
                }
                app.commit_files = deltas;
                // Auto-load first text patch or show combined summary.
                if let Some((path, _)) = patches.first() {
                    app.selected_diff_target = Some(DiffTarget::CommitFile {
                        revision: revision.clone(),
                        path: path.clone(),
                    });
                    app.load_commit_file_diff_with(repo, revision.clone(), path.clone(), Some(patches.clone()), cx);
                } else if !app.commit_files.is_empty() {
                    let first = app.commit_files[0].path.clone();
                    app.load_commit_file_diff(revision.clone(), first, cx);
                } else {
                    app.diff_patch = info
                        .as_ref()
                        .map(|i| format!("Revision #{}  {}\n{}\n", i.number, i.revision, i.message))
                        .unwrap_or_else(|| "暂无该提交的详细 Diff 信息。".into());
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn load_commit_file_diff(&mut self, revision: String, rel_path: String, cx: &mut Context<Self>) {
        let Some(repo) = self.selected_repo_path() else { return };
        let parent = self
            .history
            .iter()
            .find(|h| h.revision == revision)
            .and_then(|h| h.parents.first().cloned());
        self.selected_diff_target = Some(DiffTarget::CommitFile {
            revision: revision.clone(),
            path: rel_path.clone(),
        });
        self.diff_loading = true;
        self.diff_patch.clear();
        self.diff_generation += 1;
        let cur_gen = self.diff_generation;
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let rel_path_bg = rel_path.clone();
            let patch = cx
                .background_executor()
                .spawn(async move {
                    // For root commit (no parent), show the file's added content preview or info delta.
                    if let Some(p) = parent.as_deref().filter(|p| p.chars().any(|c| c != '0')) {
                        let (_, patches) =
                            lore::query_revision_diff(&backend, &repo, Some(p), Some(&revision), Some(&rel_path_bg));
                        patches
                            .into_iter()
                            .map(|(_, text)| text)
                            .collect::<Vec<_>>()
                            .join("\n")
                    } else {
                        // Root commit: diff against an empty tree is unsupported by lore; read local or remote file via diff source root?
                        lore::query_working_diff(&backend, &repo, &rel_path_bg)
                    }
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                if cur_gen == app.diff_generation {
                    app.diff_loading = false;
                    app.diff_patch = if patch.trim().is_empty() {
                        format!("文件: {rel_path}\n（该文件为首个版本新增，或没有文本补丁内容）")
                    } else {
                        patch
                    };
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn load_commit_file_diff_with(
        &mut self,
        repo: PathBuf,
        revision: String,
        rel_path: String,
        cached: Option<Vec<(String, String)>>,
        cx: &mut Context<Self>,
    ) {
        self.diff_loading = true;
        self.diff_generation += 1;
        let cur_gen = self.diff_generation;
        let backend = self.backend.clone();
        let parent = self
            .history
            .iter()
            .find(|h| h.revision == revision)
            .and_then(|h| h.parents.first().cloned());
        let rel_path_for_msg = rel_path.clone();
        cx.spawn(async move |this, cx| {
            let rel_path_bg = rel_path.clone();
            let patch = cx
                .background_executor()
                .spawn(async move {
                    if let Some(c) = cached {
                        let hit: String = c
                            .into_iter()
                            .filter(|(p, _)| p == &rel_path_bg)
                            .map(|(_, text)| text)
                            .collect::<Vec<_>>()
                            .join("\n");
                        if !hit.trim().is_empty() {
                            return hit;
                        }
                    }
                    if let Some(p) = parent.as_deref().filter(|p| p.chars().any(|c| c != '0')) {
                        let (_, patches) =
                            lore::query_revision_diff(&backend, &repo, Some(p), Some(&revision), Some(&rel_path_bg));
                        patches.into_iter().map(|(_, t)| t).collect::<Vec<_>>().join("\n")
                    } else {
                        String::new()
                    }
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                if cur_gen == app.diff_generation {
                    app.diff_loading = false;
                    app.diff_patch = if patch.trim().is_empty() {
                        format!("文件: {rel_path_for_msg}\n（首个版本新增的二进制/大文件或无可显示文本差异）")
                    } else {
                        patch
                    };
                }
                cx.notify();
            });
        })
        .detach();
    }

    // -----------------------------------------------------------------------
    // VCS Actions
    // -----------------------------------------------------------------------

    pub fn stage_paths(&mut self, paths: Vec<String>, scan: bool, _window: &mut Window, cx: &mut Context<Self>) {
        if paths.is_empty() || self.busy {
            return;
        }
        let Some(repo) = self.selected_repo_path() else { return };
        let mut args = vec!["stage".to_string()];
        if scan {
            args.push("--scan".to_string());
        }
        args.push("--".to_string());
        args.extend(paths);
        let label = if scan { "全部暂存" } else { "暂存文件" };
        self.run_repo_op(label, repo, true, move || args, "暂存完成", true, None, cx);
    }

    pub fn stage_all(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(repo) = self.selected_repo_path() else { return };
        let args = vec!["stage".to_string(), "--scan".to_string(), ".".to_string()];
        self.push_log("$ lore stage --scan .");
        self.run_repo_op("全部暂存", repo, true, move || args, "已暂存所有更改", true, None, cx);
    }

    pub fn unstage_paths(&mut self, paths: Vec<String>, _window: &mut Window, cx: &mut Context<Self>) {
        if paths.is_empty() || self.busy {
            return;
        }
        let Some(repo) = self.selected_repo_path() else { return };
        let mut args = vec!["unstage".to_string(), "--".to_string()];
        args.extend(paths);
        self.run_repo_op("取消暂存", repo, true, move || args, "已取消暂存", true, None, cx);
    }

    pub fn do_commit(&mut self, and_push: bool, _window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let message = self
            .inputs
            .commit_message
            .read(cx)
            .value()
            .trim()
            .to_string();
        if message.is_empty() {
            self.push_toast("请输入 Commit 提交说明".into(), false);
            cx.notify();
            return;
        }
        if self.status.as_ref().map(|s| s.staged.is_empty()).unwrap_or(true) {
            self.push_toast("没有已暂存的更改可提交".into(), false);
            cx.notify();
            return;
        }
        let Some(repo) = self.selected_repo_path() else { return };


        let args = vec!["commit".to_string(), message.clone()];
        self.push_log(format!("$ lore commit \"{message}\""));
        let repo_c = repo.clone();
        self.spawn_background(
            "正在提交 (Commit)",
            true,
            move |backend, ptx| backend.run(Some(&repo_c), Some(&repo_c), false, &args, None, Some(&ptx)),
            move |app, out, cx| {
                if !out.success {
                    let msg = out.summary("提交失败");
                    app.push_log(format!("✘ Commit 失败: {msg}"));
                    app.push_toast(msg, false);
                    app.console_expanded = true;
                    app.refresh_status(cx, true);
                    cx.notify();
                    return;
                }
                let rev_num = out
                    .events
                    .iter()
                    .find(|e| e.tag_name == "revisionCommitRevision")
                    .and_then(|e| e.data.get("revisionNumber").and_then(serde_json::Value::as_u64))
                    .unwrap_or(0);
                app.push_log(format!("✔ Commit 成功 (#{rev_num})"));
                let msg_ent = app.inputs.commit_message.clone();
                let wh = app.win_handle;
                let _ = cx.update_window(wh, |_view, window, cx| {
                    msg_ent.update(cx, |state, cx| state.set_value("", window, cx));
                });
                app.push_toast(format!("提交成功 (#{rev_num})"), true);
                app.refresh_status(cx, true);
                app.refresh_history(cx);
                if and_push || app.commit_and_push {
                    // Chain push on next foreground cycle once commit finishes.
                    app.do_push_inner(repo.clone(), cx);
                }
                cx.notify();
            },
            cx,
        );
    }

    pub fn do_push(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(repo) = self.selected_repo_path() else { return };
        self.do_push_inner(repo, cx);
    }

    fn do_push_inner(&mut self, repo: PathBuf, cx: &mut Context<Self>) {
        let args = vec!["push".to_string()];
        self.push_log(format!("$ lore (in {}) push", repo.display()));
        let repo_c = repo.clone();
        self.spawn_background(
            "正在推送 (Push)",
            true,
            move |backend, ptx| backend.run(Some(&repo_c), Some(&repo_c), false, &args, None, Some(&ptx)),
            move |app, out, cx| {
                if out.success {
                    app.push_log("✔ Push 成功");
                    app.push_toast("Push 成功".into(), true);
                } else {
                    let msg = out.summary("Push 失败");
                    app.push_log(format!("✘ Push 失败: {msg}"));
                    app.push_toast(msg, false);
                    app.console_expanded = true;
                }
                app.refresh_status(cx, true);
                app.refresh_history(cx);
                cx.notify();
            },
            cx,
        );
    }

    pub fn do_sync(&mut self, revision: Option<String>, reset: bool, _window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(repo) = self.selected_repo_path() else { return };
        let mut args = vec!["sync".to_string()];
        if let Some(r) = revision.filter(|r| !r.trim().is_empty()) {
            args.push(r.trim().to_string());
        }
        if reset {
            args.push("--reset".to_string());
        }
        let args_log = args.clone();
        self.push_log(format!("$ lore {}", args_log.join(" ")));
        let repo_c = repo.clone();
        self.spawn_background(
            "正在同步 (Sync)",
            true,
            move |backend, ptx| backend.run(Some(&repo_c), Some(&repo_c), false, &args, None, Some(&ptx)),
            move |app, out, cx| {
                if out.success {
                    app.push_log("✔ Sync 完成");
                    app.push_toast("Sync 同步完成".into(), true);
                } else {
                    let msg = out.summary("Sync 失败");
                    app.push_log(format!("✘ Sync 失败: {msg}"));
                    app.push_toast(msg, false);
                    app.console_expanded = true;
                }
                app.refresh_status(cx, true);
                app.refresh_history(cx);
                cx.notify();
            },
            cx,
        );
    }

    pub fn switch_branch(&mut self, branch: &str, _reset: bool, _window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || branch.is_empty() {
            return;
        }
        let Some(repo) = self.selected_repo_path() else { return };
        let b = branch.to_string();
        let b_log = b.clone();
        self.show_branch_dropdown = false;
        let args = vec!["branch".to_string(), "switch".to_string(), b];
        self.push_log(format!("$ lore branch switch {b_log}"));
        let repo_c = repo.clone();
        self.spawn_background(
            format!("切换到分支 {b_log}"),
            true,
            move |backend, ptx| backend.run(Some(&repo_c), Some(&repo_c), false, &args, None, Some(&ptx)),
            move |app, out, cx| {
                if out.success {
                    app.push_log(format!("✔ 已切换到分支 {b_log}"));
                    app.push_toast(format!("已切换到分支 {b_log}"), true);
                    app.status = None;
                    app.repo_info = None;
                    app.branches.clear();
                    app.history_branch_filter = None;
                } else {
                    let msg = out.summary("切换分支失败");
                    app.push_log(format!("✘ 切换分支失败: {msg}"));
                    app.push_toast(msg, false);
                }
                app.refresh_status(cx, true);
                app.refresh_history(cx);
                cx.notify();
            },
            cx,
        );
    }

    pub fn run_branch_create_and_switch(
        &mut self,
        repo: PathBuf,
        name: &str,
        switch_after: bool,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        let bname = name.to_string();
        let args = vec!["branch".to_string(), "create".to_string(), bname.clone()];
        self.push_log(format!("$ lore branch create {bname}"));
        let repo_c = repo.clone();
        self.spawn_background(
            format!("创建分支 {bname}"),
            true,
            move |backend, ptx| backend.run(Some(&repo_c), Some(&repo_c), true, &args, None, Some(&ptx)),
            move |app, out, cx| {
                if out.success {
                    app.push_log(format!("✔ 已创建分支 {bname}"));
                    if switch_after {
                        let switch_args = vec!["branch".to_string(), "switch".to_string(), bname.clone()];
                        let repo2 = repo.clone();
                        app.spawn_background(
                            format!("切换到分支 {bname}"),
                            true,
                            {
                                let bname_bg = bname.clone();
                                move |backend, ptx| {
                                    let sargs = vec!["branch".to_string(), "switch".to_string(), bname_bg];
                                    backend.run(Some(&repo2), Some(&repo2), false, &sargs, None, Some(&ptx))
                                }
                            },
                            move |app, out2, cx| {
                                if out2.success {
                                    app.push_log(format!("✔ 已切换到 {bname}"));
                                    app.status = None;
                                    app.repo_info = None;
                                    app.branches.clear();
                                } else {
                                    app.push_log(format!("提示: 分支已创建但切换未完成：{}", out2.summary("无法切换")));
                                    app.push_toast(
                                        format!("分支已创建（切换未完成：{}）", out2.summary("存在暂存状态")),
                                        false,
                                    );
                                }
                                app.refresh_status(cx, true);
                                app.refresh_history(cx);
                                let _ = switch_args;
                                cx.notify();
                            },
                            cx,
                        );
                    }
                } else {
                    let msg = out.summary("创建分支失败");
                    app.push_log(format!("✘ {msg}"));
                    app.push_toast(msg, false);
                }
                app.refresh_status(cx, true);
                app.refresh_history(cx);
                cx.notify();
            },
            cx,
        );
    }

    pub fn confirm_discard_changes(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.confirm_discard.take() else { return };
        let Some(repo) = self.selected_repo_path() else { return };
        let paths: Vec<String> = if target == "__ALL__" {
            self.status
                .as_ref()
                .map(|s| {
                    s.unstaged
                        .iter()
                        .filter(|f| f.action != "add")
                        .map(|f| f.path.clone())
                        .collect()
                })
                .unwrap_or_default()
        } else {
            if target == "__STAGED_ONLY_PATH__" {
                return;
            }
            vec![target]
        };
        if paths.is_empty() {
            self.push_toast("没有可放弃的已跟踪修改（未跟踪的新文件不会被删除）".into(), false);
            self.close_all_modals(cx);
            return;
        }
        self.close_all_modals(cx);
        let repo_c = repo.clone();
        self.push_log(format!("$ lore reset {}", paths.join(" ")));
        self.spawn_background(
            "放弃本地修改",
            true,
            move |backend, _| {
                let mut args = vec!["reset".to_string()];
                args.extend(paths.clone());
                backend.run(Some(&repo_c), Some(&repo_c), true, &args, None, None)
            },
            move |app, out, cx| {
                if out.success {
                    app.push_log("✔ 已恢复所选文件");
                    app.push_toast("已恢复本地修改".into(), true);
                } else {
                    app.push_log(format!("✘ reset 失败: {}", out.summary("")));
                    app.push_toast(out.summary("放弃修改失败"), false);
                }
                app.diff_patch.clear();
                app.selected_diff_target = None;
                app.refresh_status(cx, true);
                cx.notify();
            },
            cx,
        );
    }
}

enum BgMsg {
    Log(String),
    Progress { label: String, ratio: Option<f32> },
    Done(Box<CommandOutput>),
}


impl Render for LoreApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        drain_toasts(window, self, cx);
        let p = Palette::from_dark(cx.theme().mode.is_dark());
        let has_repo = self.selected_repo_path().is_some();

        let tab_bar = div()
            .h(px(40.))
            .px_4()
            .bg(p.panel)
            .border_b_1()
            .border_color(p.border)
            .flex()
            .items_center()
            .gap_1()
            .child(tab_button("tab-changes", "更改", self.active_tab == MainTab::Changes, self.status.as_ref().map(|s| s.staged.len() + s.unstaged.len()).unwrap_or(0), &p, cx.listener(|this, _, _, cx| {
                this.active_tab = MainTab::Changes;
                cx.notify();
            })))
            .child(tab_button("tab-history", "历史记录", self.active_tab == MainTab::History, 0, &p, cx.listener(|this, _, _, cx| {
                this.active_tab = MainTab::History;
                this.refresh_history(cx);
                cx.notify();
            })))
            .child(div().flex_1())
            .when(has_repo, |d| {
                d.child(
                    Button::new("top-new-branch-inline")
                        .ghost()
                        .xsmall()
                        .icon(lucide_inline("git-branch-plus", p.text_dim, 14.))
                        .label("新建分支")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_new_branch_modal(cx);
                        })),
                )
                .child(
                    Button::new("top-sync-to-rev")
                        .ghost()
                        .xsmall()
                        .icon(IconName::ArrowDown)
                        .label("同步指定版本…")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.prompt_sync_target(window, cx);
                        })),
                )
            });

        let content: AnyElement = match self.active_tab {
            MainTab::Changes => {
                if has_repo {
                    self.render_changes_view(cx)
                } else {
                    self.render_empty_workspace("添加本地 Lore 仓库目录，或 Clone 远程仓库开始管理。", &p, cx).into_any_element()
                }
            }
            MainTab::History => self.render_history_view(cx),
        };

        let viewport = window.viewport_size();
        self.viewport_height = viewport.height;
        let bottom_panel_h = if self.console_expanded { 34. + 191. } else { 34. };
        let content_height = viewport.height - px(40. + 28.) - px(bottom_panel_h);
        let mut root = div()
            .relative()
            .w(viewport.width)
            .h(viewport.height)
            .max_w(viewport.width)
            .max_h(viewport.height)
            .overflow_hidden()
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &CloseModal, _, cx| {
                this.close_all_modals(cx);
            }))
            .bg(p.bg)
            .font_family(".SystemUIFont")
            .text_color(p.text)
            .flex()
            .child(self.render_sidebar(cx))
            .child(
                div()
                    .w(viewport.width - px(252.))
                    .h(viewport.height)
                    .flex_shrink_0()
                    .flex_col()
                    .overflow_hidden()
                    .child(tab_bar.h(px(40.)).w_full().flex_shrink_0())
                    .child(
                        div()
                            .w(viewport.width - px(252.))
                            .h(content_height)
                            .flex_shrink_0()
                            .overflow_hidden()
                            .flex_col()
                            .child(content),
                    )
                    .child(self.render_bottom_panel(cx).flex_shrink_0())
                    .child(self.render_status_bar(cx).flex_shrink_0()),
            );

        self.ensure_modal_focus_deferred(window, cx);
        if let Some(overlay) = self.render_modal_overlay(cx) {
            root = root.child(overlay);
        }

        // Click outside branch dropdown closes it.
        if self.show_branch_dropdown {
            root = root.child(
                div()
                    .id("dropdown-dismiss-layer")
                    .absolute()
                    .inset_0()
                    .top(px(40.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_branch_dropdown = false;
                        cx.notify();
                    })),
            );
        }

        root
    }
}

fn tab_button<F>(
    id: &str,
    label: &str,
    active: bool,
    count: usize,
    p: &Palette,
    on_click: F,
) -> AnyElement
where
    F: Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
{
    div()
        .id(SharedString::from(id.to_string()))
        .h_full()
        .px_3()
        .flex()
        .items_center()
        .gap_2()
        .cursor_pointer()
        .border_b_2()
        .border_color(if active { p.accent } else { gpui::transparent_black() })
        .text_sm()
        .font_medium()
        .text_color(if active { p.accent } else { p.muted })
        .on_click(on_click)
        .child(label.to_string())
        .when(count > 0, |d| {
            d.child(
                div()
                    .px_1p5()
                    .py(px(1.))
                    .rounded_full()
                    .bg(if active { p.accent_soft } else { p.bg_soft })
                    .text_xs()
                    .child(count.to_string()),
            )
        })
        .into_any_element()
}

fn lucide_inline(name: &str, color: Hsla, size_px: f32) -> Icon {
    Icon::default()
        .path(format!("icons/{name}.svg"))
        .text_color(color)
        .size(px(size_px))
}

impl LoreApp {
    pub fn ensure_modal_focus_deferred(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let active_modal = if self.show_clone_modal { Some("clone") }
            else if self.show_add_modal { Some("add") }
            else if self.show_branch_modal { Some("branch") }
            else if self.show_sync_modal { Some("sync") }
            else if self.show_settings_modal { Some("settings") }
            else { None };
        if active_modal != self.last_focused_modal.as_deref() {
            self.last_focused_modal = active_modal.map(str::to_string);
            if active_modal == Some("branch") {
                self.inputs.new_branch.update(cx, |state, cx| state.set_value("", window, cx));
            }
            if let Some(kind) = active_modal {
                let target = match kind {
                    "clone" => self.inputs.clone_url.read(cx).focus_handle(cx).clone(),
                    "add" => self.inputs.add_path.read(cx).focus_handle(cx).clone(),
                    "branch" => self.inputs.new_branch.read(cx).focus_handle(cx).clone(),
                    "sync" => self.inputs.sync_target.read(cx).focus_handle(cx).clone(),
                    _ => self.inputs.lore_binary.read(cx).focus_handle(cx).clone(),
                };
                let wh = self.win_handle;
                cx.defer(move |cx| {
                    let _ = cx.update_window(wh, |_v, w, _cx| {
                        w.focus(&target, _cx);
                    });
                });
            }
        }
    }

    pub fn submit_clone_via_window(&mut self, cx: &mut Context<Self>) {
        if self.busy || !self.show_clone_modal { return; }
        let wh = self.win_handle;
        cx.defer(move |cx| {
            let _ = cx.update_window(wh, |view, window, app| {
                if let Ok(entity) = view.downcast::<LoreApp>() {
                    let _ = entity.update(app, |this, cx| this.submit_clone(window, cx));
                }
            });
        });
    }

    pub fn submit_sync_modal_via_window(&mut self, cx: &mut Context<Self>) {
        if !self.show_sync_modal { return; }
        let wh = self.win_handle;
        cx.defer(move |cx| {
            let _ = cx.update_window(wh, |view, window, app| {
                if let Ok(entity) = view.downcast::<LoreApp>() {
                    let _ = entity.update(app, |this, cx| {
                        let val = this.inputs.sync_target.read(cx).value().trim().to_string();
                        let target = if val.is_empty() { None } else { Some(val) };
                        let reset = this.sync_reset_local;
                        this.close_all_modals(cx);
                        this.do_sync(target, reset, window, cx);
                    });
                }
            });
        });
    }

    pub fn open_new_branch_modal(&mut self, cx: &mut Context<Self>) {
        self.modal_error.clear();
        self.show_branch_modal = true;
        cx.notify();
    }

    pub fn open_sync_modal(&mut self, cx: &mut Context<Self>) {
        self.modal_error.clear();
        self.show_sync_modal = true;
        self.show_branch_dropdown = false;
        cx.notify();
    }

    pub fn cancel_busy_task(&mut self, cx: &mut Context<Self>) {
        if let Some(flag) = &self.cancel_flag {
            flag.store(true, std::sync::atomic::Ordering::Relaxed);
            self.push_log("已请求取消当前操作…");
            self.push_toast("正在取消当前任务…".into(), true);
        }
        cx.notify();
    }

    fn prompt_sync_target(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.open_sync_modal(cx);
    }
}

