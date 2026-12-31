use gpui_kit::prelude::FluentBuilder;
use gpui_kit::base::StyledExt;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName};
use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::Sizable as _;
use gpui_kit::*;

use super::{DiffTarget, LoreApp, MainTab, Palette};
use super::modals::icon_el;

#[allow(dead_code)]
pub fn path_icon(path: &str, is_dir: bool, color: Hsla) -> Icon {
    Icon::default()
        .path("icons/file.svg")
        .text_color(color)
        .size(px(14.))
        .when(is_dir, |i| i.path("icons/folder.svg").text_color(color))
        .when(!is_dir && is_binary_ext(path), |i| i.path("icons/box.svg").text_color(color))
}

pub fn lucide_icon(name: &str, color: Hsla, size_px: f32) -> Icon {
    Icon::default()
        .path(format!("icons/{name}.svg"))
        .text_color(color)
        .size(px(size_px))
}

#[allow(dead_code)]
fn is_binary_ext(p: &str) -> bool {
    let lower = p.to_lowercase();
    [".blend", ".glb", ".gltf", ".fbx", ".png", ".jpg", ".jpeg", ".zip", ".psd", ".tga", ".wav", ".mp4", ".obj", ".exr"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

impl LoreApp {
    pub fn render_changes_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::from_dark(cx.theme().mode.is_dark());
        let Some(repo_path) = self.selected_repo_path() else {
            return self.render_empty_workspace("从左侧添加本地仓库目录，或 Clone 一个 Lore 仓库开始管理。", &p, cx);
        };

        let status_ref = self.status.as_ref();
        let staged = status_ref.map(|s| s.staged.as_slice()).unwrap_or(&[]);
        let unstaged = status_ref.map(|s| s.unstaged.as_slice()).unwrap_or(&[]);
        let conflicts = status_ref.map(|s| s.conflicts.as_slice()).unwrap_or(&[]);
        let staged_len = staged.len();
        let unstaged_len = unstaged.len();

        // Header with repo info & branch dropdown & toolbar.
        let repo_name = self
            .repo_info
            .as_ref()
            .map(|i| i.name.clone())
            .unwrap_or_else(|| {
                PathBuf::from(&repo_path)
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default()
            });

        let branch_name = status_ref
            .map(|s| s.branch_name.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "…".into());
        let rev_num = status_ref.map(|s| s.revision_number).unwrap_or(0);
        let local_ahead = status_ref.map(|s| s.local_ahead).unwrap_or(0);
        let remote_ahead = status_ref.map(|s| s.remote_ahead).unwrap_or(0);
        let remote_available = status_ref.map(|s| s.remote_available).unwrap_or(false);

        let mut branch_dropdown_items = div().flex_col().py_1();
        for (idx, br) in self.branches.iter().enumerate() {
            if br.is_remote {
                continue;
            }
            let bname = br.name.clone();
            let is_cur = br.is_current;
            branch_dropdown_items = branch_dropdown_items.child(
                div()
                    .id(("branch-dd", idx))
                    .px_3()
                    .py_1p5()
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .when(is_cur, |d| d.bg(p.accent_soft))
                    .hover(|s| s.bg(p.hover))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.show_branch_dropdown = false;
                        if !is_cur {
                            this.switch_branch(&bname, false, window, cx);
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_sm()
                            .text_color(if is_cur { p.accent } else { p.text })
                            .child(lucide_icon("git-branch", if is_cur { p.accent } else { p.muted }, 14.))
                            .child(br.name.clone()),
                    )
                    .when(is_cur, |d| {
                        d.child(lucide_icon("check", p.accent, 13.))
                    }),
            );
        }

        let top_bar = div()
            .px_5()
            .py_3()
            .bg(p.panel)
            .border_b_1()
            .border_color(p.border)
            .flex_col()
            .gap_2p5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .min_w_0()
                            .child(
                                div()
                                    .text_base()
                                    .font_semibold()
                                    .text_color(p.text)
                                    .child(repo_name),
                            )
                            .child(
                                div()
                                    .relative()
                                    .child(
                                        div()
                                            .id("branch-selector-btn")
                                            .px_2p5()
                                            .py_1()
                                            .rounded_md()
                                            .border_1()
                                            .border_color(p.border)
                                            .bg(p.bg_soft)
                                            .hover(|s| s.bg(p.hover))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.show_branch_dropdown = !this.show_branch_dropdown;
                                                cx.notify();
                                            }))
                                            .child(lucide_icon("git-branch", p.accent, 14.))
                                            .child(div().text_sm().text_color(p.text).child(branch_name.clone()))
                                            .child(icon_el(IconName::ChevronDown, p.muted, 12.)),
                                    )
                                    .when(self.show_branch_dropdown, |d| {
                                        d.child(
                                            div()
                                                .id("branch-dropdown-pop")
                                                .absolute()
                                                .top(px(34.))
                                                .left_0()
                                                .min_w(px(220.))
                                                .max_h(px(320.))
                                                .overflow_y_scroll()
                                                .bg(p.card)
                                                .border_1()
                                                .border_color(p.border)
                                                .rounded_md()
                                                .shadow_lg()
                                                .occlude()
                                                .on_click(|_, _, cx| cx.stop_propagation())
                                                .child(branch_dropdown_items)
                                                .child(
                                                    div()
                                                        .border_t_1()
                                                        .border_color(p.border_subtle)
                                                        .p_1()
                                                        .child(
                                                            Button::new("dd-new-branch")
                                                                .ghost()
                                                                .xsmall()
                                                                .icon(IconName::Plus)
                                                                .label("新建分支…")
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.show_branch_dropdown = false;
                                                                    this.show_branch_modal = true;
                                                                    cx.notify();
                                                                })),
                                                        ),
                                                ),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_full()
                                    .bg(p.bg_soft)
                                    .text_xs()
                                    .text_color(p.muted)
                                    .child(format!("#{rev_num}")),
                            )
                            .when(local_ahead > 0, |d| {
                                d.child(sync_pill(&format!("↑ {local_ahead} 待推送"), p.success, p.success_soft))
                            })
                            .when(remote_ahead > 0, |d| {
                                d.child(sync_pill(&format!("↓ {remote_ahead} 可同步"), p.warning, p.warning_soft))
                            })
                            .when(!remote_available && rev_num > 0, |d| {
                                d.child(
                                    div()
                                        .text_xs()
                                        .text_color(p.muted)
                                        .child("无远程 / 离线"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("toolbar-refresh")
                                    .outline()
                                    .small()
                                    .icon(IconName::RefreshCw)
                                    .label("刷新")
                                    .loading(self.refreshing)
                                    .on_click(cx.listener(|this, _, _, cx| this.refresh_status(cx, true))),
                            )
                            .child(
                                Button::new("toolbar-sync")
                                    .outline()
                                    .small()
                                    .icon(IconName::ArrowDown)
                                    .label("Sync / 拉取")
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|this, _, window, cx| this.do_sync(None, false, window, cx))),
                            )
                            .child(
                                Button::new("toolbar-push")
                                    .primary()
                                    .small()
                                    .icon(IconName::ArrowUp)
                                    .label(if local_ahead > 0 {
                                        format!("Push ({local_ahead})")
                                    } else {
                                        "Push".to_string()
                                    })
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|this, _, window, cx| this.do_push(window, cx))),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .text_xs()
                    .text_color(p.muted)
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(repo_path.display().to_string()),
                    )
                    .when(!self.repo_info.as_ref().map(|i| i.remote_url.is_empty()).unwrap_or(true), |d| {
                        let url = self.repo_info.as_ref().map(|i| i.remote_url.clone()).unwrap_or_default();
                        d.child(div().text_color(p.text_dim).child("•")).child(div().child(url))
                    }),
            );

        let content_h = self.content_area_height();
        let changes_top_h = 104.0;
        let changes_footer_h = 214.0;
        let changes_list_h = (f32::from(content_h) - changes_top_h - changes_footer_h).max(120.0);

        // Left list of staged / changes; right diff preview + commit composer.
        let search_input = Input::new(&self.inputs.file_search);

        let mut staged_list = div().flex_col().gap_0p5();
        let mut unstaged_list = div().flex_col().gap_0p5();
        let filter = self
            .inputs
            .file_search
            .read(cx)
            .value()
            .trim()
            .to_lowercase();

        for (i, f) in staged.iter().enumerate() {
            if !filter.is_empty() && !f.path.to_lowercase().contains(&filter) {
                continue;
            }
            let selected_key = DiffTarget::Working(f.path.clone());
            let is_sel = self.selected_diff_target.as_ref() == Some(&selected_key);
            let path_c = f.path.clone();
            let path_unstage = f.path.clone();
            staged_list = staged_list.child(file_row(
                ("staged-file", i),
                f.badge(),
                &f.display_path(),
                f.action_label(),
                f.is_dir,
                f.size,
                is_sel,
                "stage-file-minus-btn",
                lucide_icon("minus", p.muted, 14.),
                "移出暂存",
                cx.listener(move |this, _, _, cx| {
                    this.selected_diff_target = Some(DiffTarget::Working(path_c.clone()));
                    this.load_working_diff(path_c.clone(), cx);
                }),
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.unstage_paths(vec![path_unstage.clone()], window, cx);
                }),
                &p,
            ));
        }

        for (i, f) in unstaged.iter().enumerate() {
            if !filter.is_empty() && !f.path.to_lowercase().contains(&filter) {
                continue;
            }
            let selected_key = DiffTarget::Working(f.path.clone());
            let is_sel = self.selected_diff_target.as_ref() == Some(&selected_key);
            let path_c = f.path.clone();
            let path_c2 = f.path.clone();
            unstaged_list = unstaged_list.child(file_row(
                ("unstaged-file", i),
                f.badge(),
                &f.display_path(),
                f.action_label(),
                f.is_dir,
                f.size,
                is_sel,
                "unstage-file-plus-btn",
                lucide_icon("plus", p.muted, 14.),
                "暂存此文件",
                cx.listener(move |this, _, _, cx| {
                    this.selected_diff_target = Some(DiffTarget::Working(path_c.clone()));
                    this.load_working_diff(path_c.clone(), cx);
                }),
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.stage_paths(vec![path_c2.clone()], false, window, cx);
                }),
                &p,
            ));
            let _ = path_c;
        }

        // Commit bar at bottom of left column.
        let commit_input = Textarea::new(&self.inputs.commit_message).h(px(74.));

        let can_commit = staged_len > 0 && !self.busy;

        let left_col = div()
            .w(px(410.))
            .h(content_h)
            .min_h_0()
            .flex_shrink_0()
            .overflow_hidden()
            .bg(p.panel)
            .border_r_1()
            .border_color(p.border)
            .flex()
            .flex_col()
            .child(
                div()
                    .p_3()
                    .border_b_1()
                    .border_color(p.border_subtle)
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon_el(IconName::Search, p.muted, 14.))
                    .child(div().flex_1().child(Input::new(&self.inputs.file_search).small().cleanable(true))),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(changes_list_h))
                    .flex_shrink_0()
                    .child(
                        div()
                            .id("changes-list-scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.changes_scroll_handle)
                            .child(
                        div()
                            .flex_col()
                            .gap_3()
                            .p_2()
                            .child(section_header(
                                "已暂存更改 (Staged)",
                                staged_len,
                                &p,
                                div()
                                    .flex()
                                    .gap_1()
                                    .when(staged_len > 0, |d| {
                                        d.child(
                                            Button::new("unstage-all")
                                                .ghost()
                                                .xsmall()
                                                .label("全部取消暂存")
                                                .disabled(self.busy)
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    let paths: Vec<String> = this
                                                        .status
                                                        .as_ref()
                                                        .map(|s| s.staged.iter().map(|f| f.path.clone()).collect())
                                                        .unwrap_or_default();
                                                    this.unstage_paths(paths, window, cx);
                                                })),
                                        )
                                    }),
                            ))
                            .child(if staged_len == 0 {
                                empty_group_hint("暂无已暂存的文件，点击下方文件右侧 + 进行暂存", &p)
                            } else {
                                staged_list
                            })
                            .when(conflicts.len() > 0, |d| {
                                d.child(section_header("冲突文件", conflicts.len(), &p, div()).child(
                                    div()
                                        .p_2()
                                        .text_xs()
                                        .text_color(p.danger)
                                        .child("存在未解决的冲突，请解决后再提交。"),
                                ))
                            })
                            .child(
                                section_header(
                                    "更改 (Changes)",
                                    unstaged_len,
                                    &p,
                                    div()
                                        .flex()
                                        .gap_1()
                                        .when(unstaged_len > 0, |d| {
                                            d.child(
                                                Button::new("stage-all")
                                                    .outline()
                                                    .xsmall()
                                                    .icon(IconName::Plus)
                                                    .label("全部暂存")
                                                    .disabled(self.busy)
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.stage_all(window, cx);
                                                    })),
                                            )
                                            .child(
                                                Button::new("discard-all")
                                                    .ghost()
                                                    .xsmall()
                                                    .label("放弃…")
                                                    .disabled(self.busy)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.confirm_discard = Some("__ALL__".into());
                                                        cx.notify();
                                                    })),
                                            )
                                        }),
                                ),
                            )
                            .child(if unstaged_len == 0 {
                                empty_group_hint("工作区干净，没有未暂存的修改", &p)
                            } else {
                                unstaged_list
                            }),
                    ),
                    )
                    .child(gpui_kit::component::scroll::Scrollbar::vertical(&self.changes_scroll_handle)),
            )
            .child(
                div()
                    .w_full()
                    .h(px(changes_footer_h))
                    .flex_shrink_0()
                    .p_3()
                    .border_t_1()
                    .border_color(p.border)
                    .bg(p.sidebar)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .text_color(p.muted)
                            .child(format!("已暂存 {staged_len} 个文件"))
                            .when(staged_len > 0, |d| {
                                d.child(
                                    div()
                                        .text_color(p.accent)
                                        .child("可直接提交"),
                                )
                            }),
                    )
                    .child(commit_input)
                    .child(
                        Button::new("commit-btn")
                            .primary()
                            .icon(lucide_icon("git-commit-horizontal", p.accent_fg, 15.))
                            .label(if self.commit_and_push {
                                "Commit & Push".to_string()
                            } else {
                                format!("Commit ({staged_len})")
                            })
                            .disabled(!can_commit)
                            .loading(self.busy && self.busy_label.contains("提交"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.do_commit(false, window, cx);
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Checkbox::new("commit-and-push-check")
                                            .checked(self.commit_and_push)
                                            .on_click(cx.listener(|this, val: &bool, _, cx| {
                                                this.commit_and_push = *val;
                                                cx.notify();
                                            })),
                                    )
                                    .child(div().text_xs().text_color(p.muted).child("提交后自动 Push")),
                            )
                            .child(
                                Button::new("commit-push-btn")
                                    .ghost()
                                    .xsmall()
                                    .label("仅 Push")
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|this, _, window, cx| this.do_push(window, cx))),
                            ),
                    ),
            );
        let _ = search_input;

        div()
            .w_full()
            .h(content_h)
            .flex_shrink_0()
            .overflow_hidden()
            .flex_col()
            .child(top_bar.h(px(changes_top_h)).flex_shrink_0())
            .child(
                div()
                    .w_full()
                    .h(content_h - px(changes_top_h))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .flex()
                    .child(left_col)
                    .child(self.render_diff_panel(&p, cx)),
            )
            .into_any_element()
    }

    pub fn render_diff_panel(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let diff_header_h = px(55.);
        let diff_total_h = self.content_area_height() - if self.active_tab == MainTab::Changes { px(104.) } else { px(110.) };
        let diff_h = diff_total_h - diff_header_h;
        let mut header_title = String::from("选择一个文件查看 Diff 差异");
        let mut header_sub = String::new();

        if let Some(target) = &self.selected_diff_target {
            match target {
                DiffTarget::Working(path) => {
                    header_title = path.clone();
                    header_sub = "工作区差异（相对当前版本）".into();
                }
                DiffTarget::CommitFile { revision, path } => {
                    header_title = path.clone();
                    header_sub = format!("提交 {} 中的文件变更", revision_short(revision));
                }
            }
        }

        let mut body = div()
            .id("diff-scroll")
            .size_full()
            .overflow_y_scroll()
            .overflow_x_scroll()
            .track_scroll(&self.diff_scroll_handle)
            .font_family(if cfg!(target_os = "windows") { "Consolas" } else { "DejaVu Sans Mono" })
            .text_xs()
            .p_2();

        if self.diff_loading {
            body = body.child(
                div()
                    .p_4()
                    .text_color(p.muted)
                    .child("正在加载 Diff…"),
            );
        } else if self.diff_patch.is_empty() {
            let msg = if self.selected_diff_target.is_none() {
                "在左侧点击任意已修改或未跟踪文件即可预览补丁。\n提示：对于刚暂存的文件，`lore diff` 与磁盘工作区内容一致；提交详情可在“历史记录”中查看。"
            } else {
                "没有可显示的文本差异（可能是纯二进制文件，或与当前版本无文本差别）。"
            };
            body = body.child(
                div()
                    .p_5()
                    .text_sm()
                    .text_color(p.muted)
                    .font_family(".SystemUIFont")
                    .child(msg),
            );
        } else {
            let lines = crate::model::parse_patch(&self.diff_patch);
            let mut lines_col = div().flex_col().min_w_full();
            for (i, l) in lines.into_iter().enumerate() {
                let (bg, fg) = match l.kind {
                    crate::model::DiffLineKind::Add => (p.add_bg, p.add_fg),
                    crate::model::DiffLineKind::Delete => (p.del_bg, p.del_fg),
                    crate::model::DiffLineKind::Hunk => (p.hunk_bg, p.accent),
                    crate::model::DiffLineKind::Header => (p.bg_soft, p.muted),
                    crate::model::DiffLineKind::Context => (gpui::transparent_black(), p.text_dim),
                    crate::model::DiffLineKind::Meta => (gpui::transparent_black(), p.muted),
                };
                let text = if l.text.is_empty() { " ".to_string() } else { l.text };
                lines_col = lines_col.child(
                    div()
                        .w_full()
                        .px_2()
                        .py(px(1.))
                        .bg(bg)
                        .flex()
                        .child(
                            div()
                                .w(px(38.))
                                .flex_shrink_0()
                                .text_color(p.muted.opacity(0.6))
                                .child(format!("{}", i + 1)),
                        )
                        .child(
                            div()
                                .text_color(fg)
                                .whitespace_nowrap()
                                .child(text),
                        ),
                );
            }
            body = body.child(lines_col);
        }

        div()
            .flex_1()
            .min_w_0()
            .h(diff_total_h)
            .flex_shrink_0()
            .flex_col()
            .overflow_hidden()
            .bg(p.bg)
            .child(
                div()
                    .w_full()
                    .h(diff_header_h)
                    .flex_shrink_0()
                    .px_4()
                    .py_2p5()
                    .bg(p.panel)
                    .border_b_1()
                    .border_color(p.border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex_col()
                            .min_w_0()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(p.text)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(header_title),
                            )
                            .child(div().text_xs().text_color(p.muted).child(header_sub)),
                    )
                    .when(self.selected_diff_target.is_some(), |d| {
                        let target = self.selected_diff_target.clone();
                        d.child(
                            div()
                                .flex()
                                .gap_2()
                                .when(matches!(target, Some(DiffTarget::Working(_))), |d| {
                                    let path = match &target {
                                        Some(DiffTarget::Working(p)) => p.clone(),
                                        _ => String::new(),
                                    };
                                    let path_stage = path.clone();
                                    let path_discard = path.clone();
                                    d.child(
                                        Button::new("diff-stage-current")
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::Plus)
                                            .label("暂存此文件")
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.stage_paths(vec![path_stage.clone()], false, window, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("diff-discard-current")
                                            .ghost()
                                            .xsmall()
                                            .label("放弃修改")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.confirm_discard = Some(path_discard.clone());
                                                cx.notify();
                                            })),
                                    )
                                }),
                        )
                    }),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(diff_h)
                    .flex_shrink_0()
                    .child(body)
                    .child(gpui_kit::component::scroll::Scrollbar::vertical(&self.diff_scroll_handle)),
            )
    }

    pub fn render_empty_workspace(&self, msg: &'static str, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(p.bg)
            .child(
                div()
                    .max_w(px(480.))
                    .p_8()
                    .rounded(px(16.))
                    .bg(p.panel)
                    .border_1()
                    .border_color(p.border)
                    .flex_col()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .size(px(64.))
                            .rounded(px(16.))
                            .bg(p.accent_soft)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(lucide_icon("git-branch", p.accent, 32.)),
                    )
                    .child(div().text_lg().font_semibold().text_color(p.text).child("Lore 版本控制工作台"))
                    .child(div().text_sm().text_center().text_color(p.muted).child(msg))
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .child(
                                Button::new("empty-add")
                                    .outline()
                                    .icon(IconName::FolderOpen)
                                    .label("添加本地仓库目录")
                                    .on_click(cx.listener(|this, _, _, cx| this.open_add_modal(cx))),
                            )
                            .child(
                                Button::new("empty-clone")
                                    .primary()
                                    .icon(IconName::ArrowDown)
                                    .label("Clone 远程仓库")
                                    .on_click(cx.listener(|this, _, window, cx| this.open_clone_modal(window, cx))),
                            ),
                    ),
            )
            .into_any_element()
    }
}

