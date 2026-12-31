use gpui_kit::prelude::FluentBuilder;
use gpui_kit::base::StyledExt;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName};
use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::component::{Sizable as _, WindowExt as _};
use gpui_kit::*;

use super::{LoreApp, Palette};

impl LoreApp {
    pub fn render_modal_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.show_clone_modal {
            return Some(self.render_clone_modal(cx));
        }
        if self.show_add_modal {
            return Some(self.render_add_modal(cx));
        }
        if self.show_branch_modal {
            return Some(self.render_branch_modal(cx));
        }
        if self.show_sync_modal {
            return Some(self.render_sync_modal(cx));
        }
        if self.confirm_discard.is_some() {
            return Some(self.render_discard_confirm(cx));
        }
        if self.confirm_remove_repo.is_some() {
            return Some(self.render_remove_repo_confirm(cx));
        }
        if self.show_settings_modal {
            return Some(self.render_settings_modal(cx));
        }
        None
    }

    fn modal_shell(
        &self,
        title: impl Into<SharedString>,
        subtitle: impl Into<SharedString>,
        body: AnyElement,
        footer: AnyElement,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement
    {
        let p = Palette::from_dark(cx.theme().mode.is_dark());
        let close_btn = Button::new("modal-close")
            .ghost()
            .xsmall()
            .icon(IconName::Close)
            .on_click(cx.listener(|this, _, _, cx| this.close_all_modals(cx)));

        div()
            .id("modal-overlay")
            .absolute()
            .inset_0()
            .bg(rgba(0x00000099))
            .flex()
            .items_center()
            .justify_center()
            .occlude()
            .on_click(cx.listener(|this, _, _, cx| {
                this.close_all_modals(cx);
            }))
            .child(
                div()
                    .id("modal-card")
                    .w(px(width))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border)
                    .rounded(px(12.))
                    .shadow_lg()
                    .overflow_hidden()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .px_5()
                            .pt_4()
                            .pb_3()
                            .flex()
                            .items_start()
                            .justify_between()
                            .border_b_1()
                            .border_color(p.border_subtle)
                            .child(
                                div()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_semibold()
                                            .text_color(p.text)
                                            .child(title.into()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.muted)
                                            .child(subtitle.into()),
                                    ),
                            )
                            .child(close_btn),
                    )
                    .child(
                        div()
                            .id("modal-body")
                            .max_h(px(560.))
                            .overflow_y_scroll()
                            .p_5()
                            .child(body),
                    )
                    .child(
                        div()
                            .px_5()
                            .py_3()
                            .border_t_1()
                            .border_color(p.border_subtle)
                            .bg(p.sidebar)
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(footer),
                    ),
            )
            .into_any_element()
    }

    fn render_clone_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let url_input = Input::new(&self.inputs.clone_url);
        let path_input = Input::new(&self.inputs.clone_dest);
        let name_input = Input::new(&self.inputs.clone_name);
        let busy = self.busy;
        let progress_label = self.progress_label.clone();
        let progress_ratio = self.progress_ratio;
        let modal_error = self.modal_error.clone();
        let shared_checked = self.clone_use_shared_store;

        let p = Palette::from_dark(cx.theme().mode.is_dark());
        let body = {
            let mut col = div().flex_col().gap_3();
            col = col.child(field_label("远程仓库地址 (lore://...)", &p)).child(url_input);
            col = col.child(field_label("本地父目录（仓库将创建在该目录下）", &p)).child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().child(path_input))
                    .child(
                        Button::new("clone-browse-parent")
                            .outline()
                            .icon(IconName::FolderOpen)
                            .label("浏览…")
                            .on_click(cx.listener(|this, _, window, cx| this.browse_clone_parent(window, cx))),
                    ),
            );
            col = col.child(field_label("本地目录名（留空自动使用仓库名）", &p)).child(name_input);

            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Checkbox::new("clone-shared-store")
                            .checked(shared_checked)
                            .on_click(cx.listener(|this, val: &bool, _, cx| {
                                this.clone_use_shared_store = *val;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(p.text)
                            .child("使用共享存储 (--use-shared-store)"),
                    ),
            );

            if busy {
                col = col.child(
                    div()
                        .mt_2()
                        .p_3()
                        .rounded_md()
                        .bg(p.bg_soft)
                        .border_1()
                        .border_color(p.border)
                        .flex_col()
                        .gap_2()
                        .child(div().text_xs().text_color(p.accent).child(if progress_label.is_empty() {
                            "正在执行…".to_string()
                        } else {
                            progress_label.clone()
                        }))
                        .child(
                            Progress::new("clone-progress")
                                .value(progress_ratio.unwrap_or(0.35) * 100.),
                        ),
                );
            }

            if !modal_error.is_empty() {
                col = col.child(
                    div()
                        .p_2()
                        .rounded_md()
                        .bg(p.danger_soft)
                        .text_xs()
                        .text_color(p.danger)
                        .child(modal_error.clone()),
                );
            }
            col.into_any_element()
        }.into_any_element();

        let footer = div()
            .flex()
            .gap_2()
            .child(
                Button::new("clone-cancel")
                    .outline()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| this.close_all_modals(cx))),
            )
            .child(
                Button::new("clone-submit")
                    .primary()
                    .icon(IconName::ArrowDown)
                    .label("Clone")
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, window, cx| this.submit_clone(window, cx))),
            )
            .into_any_element();

        self.modal_shell(
            "Clone Lore 仓库",
            "lore clone <url> <path> [--use-shared-store]",
            body,
            footer,
            620.,
            cx,
        )
    }

    fn render_add_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let path_input = Input::new(&self.inputs.add_path);
        let modal_error = self.modal_error.clone();
        let p = Palette::from_dark(cx.theme().mode.is_dark());
        let body = {
            div()
                .flex_col()
                .gap_3()
                .child(field_label("已初始化 Lore 的仓库目录（含 .lore 目录）", &p))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(div().flex_1().child(path_input))
                        .child(
                            Button::new("add-browse-dir")
                                .outline()
                                .icon(IconName::FolderOpen)
                                .label("选择目录…")
                                .on_click(cx.listener(|this, _, window, cx| this.browse_add_dir(window, cx))),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child("如果选择的子目录位于仓库内部，会自动定位到上层 .lore 根目录。"),
                )
                .when(!modal_error.is_empty(), |this| {
                    this.child(
                        div()
                            .p_2()
                            .rounded_md()
                            .bg(p.danger_soft)
                            .text_xs()
                            .text_color(p.danger)
                            .child(modal_error.clone()),
                    )
                })
                .into_any_element()
        }.into_any_element();
        let footer = div()
            .flex()
            .gap_2()
            .child(
                Button::new("add-cancel")
                    .outline()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| this.close_all_modals(cx))),
            )
            .child(
                Button::new("add-submit")
                    .primary()
                    .icon(IconName::Plus)
                    .label("添加并管理")
                    .on_click(cx.listener(|this, _, _, cx| this.submit_add_repo(cx))),
            )
            .into_any_element();
        self.modal_shell(
            "添加本地仓库",
            "将本地已初始化的 Lore 仓库加入侧边栏管理列表",
            body,
            footer,
            580.,
            cx,
        )
    }

    fn render_branch_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let input = Input::new(&self.inputs.new_branch);
        let switch_after = self.branch_switch_after;
        let modal_error = self.modal_error.clone();
        let p = Palette::from_dark(cx.theme().mode.is_dark());
        let body = {
            div()
                .flex_col()
                .gap_3()
                .child(field_label("新分支名称", &p))
                .child(input)
                .child(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child("提示：Lore 在存在未清理 staged 状态时不允许 switch，可先 Commit 或 Unstage All。"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Checkbox::new("branch-switch-after")
                                .checked(switch_after)
                                .on_click(cx.listener(|this, val: &bool, _, cx| {
                                    this.branch_switch_after = *val;
                                    cx.notify();
                                })),
                        )
                        .child(div().text_sm().text_color(p.text).child("创建后切换到新分支")),
                )
                .when(!modal_error.is_empty(), |this| {
                    this.child(
                        div()
                            .p_2()
                            .rounded_md()
                            .bg(p.danger_soft)
                            .text_xs()
                            .text_color(p.danger)
                            .child(modal_error.clone()),
                    )
                })
                .into_any_element()
        }.into_any_element();
        let footer = div()
            .flex()
            .gap_2()
            .child(
                Button::new("branch-cancel")
                    .outline()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| this.close_all_modals(cx))),
            )
            .child(
                Button::new("branch-submit")
                    .primary()
                    .icon(IconName::Plus)
                    .label("创建分支")
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, _, cx| this.submit_new_branch(cx))),
            )
            .into_any_element();
        self.modal_shell("创建分支", "lore branch create <name>", body, footer, 460., cx)
    }

    fn render_sync_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let input = Input::new(&self.inputs.sync_target);
        let reset_local = self.sync_reset_local;
        let p = Palette::from_dark(cx.theme().mode.is_dark());
        let body = div()
            .flex_col()
            .gap_3()
            .child(field_label("同步目标修订版本（留空则同步最新远端版本）", &p))
            .child(input)
            .child(
                div()
                    .text_xs()
                    .text_color(p.muted)
                    .child("支持格式：分支名、branch@<number>、branch@LATEST、完整 hash。例如 main@16"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Checkbox::new("sync-reset-local")
                            .checked(reset_local)
                            .on_click(cx.listener(|this, val: &bool, _, cx| {
                                this.sync_reset_local = *val;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(p.danger)
                            .child("重置本地未提交修改 (--reset，谨慎使用)"),
                    ),
            )
            .into_any_element();

        let footer = div()
            .flex()
            .gap_2()
            .child(
                Button::new("sync-cancel")
                    .outline()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| this.close_all_modals(cx))),
            )
            .child(
                Button::new("sync-submit")
                    .primary()
                    .icon(IconName::ArrowDown)
                    .label("开始同步")
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, window, cx| {
                        let val = input_value_sync(&this.inputs.sync_target, cx);
                        let target = if val.is_empty() { None } else { Some(val) };
                        let reset = this.sync_reset_local;
                        this.close_all_modals(cx);
                        this.do_sync(target, reset, window, cx);
                    })),
            )
            .into_any_element();

        self.modal_shell("同步仓库 (Sync)", "lore sync [revision] [--reset]", body, footer, 500., cx)
    }

    fn render_discard_confirm(&self, cx: &mut Context<Self>) -> AnyElement {
        let target = self.confirm_discard.clone().unwrap_or_default();
        let is_all = target == "__ALL__";
        let body = {
            div()
                .flex_col()
                .gap_3()
                .child(div().text_sm().child(if is_all {
                    "确定要放弃所有未暂存的本地修改吗？将执行 `lore reset` 恢复已跟踪文件（保留未跟踪新文件）。".to_string()
                } else {
                    format!("确定要放弃以下文件的本地修改吗？\n{target}\n\n将执行 `lore reset <path>`，已跟踪文件的本地修改会被覆盖。")
                }))
                .into_any_element()
        };
        let footer = div()
            .flex()
            .gap_2()
            .child(
                Button::new("discard-cancel")
                    .outline()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| this.close_all_modals(cx))),
            )
            .child(
                Button::new("discard-confirm")
                    .danger()
                    .label("放弃修改")
                    .on_click(cx.listener(|this, _, _, cx| this.confirm_discard_changes(cx))),
            )
            .into_any_element();
        self.modal_shell("放弃本地修改", "谨慎操作：会覆盖工作区已跟踪文件", body, footer, 480., cx)
    }

    fn render_remove_repo_confirm(&self, cx: &mut Context<Self>) -> AnyElement {
        let path = self.confirm_remove_repo.clone().unwrap_or_default();
        let preview_path = path.clone();
        let p = Palette::from_dark(cx.theme().mode.is_dark());
        let body = {
            div()
                .flex_col()
                .gap_3()
                .child(div().text_sm().child("仅从 Lore UI 的仓库列表中移除该记录，不会删除磁盘上的任何文件。"))
                .child(
                    div()
                        .p_2()
                        .rounded_md()
                        .bg(p.bg_soft)
                        .text_xs()
                        .text_color(p.text)
                        .child(preview_path),
                )
                .into_any_element()
        };
        let footer = div()
            .flex()
            .gap_2()
            .child(
                Button::new("remove-repo-cancel")
                    .outline()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| this.close_all_modals(cx))),
            )
            .child(
                Button::new("remove-repo-confirm")
                    .danger()
                    .label("从列表移除")
                    .on_click(cx.listener(|this, _, _, cx| this.confirm_remove_saved_repo(cx))),
            )
            .into_any_element();
        self.modal_shell("移除仓库记录", "不会删除本地任何文件", body, footer, 500., cx)
    }

    fn render_settings_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let bin_input = Input::new(&self.inputs.lore_binary);
        let auto_refresh = self.settings.auto_refresh;
        let dark = self.settings.dark_theme;
        let p = Palette::from_dark(cx.theme().mode.is_dark());
        let body = {
            div()
                .flex_col()
                .gap_4()
                .child(field_label("lore CLI 可执行文件路径或命令名", &p))
                .child(bin_input)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_sm().text_color(p.text).child("自动同步工作区与远端状态（文件监听实时 + 每 8 秒兜底）"))
                        .child(
                            Checkbox::new("settings-autorefresh")
                                .checked(auto_refresh)
                                .on_click(cx.listener(|this, val: &bool, _, cx| {
                                    this.settings.auto_refresh = *val;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_sm().text_color(p.text).child("深色主题（Dark）"))
                        .child(
                            Checkbox::new("settings-dark")
                                .checked(dark)
                                .on_click(cx.listener(|this, val: &bool, _, cx| {
                                    this.settings.dark_theme = *val;
                                    Theme::change(if *val { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element()
        };
        let footer = div()
            .flex()
            .gap_2()
            .child(
                Button::new("settings-close")
                    .primary()
                    .label("保存并关闭")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let bin = this.inputs.lore_binary.read(cx).value().trim().to_string();
                        if !bin.is_empty() {
                            this.settings.lore_binary = bin;
                            this.rebuild_backend();
                        }
                        this.close_all_modals(cx);
                        this.persist();
                    })),
            )
            .into_any_element();
        self.modal_shell("设置", "Lore CLI 路径、主题与刷新行为", body, footer, 520., cx)
    }

    pub fn close_all_modals(&mut self, cx: &mut Context<Self>) {
        self.show_add_modal = false;
        self.show_clone_modal = false;
        self.show_branch_modal = false;
        self.show_sync_modal = false;
        self.show_settings_modal = false;
        self.confirm_discard = None;
        self.confirm_remove_repo = None;
        self.modal_error.clear();
        self.show_branch_dropdown = false;
        self.last_focused_modal = None;
        let fh = self.focus_handle.clone();
        let wh = self.win_handle;
        cx.defer(move |cx| {
            let _ = cx.update_window(wh, |_v, window, cx| {
                window.focus(&fh, cx);
            });
        });
        cx.notify();
    }

    pub fn open_add_modal(&mut self, cx: &mut Context<Self>) {
        self.modal_error.clear();
        self.show_add_modal = true;
        cx.notify();
    }

    pub fn open_clone_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal_error.clear();
        self.show_clone_modal = true;
        if self.inputs.clone_dest.read(cx).value().is_empty() {
            let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/home"));
            self.inputs
                .clone_dest
                .update(cx, |state, cx| state.set_value(home.to_string_lossy().to_string(), window, cx));
        }
        cx.notify();
    }

    pub fn browse_add_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.folder_picker_open {
            return;
        }
        self.folder_picker_open = true;
        let current = self.inputs.add_path.read(cx).value().to_string();
        let target_input = self.inputs.add_path.clone();
        self.spawn_folder_picker("选择 Lore 仓库目录", current, target_input, window, cx);
    }

    pub fn browse_clone_parent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.folder_picker_open {
            return;
        }
        self.folder_picker_open = true;
        let current = self.inputs.clone_dest.read(cx).value().to_string();
        let target_input = self.inputs.clone_dest.clone();
        self.spawn_folder_picker("选择 Clone 保存位置", current, target_input, window, cx);
    }

    fn spawn_folder_picker(
        &mut self,
        title: &str,
        initial_dir: String,
        target_input: gpui_kit::Entity<gpui_kit::component::input::InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // rfd's synchronous pick_folder() runs a native modal Win32 message loop.
        // Running it on the GPUI UI thread blocks GPUI's own event pump while native
        // modal messages synchronously hit GPUI's window procedures, which can panic
        // (0x40000015 STATUS_FATAL_APP_EXIT) and crash the app.
        // Instead, run the dialog on a background executor thread and await it
        // without blocking the GPUI main loop.
        let executor = cx.background_executor().clone();
        let title = title.to_string();
        cx.spawn_in(window, async move |this, cx| {
            let picked = executor
                .spawn(async move {
                    let mut dlg = rfd::FileDialog::new().set_title(title);
                    if PathBuf::from(&initial_dir).is_dir() {
                        dlg = dlg.set_directory(initial_dir);
                    }
                    dlg.pick_folder()
                })
                .await;

            let _ = this.update(cx, |app, cx| {
                app.folder_picker_open = false;
                cx.notify();
            });
            if let Some(path) = picked {
                let val = path.to_string_lossy().to_string();
                let _ = target_input.update_in(cx, |state, win, cx| {
                    state.set_value(val, win, cx);
                });
            }
        })
        .detach();
    }

    pub fn submit_add_repo(&mut self, cx: &mut Context<Self>) {
        let raw = self.inputs.add_path.read(cx).value().trim().to_string();
        if raw.is_empty() {
            self.modal_error = "请输入仓库目录路径。".into();
            cx.notify();
            return;
        }
        let p = PathBuf::from(raw.trim_start_matches("file://"));
        let resolved = lore_find_root(&p);
        let Some(root) = resolved else {
            self.modal_error = format!("目录 {} 不是 Lore 仓库（找不到 .lore）。", p.display());
            cx.notify();
            return;
        };
        self.close_all_modals(cx);
        self.add_or_select_repo(root, cx);
    }

    pub fn submit_clone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let url = self.inputs.clone_url.read(cx).value().trim().to_string();
        let parent = self.inputs.clone_dest.read(cx).value().trim().to_string();
        let custom_name = self.inputs.clone_name.read(cx).value().trim().to_string();
        if !url.starts_with("lore://") && !url.starts_with("http://") && !url.starts_with("https://") {
            self.modal_error = "请输入合法的 lore:// 仓库地址。".into();
            cx.notify();
            return;
        }
        if parent.is_empty() || !PathBuf::from(&parent).is_dir() {
            self.modal_error = format!("本地父目录不存在：{parent}");
            cx.notify();
            return;
        }

        let inferred = url
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("lore-repo")
            .to_string();
        let dir_name = if custom_name.is_empty() { inferred } else { custom_name };
        let target = PathBuf::from(&parent).join(&dir_name);
        if target.exists() {
            self.modal_error = format!(
                "目标路径已存在：{}\n如果该目录已经是克隆好的仓库，请使用“添加仓库”。",
                target.display()
            );
            cx.notify();
            return;
        }

        let backend = self.backend.clone();
        let use_shared = self.clone_use_shared_store;
        let target_clone = target.clone();
        let mut args = vec!["clone".to_string(), url.clone(), target.to_string_lossy().to_string()];
        if use_shared {
            args.push("--use-shared-store".to_string());
        }
        self.busy = true;
        self.busy_label = format!("正在 Clone {}", target.display());
        self.progress_label = "正在连接远程仓库…".into();
        self.progress_ratio = Some(0.0);
        self.push_log(format!(
            "$ lore clone {url} {} {}",
            target.display(),
            if use_shared { "--use-shared-store" } else { "" }
        ));
        cx.notify();

        let executor = cx.background_executor().clone();
        let (tx, rx) = smol_channel();
        std::thread::spawn(move || {
            let (ptx, prx) = std::sync::mpsc::channel();
            let tx_log = tx.clone();
            let reporter = std::thread::spawn(move || {
                let mut last_label = String::new();
                let mut last_ratio = None;
                while let Ok(ev) = prx.recv() {
                    match ev {
                        crate::lore::ProgressEvent::Log(line) => {
                            let _ = tx_log.send(TaskMsg::Log(line));
                        }
                        crate::lore::ProgressEvent::Progress { label, ratio } => {
                            if label != last_label || ratio != last_ratio {
                                last_label = label.clone();
                                last_ratio = ratio;
                                let _ = tx_log.send(TaskMsg::Progress { label, ratio });
                            }
                        }
                        crate::lore::ProgressEvent::FileDone(_) => {}
                    }
                }
            });
            let out = backend.run(None, None, false, &args, None, Some(&ptx));
            drop(ptx);
            let _ = reporter.join();
            let _ = tx.send(TaskMsg::Done(Box::new(out)));
        });

        let task = cx.spawn(async move |this, cx| {
            loop {
                executor.timer(std::time::Duration::from_millis(80)).await;
                while let Ok(msg) = rx.try_recv() {
                    match msg {
                        TaskMsg::Log(line) => {
                            let _ = this.update(cx, |app, cx| {
                                app.push_log(line);
                                cx.notify();
                            });
                        }
                        TaskMsg::Progress { label, ratio } => {
                            let _ = this.update(cx, |app, cx| {
                                app.progress_label = label;
                                app.progress_ratio = ratio;
                                cx.notify();
                            });
                        }
                        TaskMsg::Done(out) => {
                            let _ = this.update(cx, |app, cx| {
                                app.busy = false;
                                app.busy_label.clear();
                                app.progress_label.clear();
                                app.progress_ratio = None;
                                if out.success {
                                    app.push_log(format!("✔ Clone 成功：{}", target_clone.display()));
                                    app.close_all_modals(cx);
                                    app.add_or_select_repo(target_clone.clone(), cx);
                                    app.push_toast("Clone 完成并已加入仓库列表".into(), true);
                                } else {
                                    let msg = out.summary("Clone 失败");
                                    app.push_log(format!("✘ Clone 失败: {msg}"));
                                    app.modal_error = msg;
                                    app.show_clone_modal = true;
                                }
                                cx.notify();
                            });
                            return;
                        }
                    }
                }
            }
        });
        task.detach();
        let _ = window;
    }

    pub fn submit_new_branch(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.selected_repo_path() else { return };
        let name = self.inputs.new_branch.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.modal_error = "分支名不能为空".into();
            cx.notify();
            return;
        }
        let switch_after = self.branch_switch_after;
        self.close_all_modals(cx);
        self.run_branch_create_and_switch(repo, &name, switch_after, cx);
    }



    pub fn push_toast(&mut self, message: String, ok: bool) {
        self.pending_toasts.push((message, ok));
    }
}

