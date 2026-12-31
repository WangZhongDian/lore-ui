use gpui_kit::prelude::FluentBuilder;
use gpui_kit::base::StyledExt;
use gpui_kit::component::{ActiveTheme as _, IconName};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::Sizable as _;
use gpui_kit::*;

use super::{LoreApp, Palette};
use super::modals::icon_el;

impl LoreApp {
    pub fn render_sidebar(&self, cx: &mut Context<Self>) -> Div {
        let p = Palette::from_dark(cx.theme().mode.is_dark());
        let selected = self.selected_repo_path();

        let mut repo_list = div().flex_col().gap_1().px_2();
        if self.repos.is_empty() {
            repo_list = repo_list.child(
                div()
                    .p_4()
                    .text_xs()
                    .text_color(p.muted)
                    .child("还没有管理的仓库。点击下方“添加仓库”选择已初始化的 Lore 目录，或点击“Clone”拉取远程仓库。"),
            );
        }

        for (idx, repo) in self.repos.iter().enumerate() {
            let path_buf = PathBuf::from(&repo.path);
            let is_selected = selected.as_ref().map(|p| p == &path_buf).unwrap_or(false);
            let name = if repo.name.is_empty() {
                path_buf
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| repo.path.clone())
            } else {
                repo.name.clone()
            };
            let bg = if is_selected { p.accent_soft } else { p.sidebar };
            let text_color = if is_selected { p.accent } else { p.text };
            let base_badge = self
                .repo_summaries
                .get(&repo.path)
                .cloned()
                .unwrap_or_default();
            let has_dup_name = self.repos.iter().filter(|r| r.name == repo.name).count() > 1;
            let parent_hint = path_buf
                .parent()
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let branch_badge = if has_dup_name {
                if base_badge.is_empty() {
                    format!("{}/…", parent_hint)
                } else {
                    format!("{}/ · {}", parent_hint, base_badge)
                }
            } else {
                base_badge
            };

            repo_list = repo_list.child(
                div()
                    .id(("repo-item", idx))
                    .w_full()
                    .px_2p5()
                    .py_2()
                    .rounded_md()
                    .bg(bg)
                    .hover(|s| s.bg(p.hover))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_repo_by_index(idx, cx);
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(icon_el(IconName::Folder, text_color, 15.))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_medium()
                                            .text_color(text_color)
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .child(name),
                                    ),
                            )
                            .child(
                                div()
                                    .pl_5()
                                    .text_xs()
                                    .text_color(p.muted)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(if branch_badge.is_empty() { repo.path.clone() } else { branch_badge }),
                            ),
                    )
                    .child(
                        div()
                            .id(("repo-remove", idx))
                            .px_1()
                            .rounded_sm()
                            .hover(|s| s.bg(p.danger_soft))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                let p = this.repos.get(idx).map(|r| r.path.clone()).unwrap_or_default();
                                this.confirm_remove_repo = Some(p);
                                cx.notify();
                            }))
                            .child(icon_el(IconName::Close, p.muted, 13.)),
                    ),
            );
        }

        // Branches panel below repositories for the active repository.
        let mut branch_panel = div().flex_col().gap_1();
        let current_branch = self
            .status
            .as_ref()
            .map(|s| s.branch_name.clone())
            .filter(|s| !s.is_empty())
            .or_else(|| self.current_branch_name.clone())
            .unwrap_or_else(|| "—".into());

        let branch_header = div()
            .px_3()
            .pt_3()
            .pb_2()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(p.muted)
                    .child(format!("分支 ({})", self.branches.len())),
            )
            .child(
                Button::new("sidebar-new-branch")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .tooltip("新建分支")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.selected_repo_path().is_some() {
                            this.open_new_branch_modal(cx);
                        }
                    })),
            );

        branch_panel = branch_panel.child(branch_header);

        if selected.is_none() {
            branch_panel = branch_panel.child(
                div()
                    .px_3()
                    .py_2()
                    .text_xs()
                    .text_color(p.muted)
                    .child("选择一个仓库后查看分支"),
            );
        } else {
            for (idx, br) in self.branches.iter().take(40).enumerate() {
                let is_cur = br.is_current;
                let name = br.name.clone();
                let text_c = if is_cur { p.accent } else { p.text_dim };
                branch_panel = branch_panel.child(
                    div()
                        .id(("branch-item", idx))
                        .mx_2()
                        .px_2p5()
                        .py_1p5()
                        .rounded_md()
                        .when(is_cur, |d| d.bg(p.accent_soft))
                        .hover(|s| s.bg(p.hover))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if !is_cur {
                                this.switch_branch(&name, false, window, cx);
                            }
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .min_w_0()
                                .child(icon_el(
                                    IconName::ChevronRight,
                                    text_c,
                                    13.,
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(text_c)
                                        .font_medium()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .child(br.name.clone()),
                                ),
                        )
                        .when(is_cur, |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .px_1p5()
                                    .rounded_full()
                                    .bg(p.accent)
                                    .text_color(p.accent_fg)
                                    .child("当前"),
                            )
                        }),
                );
            }
            let _ = current_branch;
        }

        div()
            .w(px(252.))
            .h_full()
            .flex_shrink_0()
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.border)
            .flex_col()
            .child(
                // Brand header
                div()
                    .px_4()
                    .py_3p5()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .border_b_1()
                    .border_color(p.border_subtle)
                    .child(
                        div()
                            .size(px(30.))
                            .rounded_md()
                            .bg(p.accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(p.accent_fg)
                            .font_bold()
                            .text_base()
                            .child("L"),
                    )
                    .child(
                        div()
                            .flex_col()
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(p.text)
                                    .child("Lore Desktop"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.muted)
                                    .child("GPUI Version Control"),
                            ),
                    ),
            )
            .child(
                div()
                    .px_3()
                    .pt_3()
                    .pb_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(p.muted)
                            .child(format!("仓库列表 ({})", self.repos.len())),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .child(
                                Button::new("side-btn-add")
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::FolderOpen)
                                    .tooltip("添加本地已初始化的 Lore 目录")
                                    .on_click(cx.listener(|this, _, _, cx| this.open_add_modal(cx))),
                            )
                            .child(
                                Button::new("side-btn-clone")
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::ArrowDown)
                                    .tooltip("Clone 远程仓库")
                                    .on_click(cx.listener(|this, _, window, cx| this.open_clone_modal(window, cx))),
                            ),
                    ),
            )
            .child(
                div()
                    .id("sidebar-repo-scroll")
                    .max_h(px(250.))
                    .overflow_y_scroll()
                    .pb_2()
                    .child(repo_list),
            )
            .child(div().h(px(1.)).bg(p.border_subtle).mx_3())
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .id("sidebar-branch-scroll")
                    .overflow_y_scroll()
                    .pb_3()
                    .child(branch_panel),
            )
            .child(
                div()
                    .p_2p5()
                    .border_t_1()
                    .border_color(p.border_subtle)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                Button::new("bottom-add-repo")
                                    .outline()
                                    .small()
                                    .flex_1()
                                    .icon(IconName::Plus)
                                    .label("添加仓库")
                                    .on_click(cx.listener(|this, _, _, cx| this.open_add_modal(cx))),
                            )
                            .child(
                                Button::new("bottom-clone-repo")
                                    .primary()
                                    .small()
                                    .flex_1()
                                    .icon(IconName::ArrowDown)
                                    .label("Clone")
                                    .on_click(cx.listener(|this, _, window, cx| this.open_clone_modal(window, cx))),
                            ),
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
                                    .gap_1p5()
                                    .text_xs()
                                    .text_color(if self.backend_ok { p.success } else { p.danger })
                                    .child(icon_el(
                                        if self.backend_ok { IconName::CircleCheck } else { IconName::CircleAlert },
                                        if self.backend_ok { p.success } else { p.danger },
                                        13.,
                                    ))
                                    .child(format!("lore CLI {}", if self.backend_ok { "就绪" } else { "未找到" })),
                            )
                            .child(
                                Button::new("open-settings")
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::Settings)
                                    .tooltip("设置")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_settings_modal = true;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
    }
}


use std::path::PathBuf;
