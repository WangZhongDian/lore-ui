use gpui_kit::prelude::FluentBuilder;
use gpui_kit::base::StyledExt;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::Sizable as _;
use gpui_kit::*;

use super::{LoreApp, Palette};
use super::modals::icon_el;

impl LoreApp {
    pub fn render_bottom_panel(&self, cx: &mut Context<Self>) -> Div {
        let p = Palette::from_dark(cx.theme().mode.is_dark());
        let expanded = self.console_expanded;
        let log_count = self.logs.len();

        let header = div()
            .h(px(34.))
            .px_3()
            .bg(p.sidebar)
            .border_t_1()
            .border_color(p.border)
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .id("console-toggle")
                            .flex()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .text_xs()
                            .font_semibold()
                            .text_color(p.text_dim)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.console_expanded = !this.console_expanded;
                                cx.notify();
                            }))
                            .child(icon_el(
                                if expanded { IconName::ChevronDown } else { IconName::ChevronUp },
                                p.muted,
                                13.,
                            ))
                            .child("操作日志 / 终端输出"),
                    )
                    .when(!self.busy_label.is_empty(), |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .text_color(p.accent)
                                .child(icon_el(IconName::LoaderCircle, p.accent, 13.))
                                .child(self.busy_label.clone()),
                        )
                        .child(
                            Button::new("cancel-busy-btn")
                                .ghost()
                                .xsmall()
                                .label("取消任务")
                                .on_click(cx.listener(|this, _, _, cx| this.cancel_busy_task(cx))),
                        )
                    })
                    .when(!self.progress_label.is_empty() && !self.busy_label.is_empty(), |d| {
                        d.child(div().text_xs().text_color(p.muted).child(format!("— {}", self.progress_label)))
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(!self.progress_label.is_empty() && self.progress_ratio.is_some(), |d| {
                        d.child(div().w(px(120.)).child(
                            Progress::new("bottom-progress").value(self.progress_ratio.unwrap_or(0.) * 100.),
                        ))
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.muted)
                            .child(format!("{log_count} 行")),
                    )
                    .child(
                        Button::new("console-clear")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.logs.clear();
                                cx.notify();
                            })),
                    ),
            );

        let root = div().w_full().flex_col().bg(p.sidebar).child(header);
        if !expanded {
            return root;
        }

        let mut lines_col = div().flex_col().gap_px().p_2().font_family(if cfg!(target_os = "windows") { "Consolas" } else { "DejaVu Sans Mono" }).text_xs();
        let start = log_count.saturating_sub(600);
        for line in self.logs[start..].iter() {
            let color = if line.starts_with("$ ") {
                p.accent
            } else if line.starts_with("✘") || line.contains("error") || line.contains("Error") || line.contains("失败") {
                p.danger
            } else if line.starts_with("✔") {
                p.success
            } else {
                p.text_dim
            };
            let text = if line.trim().is_empty() { " ".to_string() } else { line.clone() };
            lines_col = lines_col.child(
                div()
                    .text_color(color)
                    .whitespace_nowrap()
                    .child(text),
            );
        }

        root.child(
            div()
                .relative()
                .h(px(190.))
                .w_full()
                .flex_shrink_0()
                .bg(p.bg)
                .border_t_1()
                .border_color(p.border_subtle)
                .child(
                    div()
                        .id("console-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .overflow_x_scroll()
                        .track_scroll(&self.console_scroll_handle)
                        .child(lines_col),
                )
                .child(gpui_kit::component::scroll::Scrollbar::vertical(&self.console_scroll_handle)),
        )
    }

    pub fn render_status_bar(&self, cx: &mut Context<Self>) -> Div {
        let p = Palette::from_dark(cx.theme().mode.is_dark());
        let status = self.status.as_ref();
        let staged_n = status.map(|s| s.staged.len()).unwrap_or(0);
        let dirty_n = status.map(|s| s.unstaged.len()).unwrap_or(0);
        let branch = status.map(|s| s.branch_name.clone()).unwrap_or_else(|| "—".into());
        let dark = cx.theme().mode.is_dark();

        div()
            .h(px(28.))
            .px_3()
            .bg(p.accent)
            .flex()
            .items_center()
            .justify_between()
            .text_xs()
            .text_color(p.accent_fg)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(lucide_svg("git-branch", p.accent_fg, 13.))
                            .child(format!("分支: {branch}")),
                    )
                    .child(format!("暂存 {staged_n} · 未暂存 {dirty_n}"))
                    .when(status.map(|s| s.local_ahead > 0).unwrap_or(false), |d| {
                        let a = status.map(|s| s.local_ahead).unwrap_or(0);
                        d.child(format!("↑ {a}"))
                    })
                    .when(status.map(|s| s.remote_ahead > 0).unwrap_or(false), |d| {
                        let a = status.map(|s| s.remote_ahead).unwrap_or(0);
                        d.child(format!("↓ {a}"))
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .id("statusbar-theme-toggle")
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings.dark_theme = !dark;
                                use gpui_kit::component::theme::{Theme, ThemeMode};
                                Theme::change(
                                    if this.settings.dark_theme { ThemeMode::Dark } else { ThemeMode::Light },
                                    None,
                                    cx,
                                );
                                this.persist();
                                cx.notify();
                            }))
                            .child(if dark { "☀ 浅色模式" } else { "🌙 深色模式" }),
                    )
                    .child("Lore UI · GPUI"),
            )
    }
}

fn lucide_svg(name: &str, color: Hsla, size_px: f32) -> Icon {
    Icon::default()
        .path(format!("icons/{name}.svg"))
        .text_color(color)
        .size(px(size_px))
}
