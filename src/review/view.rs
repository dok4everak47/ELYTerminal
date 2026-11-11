//! How the review panel draws.

use std::time::Instant;

use ely_gpui_component::{
    buttons::{Button, ButtonVariant},
    git::DiffViewer,
    overlays::{ConfirmDialog, Dialog},
    theme::{ActiveTheme, Radius},
};
use gpui::{
    AnyElement, App, Context, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div,
};

use super::{Review, listed, plan};

/// How long ago a checkpoint was taken, in the units a row shows.
fn ago(at: Instant, now: Instant) -> String {
    let seconds = now.saturating_duration_since(at).as_secs();
    match seconds {
        0..=59 => format!("{seconds}s ago"),
        60..=3599 => format!("{}m ago", seconds / 60),
        _ => format!("{}h ago", seconds / 3600),
    }
}

impl Render for Review {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors.clone();
        let radius = cx.theme().radius(Radius::Lg);
        let this = cx.entity();
        let folder = self.folder.clone();
        let now = Instant::now();
        let checkpoints = folder
            .as_deref()
            .map(|folder| listed(&self.kept, folder))
            .unwrap_or_default();
        let mut rows: Vec<AnyElement> = Vec::new();
        for (ix, checkpoint) in checkpoints.iter().enumerate() {
            let tree = checkpoint.tree.clone();
            let title = if checkpoint.title.is_empty() {
                "Turn".to_string()
            } else {
                checkpoint.title.clone()
            };
            rows.push(
                div()
                    .id(("review-row", ix))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_2()
                    .rounded(radius)
                    .hover(|style| style.bg(colors.hover))
                    .on_click({
                        let this = this.clone();
                        let tree = tree.clone();
                        move |_, _, cx| this.update(cx, |review, cx| review.open(tree.clone(), cx))
                    })
                    .child(
                        Button::new(("review-restore", ix), "Restore")
                            .variant(ButtonVariant::Ghost)
                            .on_click({
                                let this = this.clone();
                                let tree = tree.clone();
                                move |_, _, cx| {
                                    this.update(cx, |review, cx| {
                                        review.ask_restore(tree.clone(), cx)
                                    })
                                }
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().text_sm().text_color(colors.fg).child(title))
                            .child(div().text_xs().text_color(colors.fg_muted).child(format!(
                                "{} · {}…",
                                ago(checkpoint.at, now),
                                &checkpoint.tree[..7.min(checkpoint.tree.len())]
                            ))),
                    )
                    .into_any_element(),
            );
        }
        if rows.is_empty() {
            rows.push(
                div()
                    .p_3()
                    .text_sm()
                    .text_color(colors.fg_muted)
                    .child("No turns yet. A checkpoint is taken when an agent starts working.")
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .text_color(colors.fg_muted)
                    .child(format!("{} turns", checkpoints.len())),
            )
            .child(
                div()
                    .id("review-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(rows),
            )
            .children(self.notice_line(cx))
            .children(self.restore_dialog(cx))
            .children(self.diff_dialog(cx))
    }
}

impl Review {
    /// The question a restore asks, naming what it rewrites and what it leaves.
    fn restore_dialog(&self, cx: &Context<Self>) -> Option<ConfirmDialog> {
        let (_, tree, plan) = self.plan.clone()?;
        let (close, confirm) = (cx.entity(), cx.entity());
        let title = format!("Restore {}?", &tree[..7.min(tree.len())]);
        let body = format!("{}\n\n{}", plan::question(&plan), plan::preview(&plan, 12));
        let dialog = ConfirmDialog::new("review-restore", title, body, move |_, cx| {
            close.update(cx, |review, cx| review.dismiss_restore(cx))
        });
        let confirmed = move |_: &mut Window, cx: &mut App| {
            confirm.update(cx, |review, cx| review.confirm_restore(cx))
        };
        Some(
            dialog
                .confirm("Restore")
                .destructive()
                .on_confirm(confirmed),
        )
    }

    /// What the last restore did, or why it did not, until it is dismissed.
    fn notice_line(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let notice = self.notice.clone()?;
        let this = cx.entity();
        Some(
            div()
                .flex()
                .items_start()
                .gap_2()
                .px_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(cx.theme().colors.fg_muted)
                        .child(notice),
                )
                .child(
                    Button::new("review-notice", "Dismiss")
                        .variant(ButtonVariant::Ghost)
                        .on_click(move |_, _, cx| {
                            this.update(cx, |review, cx| review.dismiss_notice(cx))
                        }),
                )
                .into_any_element(),
        )
    }

    /// The diff since a checkpoint, fullscreen as the Git panel wears its own.
    fn diff_dialog(&self, cx: &Context<Self>) -> Option<Dialog> {
        let diff = self.diff.as_ref()?;
        let (close, title) = (cx.entity(), diff.title.clone());
        let dialog = Dialog::new("review-diff", title, move |_, cx| {
            close.update(cx, |review, cx| {
                log::debug!("review: the diff closes");
                review.close(cx);
            })
        })
        .fullscreen();
        Some(match &diff.lines {
            Ok(lines) => dialog.child(DiffViewer::from_stretches(
                "review-diff-lines",
                "since the turn started",
                lines.clone(),
            )),
            Err(why) => dialog
                .child(div().p_4())
                .child(why.clone().into_any_element()),
        })
    }
}
