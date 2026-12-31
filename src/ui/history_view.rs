use gpui_kit::prelude::FluentBuilder;
use gpui_kit::base::StyledExt;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::Sizable as _;
use gpui_kit::*;

use super::{DiffTarget, LoreApp, Palette};
use super::changes::lucide_icon;
use crate::model::{format_size, format_timestamp};

impl LoreApp {
    pub fn render_history_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let content_h = self.content_area_height();
        let list_h = content_h - px(67. + 34.);
        let _ = self.viewport_height;
        let p = Palette::from_dark(cx.theme().mode.is_dark());
        if self.selected_repo_path().is_none() {
            return self.render_empty_workspace("选择仓库后可查看提交历史与分支版本链。", &p, cx);
        }

        let branch_label = self
            .history_branch_filter
            .as_deref()
            .filter(|b| !b.is_empty())
            .unwrap_or("全部 / 当前分支");

        let mut history_filter_buttons = div().flex().gap_1p5().items_center().child(
            Button::new("hist-all-branches")
                .when(self.history_branch_filter.is_none(), |b| b.primary())
                .when(self.history_branch_filter.is_some(), |b| b.ghost())
                .xsmall()
                .label("当前分支")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.history_branch_filter = None;
                    this.refresh_history(cx);
                })),
        );
        let cur_branch = self
            .status
            .as_ref()
            .map(|s| s.branch_name.clone())
            .unwrap_or_default();
        for br in self.branches.iter().filter(|b| !b.is_remote).take(6) {
            let name = br.name.clone();
            let active = self.history_branch_filter.as_deref() == Some(br.name.as_str());
            history_filter_buttons = history_filter_buttons.child(
                Button::new(SharedString::from(format!("hist-br-{}", br.name)))
                    .when(active, |b| b.primary())
                    .when(!active, |b| b.ghost())
                    .xsmall()
                    .label(name.clone())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.history_branch_filter = Some(name.clone());
                        this.refresh_history(cx);
                    })),
            );
        }

        let mut list = div().flex_col().gap_1p5().p_3();
        if self.history_loading {
            list = list.child(
                div().p_4().text_sm().text_color(p.muted).child("正在加载历史记录…"),
            );
        } else if self.history.is_empty() {
            list = list.child(
                div()
                    .p_8()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .child(lucide_icon("git-commit-horizontal", p.muted, 30.))
                    .child(div().text_sm().text_color(p.muted).child("暂无提交记录，进行第一次 Commit 后将显示在这里。")),
            );
        }

        for (i, entry) in self.history.iter().enumerate() {
            let rev = entry.revision.clone();
            let is_selected = self.selected_commit.as_deref() == Some(entry.revision.as_str());
            let is_head = i == 0;
            let time_str = format_timestamp(entry.timestamp_ms);
            let msg = entry.display_message();
        let rev_for_sync = entry.revision.clone();

            list = list.child(
                div()
                    .id(("commit-row", i))
                    .w_full()
                    .p_3()
                    .rounded_md()
                    .border_1()
                    .border_color(if is_selected { p.accent } else { p.border_subtle })
                    .bg(if is_selected { p.accent_soft } else { p.panel })
                    .hover(|s| s.bg(p.hover))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_3()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_commit(rev.clone(), cx);
                    }))
                    .child(
                        div()
                            .size(px(32.))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(if is_head { p.accent_soft } else { p.bg_soft })
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(lucide_icon(
                                if entry.is_merge { "git-merge" } else { "git-commit-horizontal" },
                                if is_head { p.accent } else { p.muted },
                                16.,
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_medium()
                                            .text_color(p.text)
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(msg),
                                    )
                                    .when(is_head, |d| {
                                        d.child(
                                            div()
                                                .px_1p5()
                                                .py(px(1.))
                                                .rounded_sm()
                                                .bg(p.accent)
                                                .text_xs()
                                                .text_color(p.accent_fg)
                                                .child("HEAD"),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .text_xs()
                                    .text_color(p.muted)
                                    .child(format!("#{} · {}", entry.number, entry.short_hash()))
                                    .when(!time_str.is_empty(), |d| d.child(time_str)),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("sync-to-{}", entry.number)))
                            .outline()
                            .xsmall()
                            .label("Sync 到此版本")
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.do_sync(Some(rev_for_sync.clone()), false, window, cx);
                            })),
                    ),
            );
        }

        let detail = self.render_commit_detail(&p, cx);

        div()
            .w_full()
            .h(content_h)
            .flex_shrink_0()
            .overflow_hidden()
            .flex()
            .bg(p.bg)

            .child(
                div()
                    .w(px(460.))
                    .h(content_h)
                    .flex_shrink_0()
                    .min_h_0()
                    .overflow_hidden()
                    .flex_shrink_0()
                    .border_r_1()
                    .border_color(p.border)
                    .flex_col()
                    .child(
                        div()
                            .px_4()
                            .py_3()
                            .bg(p.panel)
                            .border_b_1()
                            .border_color(p.border)
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(p.text)
                                            .child(format!("历史记录 · {branch_label}")),
                                    )
                                    .child(
                                        Button::new("history-refresh")
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::RefreshCw)
                                            .on_click(cx.listener(|this, _, _, cx| this.refresh_history(cx))),
                                    ),
                            )
                            .child(history_filter_buttons),
                    )
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(list_h)
                            .flex_shrink_0()
                            .child(
                                div()
                                    .id("history-scroll")
                                    .size_full()
                                    .overflow_y_scroll()
                                    .track_scroll(&self.hist_scroll_handle)
                                    .child(list),
                            )
                            .child(gpui_kit::component::scroll::Scrollbar::vertical(&self.hist_scroll_handle)),
                    )
                    .child(
                        div()
                            .px_4()
                            .py_2()
                            .border_t_1()
                            .border_color(p.border_subtle)
                            .text_xs()
                            .text_color(p.muted)
                            .child(if cur_branch.is_empty() {
                                "点击任意提交查看修改文件与补丁".to_string()
                            } else {
                                format!("当前分支：{cur_branch} · 共加载 {} 条", self.history.len())
                            }),
                    ),
            )
            .child(detail)
            .into_any_element()
    }

    fn render_commit_detail(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let content_h = self.content_area_height();
        let Some(entry) = self
            .selected_commit
            .as_ref()
            .and_then(|rev| self.history.iter().find(|h| &h.revision == rev))
        else {
            return div()
                .flex_1()
                .h(content_h)
                .flex()
                .items_center()
                .justify_center()
                .flex_col()
                .gap_3()
                .child(lucide_icon("clock", p.muted.opacity(0.5), 42.))
                .child(
                    div()
                        .text_sm()
                        .text_color(p.muted)
                        .child("选择左侧任意提交，查看变更文件与代码 Diff"),
                )
                .into_any_element();
        };

        let header = div()
            .h(px(110.))
            .w_full()
            .flex_shrink_0()
            .p_4()
            .bg(p.panel)
            .border_b_1()
            .border_color(p.border)
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_base()
                            .font_semibold()
                            .text_color(p.text)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(entry.display_message()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .gap_2()
                            .child(
                                Button::new("commit-copy-hash")
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::Copy)
                                    .label("复制 Hash")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if let Some(rev) = this.selected_commit.clone() {
                                            cx.write_to_clipboard(ClipboardItem::new_string(rev));
                                            this.push_toast("已复制提交 Hash".into(), true);
                                            let _ = window;
                                        }
                                    })),
                            )
                            .child(
                                Button::new("commit-sync-detail")
                                    .primary()
                                    .xsmall()
                                    .icon(IconName::ArrowDown)
                                    .label("Sync 到该版本")
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if let Some(rev) = this.selected_commit.clone() {
                                            this.do_sync(Some(rev), false, window, cx);
                                        }
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .text_xs()
                    .text_color(p.muted)
                    .child(format!("修订版本 #{}", entry.number))
                    .child(entry.revision.clone())
                    .when(entry.timestamp_ms > 0, |d| {
                        d.child(format_timestamp(entry.timestamp_ms))
                    }),
            );

        let mut commit_file_items: Vec<AnyElement> = Vec::new();
        for (i, f) in self.commit_files.iter().enumerate() {
            let path = f.path.clone();
            let rev = entry.revision.clone();
            let selected = matches!(
                &self.selected_diff_target,
                Some(DiffTarget::CommitFile { path: cur, .. }) if cur == &f.path
            );
            commit_file_items.push(
                div()
                    .id(("commit-file", i))
                    .px_2()
                    .py_1p5()
                    .rounded_md()
                    .when(selected, |d| d.bg(p.accent_soft))
                    .when(!selected, |d| d.hover(|s| s.bg(p.hover)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.load_commit_file_diff(rev.clone(), path.clone(), cx);
                    }))
                    .child(
                        div()
                            .w(px(16.))
                            .flex_shrink_0()
                            .text_xs()
                            .font_bold()
                            .text_color(p.accent)
                            .child(f.badge()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(p.text)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(f.path.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .flex_shrink_0()
                            .text_color(p.muted)
                            .child(format_size(f.size)),
                    )
                    .into_any_element(),
            );
        }

        if self.commit_files.is_empty() {
            commit_file_items.push(
                div()
                    .p_3()
                    .text_xs()
                    .text_color(p.muted)
                    .child(if self.commit_detail_loading { "加载中…" } else { "无文件变更信息" })
                    .into_any_element(),
            );
        }

        let list_area_h = content_h - px(110. + 40.);
        let files_col = div()
            .w(px(280.))
            .h(content_h - px(110.))
            .flex_shrink_0()
            .border_r_1()
            .border_color(p.border)
            .bg(p.panel)
            .flex_col()
            .child(
                div()
                    .h(px(40.))
                    .w_full()
                    .flex_shrink_0()
                    .px_3()
                    .py_2p5()
                    .border_b_1()
                    .border_color(p.border_subtle)
                    .text_xs()
                    .font_semibold()
                    .text_color(p.text_dim)
                    .child(format!("变更文件 ({})", self.commit_files.len())),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(list_area_h)
                    .flex_shrink_0()
                    .child(
                        div()
                            .id("commit-files-scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.commit_files_scroll_handle)
                            .child(
                                div()
                                    .w_full()
                                    .p_1p5()
                                    .flex_col()
                                    .gap_0p5()
                                    .children(commit_file_items),
                            ),
                    )
                    .child(gpui_kit::component::scroll::Scrollbar::vertical(&self.commit_files_scroll_handle)),
            );

        div()
            .flex_1()
            .min_w_0()
            .h(content_h)
            .flex_shrink_0()
            .overflow_hidden()
            .flex_col()
            .child(header)
            .child(
                div()
                    .w_full()
                    .h(content_h - px(110.))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .flex()
                    .child(files_col)
                    .child(self.render_diff_panel(p, cx)),
            )
            .into_any_element()
    }
}