pub fn drain_toasts(window: &mut Window, app: &mut LoreApp, cx: &mut App) {
    if app.pending_toasts.is_empty() {
        return;
    }
    for (msg, ok) in std::mem::take(&mut app.pending_toasts) {
        let note = if ok {
            gpui_kit::component::notification::Notification::success(msg)
        } else {
            gpui_kit::component::notification::Notification::error(msg).autohide(true)
        };
        window.push_notification(note, cx);
    }
}

fn lore_find_root(p: &std::path::Path) -> Option<PathBuf> {
    crate::lore::find_lore_root(p)
}

enum TaskMsg {
    Log(String),
    Progress { label: String, ratio: Option<f32> },
    Done(Box<crate::lore::CommandOutput>),
}

fn smol_channel() -> (std::sync::mpsc::Sender<TaskMsg>, std::sync::mpsc::Receiver<TaskMsg>) {
    std::sync::mpsc::channel()
}

fn field_label(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .text_xs()
        .font_medium()
        .text_color(p.text_dim)
        .child(text.into())
}

pub fn icon_el(name: IconName, color: gpui::Hsla, size_px: f32) -> Icon {
    Icon::new(name).text_color(color).with_size(px(size_px))
}

#[allow(dead_code)]
pub fn input_value(input: &gpui::Entity<gpui_kit::component::input::InputState>, cx: &App) -> String {
    input.read(cx).value().trim().to_string()
}





fn input_value_sync(input: &gpui::Entity<gpui_kit::component::input::InputState>, cx: &App) -> String {
    input.read(cx).value().trim().to_string()
}
