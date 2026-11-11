//! How the activity dashboard draws.

use std::time::Instant;

use ely_gpui_component::{
    buttons::SegmentedControl,
    theme::{ActiveTheme, ControlSize, Radius},
    typography::Caption,
};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px, rems,
};

use super::{
    Activity, ActivityWindow,
    stats::{Kind, Span, ago, bars, summary, within},
};

/// One number above the chart, with its label.
fn figure(label: &str, value: u64, color: gpui::Hsla) -> impl IntoElement {
    div()
        .flex_1()
        .p_2()
        .rounded(rems(0.5))
        .bg(color.opacity(0.12))
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xl().text_color(color).child(value.to_string()))
        .child(Caption::new(label.to_string()))
}

/// One bar of the chart, its height the count against the tallest.
fn bar(count: u64, tallest: u64, color: gpui::Hsla) -> impl IntoElement {
    let height = if tallest == 0 {
        px(2.0)
    } else {
        px(8.0 + 96.0 * count as f32 / tallest as f32)
    };
    div().flex_1().flex().flex_col().justify_end().child(
        div()
            .h(height)
            .w_full()
            .rounded(rems(0.15))
            .bg(color)
            .when(count == 0, |bar| bar.bg(color.opacity(0.15))),
    )
}

/// The window's content.
pub(super) fn render(span: Span, cx: &Context<ActivityWindow>) -> impl IntoElement {
    let colors = cx.theme().colors.clone();
    let radius = cx.theme().radius(Radius::Lg);
    let now = Instant::now();
    let samples = Activity::samples(cx);
    let shown = within(samples, span, now);
    let totals = summary(samples, span, now);
    let counts = bars(samples, span, now);
    let tallest = counts.iter().copied().max().unwrap_or(0);
    let this = cx.entity();
    let switch = SegmentedControl::new("activity-span", span.id())
        .segment(Span::Day.id(), Span::Day.label(), None)
        .segment(Span::Week.id(), Span::Week.label(), None)
        .segment(Span::Month.id(), Span::Month.label(), None)
        .segment(Span::All.id(), Span::All.label(), None)
        .size(ControlSize::Sm)
        .on_change(move |value: &SharedString, _, cx| {
            let picked = match value.as_ref() {
                "week" => Span::Week,
                "month" => Span::Month,
                "all" => Span::All,
                _ => Span::Day,
            };
            this.update(cx, |window, cx| window.set_span(picked, cx));
        });
    let figures = div()
        .flex()
        .gap_2()
        .child(figure("Turns", totals.turns, colors.info))
        .child(figure("Commands", totals.commands, colors.success))
        .child(figure("Failed", totals.failed, colors.danger))
        .child(figure("Bells", totals.bells, colors.warning));
    let mut chart: Vec<AnyElement> = counts
        .into_iter()
        .map(|count| bar(count, tallest, colors.accent).into_any_element())
        .collect();
    if chart.is_empty() {
        chart.push(div().into_any_element());
    }
    let mut recent: Vec<AnyElement> = shown
        .iter()
        .rev()
        .take(20)
        .map(|sample| {
            let color = match sample.kind {
                Kind::Failed => colors.danger,
                Kind::Command => colors.success,
                Kind::Turn => colors.info,
                _ => colors.fg_muted,
            };
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .py_1()
                .child(div().size(px(6.0)).rounded(px(3.0)).bg(color))
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .text_color(colors.fg)
                        .child(sample.kind.label().to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.fg_muted)
                        .child(ago(sample.at, now)),
                )
                .into_any_element()
        })
        .collect();
    if recent.is_empty() {
        recent.push(Caption::new("No agent activity yet.".to_string()).into_any_element());
    }
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .bg(colors.bg)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_sm().text_color(colors.fg_muted).child(format!(
                    "{} events · per {}",
                    totals.total(),
                    span.unit()
                )))
                .child(switch),
        )
        .child(figures)
        .child(
            div()
                .h(px(120.0))
                .flex()
                .items_end()
                .gap_1()
                .rounded(radius)
                .border_1()
                .border_color(colors.border)
                .bg(colors.surface)
                .p_2()
                .children(chart),
        )
        .child(
            div()
                .id("activity-recent")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .children(recent),
        )
}
