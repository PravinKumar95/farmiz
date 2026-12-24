use chrono::{NaiveDate, Utc};
use dioxus::prelude::*;

use crate::i18n::tr;
use crate::routes::AuthenticatedRoute;
use crate::screens::dashboard::analytics::{
    compute_analytics, format_compact, format_int, format_short_date, format_trays, shift_anchor,
    yield_badge_meta, BatchStat, ChartGranularity, DailySnapshotRow, InsightTone, PeriodKpis,
    Timeframe, TrendPoint,
};
use crate::services::{use_daily_production, use_daily_summary_totals};

#[css_module("/src/screens/dashboard/style.css")]
struct Styles;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChartMode {
    Bars,
    Area,
}

fn format_delta(val: f64, suffix: &str) -> (String, String) {
    if val >= 0.05 {
        (format!("↑ +{:.1}{suffix}", val), format!("{}", Styles::delta_pos))
    } else if val <= -0.05 {
        (format!("↓ {:.1}{suffix}", val), format!("{}", Styles::delta_neg))
    } else {
        (format!("→ 0.0{suffix}"), format!("{}", Styles::delta_flat))
    }
}

fn yield_badge_class(kind: &str) -> String {
    match kind {
        "peak" => format!("{}", Styles::badge_peak),
        "healthy" => format!("{}", Styles::badge_healthy),
        "moderate" => format!("{}", Styles::badge_moderate),
        "low" => format!("{}", Styles::badge_low),
        _ => format!("{}", Styles::badge_muted),
    }
}