#[allow(clippy::too_many_arguments)]
fn file_row(
    id: impl Into<ElementId>,
    badge: &str,
    display_path: &str,
    action_label: &str,
    is_dir: bool,
    size: u64,
    selected: bool,
    btn_id: &'static str,
    btn_icon: Icon,
    _btn_tooltip: &str,
    on_row_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    on_btn_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    p: &Palette,
) -> AnyElement {
    let badge_color = match badge {
        "A" => p.success,
        "D" => p.danger,
        "R" | "C" => p.accent,
        _ => p.warning,
    };
    let action_bg = match badge {
        "A" => p.success_soft,
        "D" => p.danger_soft,
        _ => p.warning_soft,
    };
    let name_only = display_path.rsplit('/').next().unwrap_or(display_path).to_string();
    let dir_part = if let Some(pos) = display_path.rfind('/') {
        display_path[..pos].to_string()
    } else {
        String::new()
    };

    div()
        .id(id)
        .w_full()
        .px_2p5()
        .py_1p5()
        .rounded_md()
        .when(selected, |d| d.bg(p.accent_soft))
        .when(!selected, |d| d.hover(|s| s.bg(p.hover)))
        .cursor_pointer()
        .flex()
        .items_center()
        .gap_2()
        .on_click(on_row_click)
        .child(
            div()
                .size(px(20.))
                .flex_shrink_0()
                .rounded_sm()
                .bg(action_bg)
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .font_bold()
                .text_color(badge_color)
                .child(badge.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex_col()
                .child(
                    div()
                        .text_sm()
                        .text_color(p.text)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(name_only),
                )
                .when(!dir_part.is_empty(), |d| {
                    d.child(
                        div()
                            .text_xs()
                            .text_color(p.muted)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(dir_part.clone()),
                    )
                })
                .when(dir_part.is_empty() && !is_dir, |d| {
                    d.child(
                        div()
                            .text_xs()
                            .text_color(p.muted)
                            .child(format!("{action_label} · {}", crate::model::format_size(size))),
                    )
                }),
        )
        .child(
            div()
                .id(btn_id)
                .p_1()
                .rounded_sm()
                .hover(|s| s.bg(p.accent_soft))
                .child(btn_icon)
                .on_click(move |ev: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                    cx.stop_propagation();
                    on_btn_click(ev, window, cx);
                }),
        )
        .into_any_element()
}

fn section_header(
    title: &str,
    count: usize,
    p: &Palette,
    actions: Div,
) -> Div {
    div()
        .px_2()
        .pt_2()
        .pb_1()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().text_xs().font_semibold().text_color(p.text_dim).child(title.to_string()))
                .child(
                    div()
                        .px_1p5()
                        .rounded_full()
                        .bg(p.bg_soft)
                        .text_xs()
                        .text_color(p.muted)
                        .child(count.to_string()),
                ),
        )
        .child(actions)
}

fn empty_group_hint(text: &str, p: &Palette) -> Div {
    div()
        .px_3()
        .py_2()
        .text_xs()
        .text_color(p.muted.opacity(0.8))
        .child(text.to_string())
}

fn sync_pill(label: &str, color: Hsla, bg: Hsla) -> Div {
    div()
        .px_2()
        .py_0p5()
        .rounded_full()
        .bg(bg)
        .text_xs()
        .text_color(color)
        .child(label.to_string())
}

fn revision_short(rev: &str) -> String {
    rev.chars().take(8).collect()
}

pub fn _unused_progress() -> Progress {
    Progress::new("unused")
}