#[component]
pub fn Dashboard() -> Element {
    let nav = dioxus_router::hooks::use_navigator();
    let mut logs_res = use_daily_production();
    let mut summaries_res = use_daily_summary_totals();

    let today: NaiveDate = Utc::now().date_naive();
    let mut timeframe = use_signal(|| Timeframe::Weekly);
    let mut anchor = use_signal(move || today);
    let mut selected_batch = use_signal(|| Option::<String>::None);
    let mut granularity_override = use_signal(|| Option::<ChartGranularity>::None);
    let mut chart_mode = use_signal(|| ChartMode::Bars);
    let mut show_yield_overlay = use_signal(|| true);
    let mut active_point_idx = use_signal(|| Option::<usize>::None);
    let mut auto_jumped_once = use_signal(|| false);

    // On initial data load, if current Weekly window has zero entries but older data exists,
    // gracefully anchor to the latest logged date so the user is immediately impressed with real charts!
    let records_snapshot = logs_res.cloned().and_then(|r| r.ok());
    let summaries_snapshot = summaries_res.cloned().and_then(|r| r.ok()).unwrap_or_default();

    use_effect(move || {
        if auto_jumped_once() {
            return;
        }
        if let Some(Ok(ref list)) = *logs_res.read() {
            if list.is_empty() {
                auto_jumped_once.set(true);
                return;
            }
            let cur_a = anchor();
            let check = compute_analytics(list, &[], Timeframe::Weekly, cur_a, today, None, None);
            if check.kpis.total_eggs == 0 {
                if let Some(latest) = check.latest_date_overall {
                    anchor.set(latest);
                }
            }
            auto_jumped_once.set(true);
        }
    });

    let dash_title = tr("dashboard");
    let log_btn_lbl = tr("log-production");

    let is_loading = logs_res.read().is_none();
    let load_error = match logs_res.read().as_ref() {
        Some(Err(e)) => Some(e.clone()),
        _ => None,
    };

    let records = records_snapshot.unwrap_or_default();
    let analytics = compute_analytics(
        &records,
        &summaries_snapshot,
        timeframe(),
        anchor(),
        today,
        selected_batch().as_deref(),
        granularity_override(),
    );

    let kpis = analytics.kpis.clone();
    let has_any_records_overall = !records.is_empty();
    let is_at_today = anchor() >= today;

    let batch_display = selected_batch()
        .unwrap_or_else(|| "All Batches".to_string());

    let tf_subtitle = match timeframe() {
        Timeframe::Daily => format!("Single-day breakdown & 14-day context · {batch_display}"),
        Timeframe::Weekly => format!("7-day egg output, quality & yield velocity · {batch_display}"),
        Timeframe::Monthly => format!("Daily production cadence across the month · {batch_display}"),
        Timeframe::All => format!("Full historical production analytics · {batch_display}"),
    };

    rsx! {
        div { class: Styles::shell,
            // ── Sticky Header & Filter Controls ──
            div { class: Styles::header,
                div { class: Styles::header_top,
                    div { class: Styles::title_block,
                        h1 { class: Styles::title,
                            span { "📊" }
                            span { "{dash_title}" }
                        }
                        p { class: Styles::subtitle, "{tf_subtitle}" }
                    }
                    div { class: Styles::header_actions,
                        button {
                            r#type: "button",
                            class: Styles::btn_secondary,
                            onclick: move |_| {
                                logs_res.restart();
                                summaries_res.restart();
                            },
                            title: "Refresh production data",
                            "↻ Refresh"
                        }
                        button {
                            r#type: "button",
                            class: Styles::btn_primary,
                            onclick: move |_| {
                                nav.push(AuthenticatedRoute::Production {});
                            },
                            "+ {log_btn_lbl}"
                        }
                    }
                }

                // Filter Controls Row: Segmented Timeframe + Period Stepper
                div { class: Styles::controls_row,
                    div { class: Styles::timeframe_group,
                        div {
                            class: Styles::segmented,
                            role: "tablist",
                            aria_label: "Timeframe filter",
                            for tf in Timeframe::ALL_VARIANTS {
                                {
                                    let active = timeframe() == tf;
                                    rsx! {
                                        button {
                                            key: "{tf.label()}",
                                            r#type: "button",
                                            role: "tab",
                                            aria_selected: "{active}",
                                            class: if active {
                                                format!("{} {}", Styles::seg_btn, Styles::seg_btn_active)
                                            } else {
                                                Styles::seg_btn.to_string()
                                            },
                                            onclick: move |_| {
                                                timeframe.set(tf);
                                                active_point_idx.set(None);
                                                if tf != Timeframe::All {
                                                    granularity_override.set(None);
                                                }
                                            },
                                            "{tf.label()}"
                                        }
                                    }
                                }
                            }
                        }

                        if timeframe() != Timeframe::All {
                            div { class: Styles::period_nav,
                                button {
                                    r#type: "button",
                                    class: Styles::nav_arrow,
                                    aria_label: "Previous period",
                                    onclick: move |_| {
                                        anchor.set(shift_anchor(timeframe(), anchor(), -1));
                                        active_point_idx.set(None);
                                    },
                                    "‹"
                                }
                                span { class: Styles::period_label, "{analytics.window.label}" }
                                button {
                                    r#type: "button",
                                    class: Styles::nav_arrow,
                                    aria_label: "Next period",
                                    onclick: move |_| {
                                        anchor.set(shift_anchor(timeframe(), anchor(), 1));
                                        active_point_idx.set(None);
                                    },
                                    "›"
                                }
                                if !is_at_today {
                                    button {
                                        r#type: "button",
                                        class: Styles::today_btn,
                                        onclick: move |_| {
                                            anchor.set(today);
                                            active_point_idx.set(None);
                                        },
                                        "Today"
                                    }
                                }
                            }
                        } else {
                            span { class: Styles::period_label,
                                if let (Some(first), Some(last)) = (analytics.earliest_date_overall, analytics.latest_date_overall) {
                                    "{first.format(\"%b %-d, %Y\")} – {last.format(\"%b %-d, %Y\")}"
                                } else {
                                    "All Time"
                                }
                            }
                        }
                    }

                    // Batch Filter Pill Chips
                    if !analytics.all_batches.is_empty() {
                        div {
                            class: Styles::batch_bar,
                            role: "group",
                            aria_label: "Batch filter",
                            span { class: Styles::batch_label, "Batch" }
                            button {
                                r#type: "button",
                                class: if selected_batch().is_none() {
                                    format!("{} {}", Styles::chip, Styles::chip_active)
                                } else {
                                    Styles::chip.to_string()
                                },
                                onclick: move |_| {
                                    selected_batch.set(None);
                                    active_point_idx.set(None);
                                },
                                "All Batches"
                            }
                            for batch in analytics.all_batches.iter() {
                                {
                                    let b_val = batch.clone();
                                    let is_selected = selected_batch()
                                        .as_deref()
                                        .map_or(false, |sb| sb.eq_ignore_ascii_case(&b_val));
                                    rsx! {
                                        button {
                                            key: "{b_val}",
                                            r#type: "button",
                                            class: if is_selected {
                                                format!("{} {}", Styles::chip, Styles::chip_active)
                                            } else {
                                                Styles::chip.to_string()
                                            },
                                            onclick: move |_| {
                                                if is_selected {
                                                    selected_batch.set(None);
                                                } else {
                                                    selected_batch.set(Some(b_val.clone()));
                                                }
                                                active_point_idx.set(None);
                                            },
                                            if !is_selected {
                                                span { class: Styles::chip_dot }
                                            }
                                            "{batch}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ── Main Scrollable Content ──
            div { class: Styles::scroll_body,
                div { class: Styles::container,
                    if let Some(err) = load_error {
                        div { class: Styles::error_banner,
                            span { "Could not load production analytics: {err}" }
                            button {
                                r#type: "button",
                                class: Styles::btn_secondary,
                                onclick: move |_| {
                                    logs_res.restart();
                                    summaries_res.restart();
                                },
                                "Retry"
                            }
                        }
                    } else if is_loading {
                        div { class: Styles::kpi_grid,
                            for i in 0..4 {
                                div { key: "{i}", class: Styles::skeleton_box }
                            }
                        }
                        div { class: Styles::charts_grid,
                            div { class: format!("{} {}", Styles::skeleton_box, Styles::skeleton_tall) }
                            div { class: format!("{} {}", Styles::skeleton_box, Styles::skeleton_tall) }
                        }
                    } else if !has_any_records_overall {
                        div { class: Styles::state_card,
                            div { class: Styles::state_icon, "🥚" }
                            h2 { class: Styles::state_title, "No production logs yet" }
                            p { class: Styles::state_desc,
                                "Start logging daily egg counts, trays, defects, and mortality to unlock live production trends, yield analytics, and batch comparisons."
                            }
                            div { class: Styles::state_actions,
                                button {
                                    r#type: "button",
                                    class: Styles::btn_primary,
                                    onclick: move |_| {
                                        nav.push(AuthenticatedRoute::Production {});
                                    },
                                    "+ Log First Production Entry"
                                }
                            }
                        }
                    } else if kpis.total_eggs == 0 && kpis.entry_count == 0 {
                        div { class: Styles::state_card,
                            div { class: Styles::state_icon, "📅" }
                            h2 { class: Styles::state_title,
                                "No records for {analytics.window.label}"
                            }
                            p { class: Styles::state_desc,
                                if let Some(b) = selected_batch() {
                                    "No entries were logged for {b} in this period. Try jumping to the latest logged date or switching to All Time."
                                } else {
                                    "No entries were logged during this timeframe. Jump to your most recent production log or view All Time analytics."
                                }
                            }
                            div { class: Styles::state_actions,
                                if let Some(latest) = analytics.latest_date_overall {
                                    button {
                                        r#type: "button",
                                        class: Styles::btn_primary,
                                        onclick: move |_| {
                                            anchor.set(latest);
                                            active_point_idx.set(None);
                                        },
                                        "Jump to Latest ({latest.format(\"%b %-d, %Y\")})"
                                    }
                                }
                                button {
                                    r#type: "button",
                                    class: Styles::btn_secondary,
                                    onclick: move |_| {
                                        timeframe.set(Timeframe::All);
                                        active_point_idx.set(None);
                                    },
                                    "View All Time"
                                }
                                if selected_batch().is_some() {
                                    button {
                                        r#type: "button",
                                        class: Styles::btn_secondary,
                                        onclick: move |_| {
                                            selected_batch.set(None);
                                            active_point_idx.set(None);
                                        },
                                        "Clear Batch Filter"
                                    }
                                }
                            }
                        }
                    } else {
                        // ── 1. Hero KPI Cards ──
                        KpiStrip {
                            kpis: kpis.clone(),
                            prev_label: analytics.window.prev_label.clone(),
                            sparkline_eggs: analytics.sparkline_eggs.clone(),
                            sparkline_yield: analytics.sparkline_yield.clone(),
                        }

                        // ── 2. Compact Telemetry Ribbon ──
                        TelemetryRibbon {
                            kpis: kpis.clone(),
                            batch_count: analytics.batch_stats.len(),
                            selected_batch: selected_batch(),
                        }

                        // ── 3. Main Charts Grid (Production Trend + Quality Donut) ──
                        div { class: format!("{} {}", Styles::charts_grid, Styles::animate_in),
                            ProductionTrendChart {
                                timeframe: timeframe(),
                                trend: analytics.trend.clone(),
                                effective_granularity: analytics.effective_granularity,
                                avg_eggs_per_day: kpis.avg_eggs_per_day,
                                window_label: analytics.window.label.clone(),
                                anchor_key: anchor().format("%Y-%m-%d").to_string(),
                                chart_mode: chart_mode(),
                                show_yield: show_yield_overlay(),
                                active_idx: active_point_idx(),
                                on_chart_mode: move |m| chart_mode.set(m),
                                on_toggle_yield: move |_| show_yield_overlay.set(!show_yield_overlay()),
                                on_granularity: move |g| {
                                    granularity_override.set(Some(g));
                                    active_point_idx.set(None);
                                },
                                on_select_idx: move |idx| active_point_idx.set(idx),
                            }

                            QualityDonutChart {
                                kpis: kpis.clone(),
                            }
                        }

                        // ── 4. Smart Operational Insights ──
                        if !analytics.insights.is_empty() {
                            div { class: Styles::insights_grid,
                                for item in analytics.insights.iter() {
                                    {
                                        let dot_color = match item.tone {
                                            InsightTone::Positive => "#10b981",
                                            InsightTone::Neutral => "#3b82f6",
                                            InsightTone::Warning => "#f59e0b",
                                            InsightTone::Alert => "#e11d48",
                                        };
                                        rsx! {
                                            div {
                                                key: "{item.title}",
                                                class: Styles::insight_card,
                                                span {
                                                    class: Styles::insight_dot,
                                                    style: "background: {dot_color};",
                                                }
                                                div {
                                                    div { class: Styles::insight_title, "{item.title}" }
                                                    div { class: Styles::insight_detail, "{item.detail}" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // ── 5. Bottom Split: Batch Leaderboard + Recent Daily Snapshots ──
                        div { class: Styles::bottom_grid,
                            BatchLeaderboard {
                                batches: analytics.batch_stats.clone(),
                                selected_batch: selected_batch(),
                                on_select: move |b: String| {
                                    if selected_batch()
                                        .as_deref()
                                        .map_or(false, |cur| cur.eq_ignore_ascii_case(&b))
                                    {
                                        selected_batch.set(None);
                                    } else {
                                        selected_batch.set(Some(b));
                                    }
                                    active_point_idx.set(None);
                                },
                            }

                            RecentSnapshotTable {
                                rows: analytics.recent_days.clone(),
                                on_open_production: move |_| {
                                    nav.push(AuthenticatedRoute::Production {});
                                },
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn KpiStrip(
    kpis: PeriodKpis,
    prev_label: String,
    sparkline_eggs: Vec<f64>,
    sparkline_yield: Vec<f64>,
) -> Element {
    let total_eggs_str = format_int(kpis.total_eggs);
    let total_trays_str = format_trays(kpis.total_trays);
    let avg_day_str = format_int(kpis.avg_eggs_per_day.round() as i64);
    let peak_sub = kpis
        .peak_day
        .as_ref()
        .map(|(pd, pe)| format!("Peak: {} ({})", format_int(*pe), format_short_date(pd)))
        .unwrap_or_else(|| format!("{} entries", kpis.entry_count));

    let good_pct = kpis.good_rate_pct.clamp(0.0, 100.0);
    let bad_pct = (100.0 - good_pct).max(0.0);

    let (yield_label, yield_kind) = yield_badge_meta(kpis.avg_yield_pct);
    let yield_cls = yield_badge_class(yield_kind);

    rsx! {
        div { class: format!("{} {}", Styles::kpi_grid, Styles::animate_in),
            // Card 1: Total Eggs Produced
            div { class: Styles::kpi_card,
                div { class: Styles::kpi_top,
                    span { class: Styles::kpi_label, "Total Eggs Produced" }
                    if let Some(d) = kpis.total_eggs_delta_pct {
                        {
                            let (txt, cls) = format_delta(d, "%");
                            rsx! { span { class: cls, "{txt}" } }
                        }
                    }
                }
                div { class: Styles::kpi_value_row,
                    div { class: Styles::kpi_value, "{total_eggs_str}" }
                    Sparkline {
                        values: sparkline_eggs.clone(),
                        stroke: "#d97706".to_string(),
                        grad_id: "spark_eggs".to_string(),
                    }
                }
                div { class: Styles::kpi_sub,
                    span { "{total_trays_str} trays (good + defect)" }
                    if kpis.total_eggs_delta_pct.is_some() {
                        span { "{prev_label}" }
                    }
                }
            }

            // Card 2: Per-Day Production
            div { class: Styles::kpi_card,
                div { class: Styles::kpi_top,
                    span { class: Styles::kpi_label, "Per Day Production" }
                    if let Some(d) = kpis.avg_per_day_delta_pct {
                        {
                            let (txt, cls) = format_delta(d, "%");
                            rsx! { span { class: cls, "{txt}" } }
                        }
                    }
                }
                div { class: Styles::kpi_value_row,
                    div {
                        span { class: Styles::kpi_value, "{avg_day_str}" }
                        span { class: Styles::kpi_unit, "/ day" }
                    }
                }
                div { class: Styles::kpi_sub,
                    span {
                        {
                            let unit = if kpis.active_days == 1 { "day" } else { "days" };
                            format!("{} active {}", kpis.active_days, unit)
                        }
                    }
                    span { "{peak_sub}" }
                }
            }

            // Card 3: Grade-A Quality Rate
            div { class: Styles::kpi_card,
                div { class: Styles::kpi_top,
                    span { class: Styles::kpi_label, "Good Egg Rate" }
                    if let Some(d) = kpis.good_rate_delta_pts {
                        {
                            let (txt, cls) = format_delta(d, " pts");
                            rsx! { span { class: cls, "{txt}" } }
                        }
                    }
                }
                div { class: Styles::kpi_value_row,
                    div {
                        span { class: Styles::kpi_value, "{good_pct:.1}%" }
                    }
                    span { class: Styles::kpi_unit, "{format_trays(kpis.good_trays)} good trays" }
                }
                div { class: Styles::quality_bar_track,
                    div { class: Styles::quality_bar_good, style: "width: {good_pct:.1}%;" }
                    div { class: Styles::quality_bar_bad, style: "width: {bad_pct:.1}%;" }
                }
                div { class: Styles::kpi_sub,
                    span { "{format_int(kpis.good_eggs)} good" }
                    span { "{format_int(kpis.bad_eggs)} broken/dirty" }
                }
            }

            // Card 4: Laying Yield %
            div { class: Styles::kpi_card,
                div { class: Styles::kpi_top,
                    span { class: Styles::kpi_label, "Avg Laying Yield" }
                    span { class: yield_cls, "{yield_label}" }
                }
                div { class: Styles::kpi_value_row,
                    div {
                        span { class: Styles::kpi_value,
                            if kpis.avg_yield_pct > 0.0 {
                                "{kpis.avg_yield_pct:.1}%"
                            } else {
                                "—"
                            }
                        }
                    }
                    Sparkline {
                        values: sparkline_yield,
                        stroke: "#059669".to_string(),
                        grad_id: "spark_yield".to_string(),
                    }
                }
                div { class: Styles::kpi_sub,
                    if let Some(d) = kpis.yield_delta_pts {
                        {
                            let (txt, cls) = format_delta(d, " pts");
                            rsx! { span { class: cls, "{txt}" } }
                        }
                    } else {
                        span { "Target benchmark: ≥80%" }
                    }
                    span { "{format_int(kpis.latest_flock_total)} active birds" }
                }
            }
        }
    }
}

#[component]
fn Sparkline(values: Vec<f64>, stroke: String, grad_id: String) -> Element {
    let non_empty = values.len() >= 2 && values.iter().any(|&v| v > 0.0);
    if !non_empty {
        return rsx! {};
    }

    let w = 76.0f64;
    let h = 32.0f64;
    let pad = 3.0f64;
    let min_v = values
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min)
        .min(0.0);
    let max_v = values
        .iter()
        .copied()
        .fold(0.0f64, f64::max)
        .max(min_v + 1.0);
    let range = (max_v - min_v).max(1.0);
    let n = values.len();

    let mut line_d = String::new();
    let mut area_d = String::new();
    let mut last_x = 0.0;
    let mut last_y = h / 2.0;

    for (i, &v) in values.iter().enumerate() {
        let x = pad + (i as f64 / (n - 1) as f64) * (w - pad * 2.0);
        let y = (h - pad) - ((v - min_v) / range) * (h - pad * 2.0);
        if i == 0 {
            line_d.push_str(&format!("M {x:.1} {y:.1}"));
            area_d.push_str(&format!("M {x:.1} {:.1} L {x:.1} {y:.1}", h - 1.0));
        } else {
            line_d.push_str(&format!(" L {x:.1} {y:.1}"));
            area_d.push_str(&format!(" L {x:.1} {y:.1}"));
        }
        last_x = x;
        last_y = y;
    }
    area_d.push_str(&format!(" L {last_x:.1} {:.1} Z", h - 1.0));

    rsx! {
        svg {
            class: Styles::kpi_spark,
            view_box: "0 0 76 32",
            fill: "none",
            xmlns: "http://www.w3.org/2000/svg",
            defs {
                linearGradient {
                    id: "{grad_id}",
                    x1: "0",
                    y1: "0",
                    x2: "0",
                    y2: "1",
                    stop { offset: "0%", stop_color: "{stroke}", stop_opacity: "0.28" }
                    stop { offset: "100%", stop_color: "{stroke}", stop_opacity: "0.02" }
                }
            }
            path {
                d: "{area_d}",
                fill: "url(#{grad_id})",
            }
            path {
                d: "{line_d}",
                stroke: "{stroke}",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
            }
            circle {
                cx: "{last_x:.1}",
                cy: "{last_y:.1}",
                r: "2.5",
                fill: "{stroke}",
            }
        }
    }
}

#[component]
fn TelemetryRibbon(
    kpis: PeriodKpis,
    batch_count: usize,
    selected_batch: Option<String>,
) -> Element {
    let mort_note = if let Some(md) = kpis.mortality_delta {
        if md > 0 {
            format!("+{md} vs prev")
        } else if md < 0 {
            format!("{md} vs prev")
        } else {
            "Same as prev".to_string()
        }
    } else {
        format!("{:.2}% of flock", kpis.mortality_rate_pct)
    };

    rsx! {
        div { class: Styles::telemetry_strip,
            div { class: Styles::telemetry_item,
                span { class: Styles::telemetry_lbl, "Active Flock" }
                span { class: Styles::telemetry_val, "{format_int(kpis.latest_flock_total)}" }
                span { class: Styles::telemetry_meta,
                    if let Some(b) = selected_batch {
                        "{b}"
                    } else {
                        {
                            let unit = if batch_count == 1 { "batch" } else { "batches" };
                            format!("Across {} {}", batch_count, unit)
                        }
                    }
                }
            }
            div { class: Styles::telemetry_item,
                span { class: Styles::telemetry_lbl, "Latest Stock" }
                span { class: Styles::telemetry_val, "{format_trays(kpis.latest_stock_trays)} trays" }
                span { class: Styles::telemetry_meta, "{format_int((kpis.latest_stock_trays * 30.0).round() as i64)} eggs in hand" }
            }
            div { class: Styles::telemetry_item,
                span { class: Styles::telemetry_lbl, "Mortality" }
                span { class: Styles::telemetry_val, "{format_int(kpis.total_mortality)} birds" }
                span { class: Styles::telemetry_meta, "{mort_note}" }
            }
            div { class: Styles::telemetry_item,
                span { class: Styles::telemetry_lbl, "Broken Trays" }
                span { class: Styles::telemetry_val, "{format_trays(kpis.broken_trays)}" }
                span { class: Styles::telemetry_meta, "{format_int((kpis.broken_trays * 30.0).round() as i64)} eggs" }
            }
            div { class: Styles::telemetry_item,
                span { class: Styles::telemetry_lbl, "Dirty (Reg | Large)" }
                span { class: Styles::telemetry_val, "{format_trays(kpis.dirty_reg_trays)} | {format_trays(kpis.dirty_large_trays)}" }
                span { class: Styles::telemetry_meta, "{format_trays(kpis.dirty_reg_trays + kpis.dirty_large_trays)} total dirty trays" }
            }
        }
    }
}

#[component]
fn ProductionTrendChart(
    timeframe: Timeframe,
    trend: Vec<TrendPoint>,
    effective_granularity: ChartGranularity,
    avg_eggs_per_day: f64,
    window_label: String,
    anchor_key: String,
    chart_mode: ChartMode,
    show_yield: bool,
    active_idx: Option<usize>,
    on_chart_mode: EventHandler<ChartMode>,
    on_toggle_yield: EventHandler<()>,
    on_granularity: EventHandler<ChartGranularity>,
    on_select_idx: EventHandler<Option<usize>>,
) -> Element {
    let chart_title = match timeframe {
        Timeframe::Daily => "14-Day Production Context",
        Timeframe::Weekly => "Per Day Production (7 Days)",
        Timeframe::Monthly => "Daily Production Trend",
        Timeframe::All => match effective_granularity {
            ChartGranularity::Daily => "Production Over Time (Daily)",
            ChartGranularity::Weekly => "Production Over Time (Weekly)",
            ChartGranularity::Monthly => "Production Over Time (Monthly)",
        },
    };

    // Geometry
    let svg_w = 720.0f64;
    let svg_h = 264.0f64;
    let pad_l = 48.0f64;
    let pad_r = 44.0f64;
    let pad_t = 18.0f64;
    let pad_b = 34.0f64;
    let plot_w = svg_w - pad_l - pad_r;
    let plot_h = svg_h - pad_t - pad_b;
    let base_y = pad_t + plot_h;

    let max_raw = trend.iter().map(|p| p.total_eggs).max().unwrap_or(0).max(1) as f64;
    // Nice ceiling rounded to clean ticks
    let max_y = {
        let magnitude = 10f64.powf(max_raw.log10().floor());
        let norm = max_raw / magnitude;
        let nice = if norm <= 1.2 {
            1.2
        } else if norm <= 2.0 {
            2.0
        } else if norm <= 2.5 {
            2.5
        } else if norm <= 5.0 {
            5.0
        } else if norm <= 7.5 {
            7.5
        } else {
            10.0
        };
        (nice * magnitude * 1.05).max(30.0)
    };

    let n = trend.len().max(1);
    let slot_w = plot_w / n as f64;
    let bar_w = (slot_w * 0.62).clamp(4.0, 42.0);
    let label_step = if n <= 10 {
        1
    } else if n <= 20 {
        2
    } else if n <= 35 {
        4
    } else {
        (n / 8).max(1)
    };

    let y_for_eggs = |eggs: f64| -> f64 { base_y - (eggs / max_y).clamp(0.0, 1.0) * plot_h };
    let y_for_yield = |pct: f64| -> f64 { base_y - (pct / 100.0).clamp(0.0, 1.0) * plot_h };

    // Selected point for readout (hovered/clicked, or highlighted anchor day in Daily, or latest non-empty)
    let default_idx = if timeframe == Timeframe::Daily {
        trend.iter().position(|p| p.key == anchor_key)
    } else {
        trend.iter().rposition(|p| p.total_eggs > 0)
    };
    let readout_idx = active_idx.filter(|&i| i < trend.len()).or(default_idx);
    let readout_point = readout_idx.and_then(|i| trend.get(i));

    // Area & Yield SVG paths
    let mut good_area_d = String::new();
    let mut total_line_d = String::new();
    let mut yield_line_d = String::new();
    let mut has_yield_line = false;
    let mut started_yield = false;

    for (i, p) in trend.iter().enumerate() {
        let cx = pad_l + (i as f64 + 0.5) * slot_w;
        let ty = y_for_eggs(p.total_eggs as f64);
        if i == 0 {
            total_line_d.push_str(&format!("M {cx:.1} {ty:.1}"));
            good_area_d.push_str(&format!("M {cx:.1} {base_y:.1} L {cx:.1} {ty:.1}"));
        } else {
            total_line_d.push_str(&format!(" L {cx:.1} {ty:.1}"));
            good_area_d.push_str(&format!(" L {cx:.1} {ty:.1}"));
        }
        if i + 1 == trend.len() {
            good_area_d.push_str(&format!(" L {cx:.1} {base_y:.1} Z"));
        }

        if p.avg_yield_pct > 0.0 {
            let yy = y_for_yield(p.avg_yield_pct);
            if !started_yield {
                yield_line_d.push_str(&format!("M {cx:.1} {yy:.1}"));
                started_yield = true;
            } else {
                yield_line_d.push_str(&format!(" L {cx:.1} {yy:.1}"));
                has_yield_line = true;
            }
        }
    }

    let show_avg_line = avg_eggs_per_day > 0.0
        && effective_granularity == ChartGranularity::Daily
        && avg_eggs_per_day <= max_y;
    let avg_y = y_for_eggs(avg_eggs_per_day);

    let y_ticks = [0.0, 0.25, 0.5, 0.75, 1.0];

    rsx! {
        div { class: Styles::panel,
            div { class: Styles::panel_header,
                div {
                    h2 { class: Styles::panel_title, "{chart_title}" }
                    p { class: Styles::panel_sub,
                        if timeframe == Timeframe::Daily {
                            "Highlighting {window_label} vs preceding days"
                        } else {
                            "Hover or tap any column to inspect exact counts · {window_label}"
                        }
                    }
                }
                div { class: Styles::panel_tools,
                    if timeframe == Timeframe::All {
                        div { class: Styles::segmented,
                            for g in ChartGranularity::ALL_VARIANTS {
                                {
                                    let is_act = effective_granularity == g;
                                    rsx! {
                                        button {
                                            key: "{g.label()}",
                                            r#type: "button",
                                            class: if is_act {
                                                format!("{} {}", Styles::seg_btn, Styles::seg_btn_active)
                                            } else {
                                                Styles::seg_btn.to_string()
                                            },
                                            onclick: move |_| on_granularity.call(g),
                                            "{g.label()}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { class: Styles::segmented,
                        button {
                            r#type: "button",
                            class: if chart_mode == ChartMode::Bars {
                                format!("{} {}", Styles::seg_btn, Styles::seg_btn_active)
                            } else {
                                Styles::seg_btn.to_string()
                            },
                            onclick: move |_| on_chart_mode.call(ChartMode::Bars),
                            "Bars"
                        }
                        button {
                            r#type: "button",
                            class: if chart_mode == ChartMode::Area {
                                format!("{} {}", Styles::seg_btn, Styles::seg_btn_active)
                            } else {
                                Styles::seg_btn.to_string()
                            },
                            onclick: move |_| on_chart_mode.call(ChartMode::Area),
                            "Area"
                        }
                    }
                    button {
                        r#type: "button",
                        class: if show_yield {
                            format!("{} {}", Styles::mini_toggle, Styles::mini_toggle_active)
                        } else {
                            Styles::mini_toggle.to_string()
                        },
                        onclick: move |_| on_toggle_yield.call(()),
                        "Yield %"
                    }
                }
            }

            div { class: Styles::panel_body,
                // Live interactive readout bar
                div { class: Styles::readout_bar,
                    if let Some(p) = readout_point {
                        span { class: Styles::readout_date, "{p.full_label}" }
                        span { class: Styles::readout_chip,
                            span { class: Styles::dot, style: "background: #d97706;" }
                            "{format_int(p.total_eggs)} eggs ({format_trays(p.total_trays)} tr)"
                        }
                        span { class: Styles::readout_chip,
                            span { class: Styles::dot, style: "background: #059669;" }
                            "{format_int(p.good_eggs)} good"
                        }
                        if p.bad_eggs > 0 {
                            span { class: Styles::readout_chip,
                                span { class: Styles::dot, style: "background: #e11d48;" }
                                "{format_int(p.bad_eggs)} defect"
                            }
                        }
                        if p.avg_yield_pct > 0.0 {
                            span { class: Styles::readout_chip,
                                "Yield {p.avg_yield_pct:.1}%"
                            }
                        }
                        if p.mortality > 0 {
                            span { "Mortality: {p.mortality}" }
                        }
                    } else {
                        span { "Move over the chart to inspect daily production metrics." }
                    }
                }

                // Crisp Interactive SVG Chart
                div { class: Styles::chart_svg_wrap,
                    svg {
                        class: Styles::chart_svg,
                        view_box: "0 0 720 264",
                        xmlns: "http://www.w3.org/2000/svg",
                        onmouseleave: move |_| on_select_idx.call(None),
                        defs {
                            linearGradient {
                                id: "bar_good_grad",
                                x1: "0",
                                y1: "0",
                                x2: "0",
                                y2: "1",
                                stop { offset: "0%", stop_color: "#f59e0b" }
                                stop { offset: "100%", stop_color: "#d97706" }
                            }
                            linearGradient {
                                id: "area_eggs_grad",
                                x1: "0",
                                y1: "0",
                                x2: "0",
                                y2: "1",
                                stop { offset: "0%", stop_color: "#f59e0b", stop_opacity: "0.35" }
                                stop { offset: "100%", stop_color: "#f59e0b", stop_opacity: "0.02" }
                            }
                        }

                        // Horizontal dashed gridlines & Y-axis labels
                        for frac in y_ticks {
                            {
                                let y = base_y - frac * plot_h;
                                let val = (max_y * frac).round() as i64;
                                let pct_lbl = format!("{}%", (frac * 100.0).round() as i32);
                                rsx! {
                                    g { key: "grid-{frac}",
                                        line {
                                            x1: "{pad_l:.1}",
                                            y1: "{y:.1}",
                                            x2: "{svg_w - pad_r:.1}",
                                            y2: "{y:.1}",
                                            stroke: "currentColor",
                                            stroke_opacity: if frac == 0.0 { "0.18" } else { "0.08" },
                                            stroke_dasharray: if frac == 0.0 { "" } else { "4 4" },
                                            stroke_width: "1",
                                        }
                                        text {
                                            x: "{pad_l - 8.0:.1}",
                                            y: "{y + 3.5:.1}",
                                            text_anchor: "end",
                                            fill: "currentColor",
                                            fill_opacity: "0.52",
                                            font_size: "10.5",
                                            font_weight: "500",
                                            "{format_compact(val)}"
                                        }
                                        if show_yield {
                                            text {
                                                x: "{svg_w - pad_r + 8.0:.1}",
                                                y: "{y + 3.5:.1}",
                                                text_anchor: "start",
                                                fill: "#059669",
                                                fill_opacity: "0.75",
                                                font_size: "10",
                                                font_weight: "600",
                                                "{pct_lbl}"
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Period average reference line
                        if show_avg_line {
                            line {
                                x1: "{pad_l:.1}",
                                y1: "{avg_y:.1}",
                                x2: "{svg_w - pad_r:.1}",
                                y2: "{avg_y:.1}",
                                stroke: "#2563eb",
                                stroke_opacity: "0.55",
                                stroke_dasharray: "5 4",
                                stroke_width: "1.25",
                            }
                            text {
                                x: "{pad_l + 4.0:.1}",
                                y: "{(avg_y - 5.0).max(pad_t + 8.0):.1}",
                                fill: "#2563eb",
                                font_size: "9.5",
                                font_weight: "700",
                                "Avg {format_compact(avg_eggs_per_day.round() as i64)}"
                            }
                        }

                        // Bars Mode
                        if chart_mode == ChartMode::Bars {
                            for (i, p) in trend.iter().enumerate() {
                                {
                                    let cx = pad_l + (i as f64 + 0.5) * slot_w;
                                    let bx = cx - bar_w / 2.0;
                                    let good_h = ((p.good_eggs as f64 / max_y) * plot_h).max(0.0);
                                    let bad_h = ((p.bad_eggs as f64 / max_y) * plot_h).max(0.0);
                                    let total_h = good_h + bad_h;
                                    let good_y = base_y - good_h;
                                    let bad_y = base_y - total_h;
                                    let is_selected = readout_idx == Some(i);
                                    let is_dimmed = active_idx.is_some() && !is_selected;
                                    let is_anchor = timeframe == Timeframe::Daily && p.key == anchor_key;
                                    let bar_opacity = if is_dimmed {
                                        "0.42"
                                    } else {
                                        "1"
                                    };
                                    rsx! {
                                        g { key: "bar-{p.key}",
                                            if is_selected {
                                                rect {
                                                    x: "{pad_l + i as f64 * slot_w + 1.0:.1}",
                                                    y: "{pad_t:.1}",
                                                    width: "{(slot_w - 2.0).max(2.0):.1}",
                                                    height: "{plot_h:.1}",
                                                    rx: "6",
                                                    fill: "#f59e0b",
                                                    fill_opacity: "0.08",
                                                }
                                            }
                                            if p.good_eggs > 0 {
                                                rect {
                                                    class: Styles::bar_rect,
                                                    x: "{bx:.1}",
                                                    y: "{good_y:.1}",
                                                    width: "{bar_w:.1}",
                                                    height: "{good_h.max(2.0):.1}",
                                                    rx: if p.bad_eggs > 0 { "0" } else { "4" },
                                                    fill: if is_anchor { "#b45309" } else { "url(#bar_good_grad)" },
                                                    opacity: "{bar_opacity}",
                                                }
                                            }
                                            if p.bad_eggs > 0 {
                                                rect {
                                                    class: Styles::bar_rect,
                                                    x: "{bx:.1}",
                                                    y: "{bad_y:.1}",
                                                    width: "{bar_w:.1}",
                                                    height: "{bad_h.max(2.0):.1}",
                                                    rx: "3",
                                                    fill: "#e11d48",
                                                    opacity: "{bar_opacity}",
                                                }
                                            }
                                            if p.total_eggs == 0 {
                                                rect {
                                                    x: "{bx:.1}",
                                                    y: "{base_y - 2.0:.1}",
                                                    width: "{bar_w:.1}",
                                                    height: "2",
                                                    rx: "1",
                                                    fill: "currentColor",
                                                    fill_opacity: "0.14",
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        } else {
                            // Area Mode
                            path {
                                d: "{good_area_d}",
                                fill: "url(#area_eggs_grad)",
                            }
                            path {
                                d: "{total_line_d}",
                                fill: "none",
                                stroke: "#d97706",
                                stroke_width: "2.5",
                                stroke_linecap: "round",
                                stroke_linejoin: "round",
                            }
                            for (i, p) in trend.iter().enumerate() {
                                {
                                    let cx = pad_l + (i as f64 + 0.5) * slot_w;
                                    let ty = y_for_eggs(p.total_eggs as f64);
                                    let is_selected = readout_idx == Some(i);
                                    rsx! {
                                        if p.total_eggs > 0 || is_selected {
                                            circle {
                                                key: "pt-{p.key}",
                                                cx: "{cx:.1}",
                                                cy: "{ty:.1}",
                                                r: if is_selected { "5" } else { "3" },
                                                fill: "#d97706",
                                                stroke: "#ffffff",
                                                stroke_width: if is_selected { "2" } else { "1" },
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Yield % Overlay Line
                        if show_yield && has_yield_line {
                            path {
                                d: "{yield_line_d}",
                                fill: "none",
                                stroke: "#10b981",
                                stroke_width: "2",
                                stroke_linecap: "round",
                                stroke_linejoin: "round",
                            }
                            for (i, p) in trend.iter().enumerate() {
                                {
                                    let cx = pad_l + (i as f64 + 0.5) * slot_w;
                                    let yy = y_for_yield(p.avg_yield_pct);
                                    let is_selected = readout_idx == Some(i);
                                    rsx! {
                                        if p.avg_yield_pct > 0.0 && (is_selected || trend.len() <= 16) {
                                            circle {
                                                key: "ypt-{p.key}",
                                                cx: "{cx:.1}",
                                                cy: "{yy:.1}",
                                                r: if is_selected { "4.2" } else { "2.5" },
                                                fill: "#10b981",
                                                stroke: "#ffffff",
                                                stroke_width: "1.2",
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // X-Axis Labels + Full-Height Interactive Hit Areas
                        for (i, p) in trend.iter().enumerate() {
                            {
                                let cx = pad_l + (i as f64 + 0.5) * slot_w;
                                let show_lbl = i % label_step == 0 || i + 1 == trend.len();
                                let is_selected = readout_idx == Some(i);
                                rsx! {
                                    g { key: "hit-{p.key}",
                                        if show_lbl {
                                            text {
                                                x: "{cx:.1}",
                                                y: "{svg_h - 10.0:.1}",
                                                text_anchor: "middle",
                                                fill: "currentColor",
                                                fill_opacity: if is_selected { "0.95" } else { "0.52" },
                                                font_size: "10.5",
                                                font_weight: if is_selected { "700" } else { "500" },
                                                "{p.short_label}"
                                            }
                                        }
                                        rect {
                                            class: Styles::bar_hit,
                                            x: "{pad_l + i as f64 * slot_w:.1}",
                                            y: "{pad_t:.1}",
                                            width: "{slot_w:.1}",
                                            height: "{plot_h + pad_b:.1}",
                                            fill: "transparent",
                                            onmouseenter: move |_| on_select_idx.call(Some(i)),
                                            onclick: move |_| on_select_idx.call(Some(i)),
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Legend Row
                div { class: Styles::chart_legend,
                    div { class: Styles::legend_items,
                        span { class: Styles::legend_item,
                            span { class: Styles::dot, style: "background: #f59e0b;" }
                            "Good Eggs"
                        }
                        span { class: Styles::legend_item,
                            span { class: Styles::dot, style: "background: #e11d48;" }
                            "Broken / Dirty"
                        }
                        if show_yield {
                            span { class: Styles::legend_item,
                                span { class: Styles::dot, style: "background: #10b981;" }
                                "Laying Yield %"
                            }
                        }
                        if show_avg_line {
                            span { class: Styles::legend_item,
                                span { class: Styles::dot, style: "background: #2563eb;" }
                                "Daily Avg"
                            }
                        }
                    }
                    span { "{trend.len()} intervals plotted" }
                }
            }
        }
    }
}

#[component]
fn QualityDonutChart(kpis: PeriodKpis) -> Element {
    let good_trays = kpis.good_trays.max(0.0);
    let broken_trays = kpis.broken_trays.max(0.0);
    let dirty_reg = kpis.dirty_reg_trays.max(0.0);
    let dirty_large = kpis.dirty_large_trays.max(0.0);
    let total = (good_trays + broken_trays + dirty_reg + dirty_large).max(0.0001);

    let radius = 64.0f64;
    let circumference = 2.0 * std::f64::consts::PI * radius;

    let segments = [
        ("Good Grade-A", good_trays, "#059669"),
        ("Broken Trays", broken_trays, "#e11d48"),
        ("Dirty Regular", dirty_reg, "#f59e0b"),
        ("Dirty Large", dirty_large, "#ea580c"),
    ];

    let mut offset = 0.0f64;
    let mut rendered: Vec<(&'static str, f64, &'static str, f64, f64)> = Vec::new();
    for (label, trays, color) in segments {
        let frac = (trays / total).clamp(0.0, 1.0);
        let dash = frac * circumference;
        rendered.push((label, trays, color, dash, -offset));
        offset += dash;
    }

    rsx! {
        div { class: Styles::panel,
            div { class: Styles::panel_header,
                div {
                    h2 { class: Styles::panel_title, "Quality & Defect Mix" }
                    p { class: Styles::panel_sub, "Breakdown across {format_trays(kpis.total_trays)} total trays" }
                }
            }
            div { class: Styles::panel_body,
                div { class: Styles::donut_wrap,
                    div { class: Styles::donut_svg_box,
                        svg {
                            view_box: "0 0 160 160",
                            width: "180",
                            height: "180",
                            xmlns: "http://www.w3.org/2000/svg",
                            circle {
                                cx: "80",
                                cy: "80",
                                r: "{radius}",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_opacity: "0.08",
                                stroke_width: "18",
                            }
                            for (label, trays, color, dash, dash_offset) in rendered.iter() {
                                if *trays > 0.0 {
                                    circle {
                                        key: "{label}",
                                        cx: "80",
                                        cy: "80",
                                        r: "{radius}",
                                        fill: "none",
                                        stroke: "{color}",
                                        stroke_width: "18",
                                        stroke_dasharray: "{dash:.2} {circumference:.2}",
                                        stroke_dashoffset: "{dash_offset:.2}",
                                        transform: "rotate(-90 80 80)",
                                    }
                                }
                            }
                        }
                        div { class: Styles::donut_center,
                            span { class: Styles::donut_center_val, "{kpis.good_rate_pct:.1}%" }
                            span { class: Styles::donut_center_lbl, "Grade A" }
                        }
                    }

                    div { class: Styles::donut_legend_list,
                        for (label, trays, color) in segments {
                            {
                                let pct = (trays / total) * 100.0;
                                let eggs = (trays * 30.0).round() as i64;
                                rsx! {
                                    div {
                                        key: "leg-{label}",
                                        class: Styles::donut_legend_row,
                                        div { class: Styles::donut_row_left,
                                            span { class: Styles::dot, style: "background: {color};" }
                                            span { "{label}" }
                                        }
                                        div { class: Styles::donut_row_right,
                                            span { "{format_trays(trays)} tr" }
                                            span { class: Styles::donut_row_sub, "{pct:.1}% · {format_int(eggs)}" }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    if kpis.custom_summary_days > 0 {
                        div { class: Styles::custom_note,
                            {
                                let unit = if kpis.custom_summary_days == 1 { "day" } else { "days" };
                                format!(
                                    "Custom daily summary totals saved for {} {}: Broken {} · Dirty Reg {} · Dirty Large {} trays.",
                                    kpis.custom_summary_days,
                                    unit,
                                    format_trays(kpis.custom_broken_trays),
                                    format_trays(kpis.custom_dirty_reg_trays),
                                    format_trays(kpis.custom_dirty_large_trays),
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn BatchLeaderboard(
    batches: Vec<BatchStat>,
    selected_batch: Option<String>,
    on_select: EventHandler<String>,
) -> Element {
    rsx! {
        div { class: Styles::panel,
            div { class: Styles::panel_header,
                div {
                    h2 { class: Styles::panel_title, "Batch Performance" }
                    p { class: Styles::panel_sub, "Click any batch to focus the dashboard on it" }
                }
            }
            div { class: Styles::panel_body,
                if batches.is_empty() {
                    p { class: Styles::panel_sub, "No batch data in this timeframe." }
                } else {
                    div { class: Styles::batch_list,
                        for (idx, b) in batches.iter().enumerate() {
                            {
                                let b_name = b.name.clone();
                                let is_sel = selected_batch
                                    .as_deref()
                                    .map_or(false, |sb| sb.eq_ignore_ascii_case(&b_name));
                                let (y_lbl, y_kind) = yield_badge_meta(b.avg_yield_pct);
                                let y_cls = yield_badge_class(y_kind);
                                let rank = idx + 1;
                                rsx! {
                                    button {
                                        key: "{b.name}",
                                        r#type: "button",
                                        class: if is_sel {
                                            format!("{} {}", Styles::batch_row, Styles::batch_row_selected)
                                        } else {
                                            Styles::batch_row.to_string()
                                        },
                                        onclick: move |_| on_select.call(b_name.clone()),
                                        div { class: Styles::batch_row_top,
                                            div { class: Styles::batch_name_group,
                                                span {
                                                    class: if rank == 1 {
                                                        format!("{} {}", Styles::rank_num, Styles::rank_first)
                                                    } else {
                                                        Styles::rank_num.to_string()
                                                    },
                                                    "{rank}"
                                                }
                                                span { class: Styles::batch_name, "{b.name}" }
                                                if b.avg_yield_pct > 0.0 {
                                                    span { class: y_cls, "{b.avg_yield_pct:.1}% · {y_lbl}" }
                                                }
                                            }
                                            span { class: Styles::batch_eggs, "{format_int(b.total_eggs)} eggs" }
                                        }
                                        div { class: Styles::share_track,
                                            div {
                                                class: Styles::share_fill,
                                                style: "width: {b.share_pct.clamp(2.0, 100.0):.1}%;",
                                            }
                                        }
                                        div { class: Styles::batch_meta_row,
                                            span { "{b.share_pct:.1}% share · {format_int(b.avg_per_day.round() as i64)}/day" }
                                            span { "Quality {b.quality_pct:.1}% · {format_trays(b.total_trays)} tr" }
                                            if b.mortality > 0 {
                                                span { "Mort: {b.mortality}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn RecentSnapshotTable(
    rows: Vec<DailySnapshotRow>,
    on_open_production: EventHandler<()>,
) -> Element {
    rsx! {
        div { class: Styles::panel,
            div { class: Styles::panel_header,
                div {
                    h2 { class: Styles::panel_title, "Daily Log Snapshot" }
                    p { class: Styles::panel_sub,
                        {
                            let unit = if rows.len() == 1 { "day" } else { "days" };
                            format!("Latest {} logged {} in selected view", rows.len(), unit)
                        }
                    }
                }
                button {
                    r#type: "button",
                    class: Styles::link_btn,
                    onclick: move |_| on_open_production.call(()),
                    "Full Production Log →"
                }
            }
            div { class: Styles::panel_body,
                div { class: Styles::table_wrap,
                    table { class: Styles::table,
                        thead {
                            tr {
                                th { "Date" }
                                th { class: Styles::num_right, "Batches" }
                                th { class: Styles::num_right, "Total Eggs" }
                                th { class: Styles::num_right, "Good Trays" }
                                th { class: Styles::num_right, "Defects" }
                                th { class: Styles::num_right, "Yield" }
                            }
                        }
                        tbody {
                            for row in rows.iter() {
                                {
                                    let defect_trays = row.broken_trays + row.dirty_reg_trays + row.dirty_large_trays;
                                    let (_, y_kind) = yield_badge_meta(row.avg_yield_pct);
                                    let y_cls = yield_badge_class(y_kind);
                                    rsx! {
                                        tr { key: "{row.date}",
                                            td {
                                                strong { "{row.display_date}" }
                                                if row.has_custom_summary {
                                                    span { title: "Has saved custom daily summary totals", " *" }
                                                }
                                            }
                                            td { class: Styles::num_right, "{row.batch_count}" }
                                            td { class: Styles::num_right,
                                                strong { "{format_int(row.total_eggs)}" }
                                            }
                                            td { class: Styles::num_right, "{format_trays(row.good_trays)}" }
                                            td { class: Styles::num_right, "{format_trays(defect_trays)} tr" }
                                            td { class: Styles::num_right,
                                                if row.avg_yield_pct > 0.0 {
                                                    span { class: y_cls, "{row.avg_yield_pct:.1}%" }
                                                } else {
                                                    span { "—" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
