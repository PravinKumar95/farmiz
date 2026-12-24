use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, Duration, NaiveDate};

use crate::models::{DailyProduction, DailySummaryTotals};
use crate::screens::production::{
    record_bad_eggs, record_good_eggs, record_good_trays, record_total_eggs,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timeframe {
    Daily,
    Weekly,
    Monthly,
    All,
}

impl Timeframe {
    pub const ALL_VARIANTS: [Timeframe; 4] = [
        Timeframe::Daily,
        Timeframe::Weekly,
        Timeframe::Monthly,
        Timeframe::All,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Timeframe::Daily => "Daily",
            Timeframe::Weekly => "Weekly",
            Timeframe::Monthly => "Monthly",
            Timeframe::All => "All",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartGranularity {
    Daily,
    Weekly,
    Monthly,
}

impl ChartGranularity {
    pub const ALL_VARIANTS: [ChartGranularity; 3] = [
        ChartGranularity::Daily,
        ChartGranularity::Weekly,
        ChartGranularity::Monthly,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ChartGranularity::Daily => "Day",
            ChartGranularity::Weekly => "Week",
            ChartGranularity::Monthly => "Month",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeriodWindow {
    pub start: Option<NaiveDate>,
    pub end: Option<NaiveDate>,
    pub prev_start: Option<NaiveDate>,
    pub prev_end: Option<NaiveDate>,
    pub label: String,
    pub prev_label: String,
}

impl PeriodWindow {
    pub fn contains(&self, date: NaiveDate) -> bool {
        if let Some(s) = self.start {
            if date < s {
                return false;
            }
        }
        if let Some(e) = self.end {
            if date > e {
                return false;
            }
        }
        true
    }

    pub fn prev_contains(&self, date: NaiveDate) -> bool {
        match (self.prev_start, self.prev_end) {
            (Some(s), Some(e)) => date >= s && date <= e,
            _ => false,
        }
    }

    pub fn has_prev(&self) -> bool {
        self.prev_start.is_some() && self.prev_end.is_some()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrendPoint {
    pub key: String,
    pub short_label: String,
    pub full_label: String,
    pub good_eggs: i64,
    pub bad_eggs: i64,
    pub total_eggs: i64,
    pub good_trays: f64,
    pub total_trays: f64,
    pub broken_trays: f64,
    pub dirty_reg_trays: f64,
    pub dirty_large_trays: f64,
    pub avg_yield_pct: f64,
    pub mortality: i64,
    pub entry_count: usize,
    pub is_day_bucket: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchStat {
    pub name: String,
    pub total_eggs: i64,
    pub good_eggs: i64,
    pub bad_eggs: i64,
    pub total_trays: f64,
    pub broken_trays: f64,
    pub dirty_trays: f64,
    pub share_pct: f64,
    pub active_days: usize,
    pub avg_per_day: f64,
    pub avg_yield_pct: f64,
    pub quality_pct: f64,
    pub mortality: i64,
    pub latest_flock: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DailySnapshotRow {
    pub date: String,
    pub display_date: String,
    pub batch_count: usize,
    pub good_trays: f64,
    pub good_eggs: i64,
    pub bad_eggs: i64,
    pub total_eggs: i64,
    pub broken_trays: f64,
    pub dirty_reg_trays: f64,
    pub dirty_large_trays: f64,
    pub avg_yield_pct: f64,
    pub stock_trays: f64,
    pub mortality: i64,
    pub has_custom_summary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsightTone {
    Positive,
    Neutral,
    Warning,
    Alert,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InsightItem {
    pub tone: InsightTone,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeriodKpis {
    pub total_eggs: i64,
    pub good_eggs: i64,
    pub bad_eggs: i64,
    pub good_trays: f64,
    pub total_trays: f64,
    pub broken_trays: f64,
    pub dirty_reg_trays: f64,
    pub dirty_large_trays: f64,
    pub good_rate_pct: f64,
    pub active_days: usize,
    pub entry_count: usize,
    pub avg_eggs_per_day: f64,
    pub avg_yield_pct: f64,
    pub latest_flock_total: i64,
    pub latest_stock_trays: f64,
    pub total_mortality: i64,
    pub total_culls: i64,
    pub mortality_rate_pct: f64,
    pub peak_day: Option<(String, i64)>,
    pub low_day: Option<(String, i64)>,
    // Period-over-period comparisons (None when All timeframe or no prior data)
    pub total_eggs_delta_pct: Option<f64>,
    pub avg_per_day_delta_pct: Option<f64>,
    pub good_rate_delta_pts: Option<f64>,
    pub yield_delta_pts: Option<f64>,
    pub mortality_delta: Option<i64>,
    // Custom daily summary overrides count in period
    pub custom_summary_days: usize,
    pub custom_broken_trays: f64,
    pub custom_dirty_reg_trays: f64,
    pub custom_dirty_large_trays: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DashboardAnalytics {
    pub window: PeriodWindow,
    pub effective_granularity: ChartGranularity,
    pub all_batches: Vec<String>,
    pub latest_date_overall: Option<NaiveDate>,
    pub earliest_date_overall: Option<NaiveDate>,
    pub kpis: PeriodKpis,
    pub trend: Vec<TrendPoint>,
    pub sparkline_eggs: Vec<f64>,
    pub sparkline_yield: Vec<f64>,
    pub batch_stats: Vec<BatchStat>,
    pub recent_days: Vec<DailySnapshotRow>,
    pub insights: Vec<InsightItem>,
}

pub fn parse_record_date(date_str: &str) -> Option<NaiveDate> {
    let trimmed = date_str.trim();
    if trimmed.len() >= 10 {
        NaiveDate::parse_from_str(&trimmed[..10], "%Y-%m-%d").ok()
    } else {
        NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").ok()
    }
}

pub fn shift_month(date: NaiveDate, delta_months: i32) -> NaiveDate {
    let total_months = date.year() * 12 + (date.month() as i32 - 1) + delta_months;
    let new_year = total_months.div_euclid(12);
    let new_month = (total_months.rem_euclid(12) + 1) as u32;
    NaiveDate::from_ymd_opt(new_year, new_month, 1).unwrap_or(date)
}

pub fn last_day_of_month(year: i32, month: u32) -> NaiveDate {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let first_next = NaiveDate::from_ymd_opt(next_year, next_month, 1)
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(year, month, 28).unwrap());
    first_next - Duration::days(1)
}

pub fn shift_anchor(timeframe: Timeframe, anchor: NaiveDate, direction: i32) -> NaiveDate {
    match timeframe {
        Timeframe::Daily => anchor + Duration::days(direction as i64),
        Timeframe::Weekly => anchor + Duration::days((direction * 7) as i64),
        Timeframe::Monthly => shift_month(anchor, direction),
        Timeframe::All => anchor,
    }
}

pub fn period_window(timeframe: Timeframe, anchor: NaiveDate) -> PeriodWindow {
    match timeframe {
        Timeframe::Daily => {
            let prev = anchor - Duration::days(1);
            PeriodWindow {
                start: Some(anchor),
                end: Some(anchor),
                prev_start: Some(prev),
                prev_end: Some(prev),
                label: anchor.format("%a, %b %-d, %Y").to_string(),
                prev_label: format!("vs {}", prev.format("%b %-d")),
            }
        }
        Timeframe::Weekly => {
            let start = anchor - Duration::days(6);
            let prev_end = start - Duration::days(1);
            let prev_start = prev_end - Duration::days(6);
            let label = if start.year() == anchor.year() {
                if start.month() == anchor.month() {
                    format!(
                        "{} – {}, {}",
                        start.format("%b %-d"),
                        anchor.format("%-d"),
                        anchor.year()
                    )
                } else {
                    format!(
                        "{} – {}, {}",
                        start.format("%b %-d"),
                        anchor.format("%b %-d"),
                        anchor.year()
                    )
                }
            } else {
                format!(
                    "{} – {}",
                    start.format("%b %-d, %Y"),
                    anchor.format("%b %-d, %Y")
                )
            };
            PeriodWindow {
                start: Some(start),
                end: Some(anchor),
                prev_start: Some(prev_start),
                prev_end: Some(prev_end),
                label,
                prev_label: "vs prior 7d".to_string(),
            }
        }
        Timeframe::Monthly => {
            let start = NaiveDate::from_ymd_opt(anchor.year(), anchor.month(), 1).unwrap_or(anchor);
            let end = last_day_of_month(anchor.year(), anchor.month());
            let prev_start = shift_month(start, -1);
            let prev_end = last_day_of_month(prev_start.year(), prev_start.month());
            PeriodWindow {
                start: Some(start),
                end: Some(end),
                prev_start: Some(prev_start),
                prev_end: Some(prev_end),
                label: start.format("%B %Y").to_string(),
                prev_label: format!("vs {}", prev_start.format("%b %Y")),
            }
        }
        Timeframe::All => PeriodWindow {
            start: None,
            end: None,
            prev_start: None,
            prev_end: None,
            label: "All Time".to_string(),
            prev_label: "full history".to_string(),
        },
    }
}

fn delta_pct(current: f64, previous: f64) -> Option<f64> {
    if previous > 0.0 {
        Some(((current - previous) / previous) * 100.0)
    } else {
        None
    }
}

fn delta_pts(current: f64, previous: f64) -> Option<f64> {
    if previous > 0.0 {
        Some(current - previous)
    } else {
        None
    }
}

fn calc_avg_yield(records: &[&DailyProduction]) -> f64 {
    let mut sum = 0.0;
    let mut count = 0usize;
    for r in records {
        if r.production_percentage > 0.0 {
            sum += r.production_percentage;
            count += 1;
        }
    }
    if count > 0 {
        sum / (count as f64)
    } else {
        0.0
    }
}

fn aggregate_period_basics(records: &[&DailyProduction]) -> (i64, i64, usize, f64, f64, i64) {
    let mut total_eggs = 0i64;
    let mut good_eggs = 0i64;
    let mut mortality = 0i64;
    let mut dates: Vec<&str> = Vec::new();
    for r in records {
        total_eggs += record_total_eggs(r) as i64;
        good_eggs += record_good_eggs(r) as i64;
        mortality += r.mortality_count as i64;
        let d = r.date.as_str();
        if !dates.contains(&d) {
            dates.push(d);
        }
    }
    let active_days = dates.len();
    let avg_per_day = if active_days > 0 {
        total_eggs as f64 / active_days as f64
    } else {
        0.0
    };
    let avg_yield = calc_avg_yield(records);
    (total_eggs, good_eggs, active_days, avg_per_day, avg_yield, mortality)
}

fn build_trend_point(
    key: String,
    short_label: String,
    full_label: String,
    entries: &[&DailyProduction],
    is_day_bucket: bool,
) -> TrendPoint {
    let mut good_eggs = 0i64;
    let mut bad_eggs = 0i64;
    let mut total_eggs = 0i64;
    let mut good_trays = 0.0;
    let mut broken_trays = 0.0;
    let mut dirty_reg_trays = 0.0;
    let mut dirty_large_trays = 0.0;
    let mut mortality = 0i64;
    let mut yield_sum = 0.0;
    let mut yield_count = 0usize;

    for r in entries {
        let g = record_good_eggs(r) as i64;
        let b = record_bad_eggs(r) as i64;
        good_eggs += g;
        bad_eggs += b;
        total_eggs += g + b;
        good_trays += record_good_trays(r);
        broken_trays += r.egg_count_damaged;
        dirty_reg_trays += r.dirty_cat1;
        dirty_large_trays += r.dirty_cat2;
        mortality += r.mortality_count as i64;
        if r.production_percentage > 0.0 {
            yield_sum += r.production_percentage;
            yield_count += 1;
        }
    }

    let total_trays = good_trays + broken_trays + dirty_reg_trays + dirty_large_trays;
    let avg_yield_pct = if yield_count > 0 {
        yield_sum / (yield_count as f64)
    } else {
        0.0
    };

    TrendPoint {
        key,
        short_label,
        full_label,
        good_eggs,
        bad_eggs,
        total_eggs,
        good_trays,
        total_trays,
        broken_trays,
        dirty_reg_trays,
        dirty_large_trays,
        avg_yield_pct,
        mortality,
        entry_count: entries.len(),
        is_day_bucket,
    }
}

fn auto_granularity(timeframe: Timeframe, dates: &[NaiveDate]) -> ChartGranularity {
    match timeframe {
        Timeframe::Daily => ChartGranularity::Daily,
        Timeframe::Weekly => ChartGranularity::Daily,
        Timeframe::Monthly => ChartGranularity::Daily,
        Timeframe::All => {
            if let (Some(first), Some(last)) = (dates.first(), dates.last()) {
                let span_days = (*last - *first).num_days();
                if span_days <= 45 {
                    ChartGranularity::Daily
                } else if span_days <= 180 {
                    ChartGranularity::Weekly
                } else {
                    ChartGranularity::Monthly
                }
            } else {
                ChartGranularity::Daily
            }
        }
    }
}

pub fn compute_analytics(
    all_records: &[DailyProduction],
    summary_totals: &[DailySummaryTotals],
    timeframe: Timeframe,
    anchor: NaiveDate,
    today: NaiveDate,
    selected_batch: Option<&str>,
    granularity_override: Option<ChartGranularity>,
) -> DashboardAnalytics {
    let window = period_window(timeframe, anchor);

    // Build complete sorted batch list
    let mut all_batches: Vec<String> = Vec::new();
    for r in all_records {
        let trimmed = r.shed_name.trim();
        if !trimmed.is_empty() && !all_batches.iter().any(|b| b.eq_ignore_ascii_case(trimmed)) {
            all_batches.push(trimmed.to_string());
        }
    }
    all_batches.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));

    // Summary overrides lookup map
    let summary_map: HashMap<&str, &DailySummaryTotals> = summary_totals
        .iter()
        .map(|s| (s.date.trim(), s))
        .collect();

    // Parse dates once
    let parsed_all: Vec<(NaiveDate, &DailyProduction)> = all_records
        .iter()
        .filter_map(|r| parse_record_date(&r.date).map(|d| (d, r)))
        .collect();

    // Filter by selected batch for primary KPIs & trend
    let batch_matches = |r: &DailyProduction| -> bool {
        match selected_batch {
            Some(b) if !b.trim().is_empty() => r.shed_name.eq_ignore_ascii_case(b.trim()),
            _ => true,
        }
    };

    let mut earliest_date_overall: Option<NaiveDate> = None;
    let mut latest_date_overall: Option<NaiveDate> = None;
    for &(d, r) in &parsed_all {
        if batch_matches(r) {
            earliest_date_overall = Some(earliest_date_overall.map_or(d, |cur| cur.min(d)));
            latest_date_overall = Some(latest_date_overall.map_or(d, |cur| cur.max(d)));
        }
    }

    // Current period records (batch-filtered)
    let current_dated: Vec<(NaiveDate, &DailyProduction)> = parsed_all
        .iter()
        .copied()
        .filter(|&(d, r)| batch_matches(r) && window.contains(d))
        .collect();
    let current_recs: Vec<&DailyProduction> = current_dated.iter().map(|&(_, r)| r).collect();

    // Current period records (ALL batches, for Batch Leaderboard)
    let current_all_batches: Vec<(NaiveDate, &DailyProduction)> = parsed_all
        .iter()
        .copied()
        .filter(|&(d, _)| window.contains(d))
        .collect();

    // Previous period records (batch-filtered)
    let prev_recs: Vec<&DailyProduction> = if window.has_prev() {
        parsed_all
            .iter()
            .filter(|&&(d, r)| batch_matches(r) && window.prev_contains(d))
            .map(|&(_, r)| r)
            .collect()
    } else {
        Vec::new()
    };

    // Group current records by date
    let mut by_date: BTreeMap<NaiveDate, Vec<&DailyProduction>> = BTreeMap::new();
    for &(d, r) in &current_dated {
        by_date.entry(d).or_default().push(r);
    }

    // Aggregate current KPIs
    let mut total_eggs = 0i64;
    let mut good_eggs = 0i64;
    let mut bad_eggs = 0i64;
    let mut good_trays = 0.0;
    let mut broken_trays = 0.0;
    let mut dirty_reg_trays = 0.0;
    let mut dirty_large_trays = 0.0;
    let mut total_mortality = 0i64;
    let mut total_culls = 0i64;

    for r in &current_recs {
        let g = record_good_eggs(r) as i64;
        let b = record_bad_eggs(r) as i64;
        good_eggs += g;
        bad_eggs += b;
        total_eggs += g + b;
        good_trays += record_good_trays(r);
        broken_trays += r.egg_count_damaged;
        dirty_reg_trays += r.dirty_cat1;
        dirty_large_trays += r.dirty_cat2;
        total_mortality += r.mortality_count as i64;
        total_culls += r.cull_count as i64;
    }

    let total_trays = good_trays + broken_trays + dirty_reg_trays + dirty_large_trays;
    let good_rate_pct = if total_eggs > 0 {
        (good_eggs as f64 / total_eggs as f64) * 100.0
    } else {
        0.0
    };
    let active_days = by_date.len();
    let avg_eggs_per_day = if active_days > 0 {
        total_eggs as f64 / active_days as f64
    } else {
        0.0
    };
    let avg_yield_pct = calc_avg_yield(&current_recs);

    // Peak and lowest day within current period
    let mut peak_day: Option<(String, i64)> = None;
    let mut low_day: Option<(String, i64)> = None;
    for (d, entries) in &by_date {
        let day_eggs: i64 = entries.iter().map(|r| record_total_eggs(r) as i64).sum();
        let d_str = d.format("%Y-%m-%d").to_string();
        if peak_day.as_ref().map_or(true, |(_, max_e)| day_eggs > *max_e) {
            peak_day = Some((d_str.clone(), day_eggs));
        }
        if low_day.as_ref().map_or(true, |(_, min_e)| day_eggs < *min_e) {
            low_day = Some((d_str, day_eggs));
        }
    }

    // Latest flock size across matching batches up to window end
    let mut latest_flock_by_batch: HashMap<String, (NaiveDate, i64)> = HashMap::new();
    for &(d, r) in &parsed_all {
        if !batch_matches(r) || r.flock_size <= 0 {
            continue;
        }
        if let Some(end) = window.end {
            if d > end {
                continue;
            }
        }
        let key = r.shed_name.trim().to_lowercase();
        if latest_flock_by_batch
            .get(&key)
            .map_or(true, |(prev_d, _)| d >= *prev_d)
        {
            latest_flock_by_batch.insert(key, (d, r.flock_size as i64));
        }
    }
    let latest_flock_total: i64 = latest_flock_by_batch.values().map(|&(_, f)| f).sum();

    // Latest stock in trays from most recent date in current period
    let latest_stock_trays: f64 = by_date
        .iter()
        .next_back()
        .map(|(_, entries)| entries.iter().map(|r| r.stock_in_trays).sum())
        .unwrap_or(0.0);

    let mortality_rate_pct = if latest_flock_total + total_mortality > 0 {
        (total_mortality as f64 / (latest_flock_total + total_mortality) as f64) * 100.0
    } else {
        0.0
    };

    // Previous period deltas
    let (prev_total, _prev_good, _prev_days, prev_avg_day, prev_yield, prev_mort) =
        aggregate_period_basics(&prev_recs);
    let prev_good_rate = if prev_total > 0 {
        (_prev_good as f64 / prev_total as f64) * 100.0
    } else {
        0.0
    };

    let (
        total_eggs_delta_pct,
        avg_per_day_delta_pct,
        good_rate_delta_pts,
        yield_delta_pts,
        mortality_delta,
    ) = if window.has_prev() && !prev_recs.is_empty() {
        (
            delta_pct(total_eggs as f64, prev_total as f64),
            delta_pct(avg_eggs_per_day, prev_avg_day),
            delta_pts(good_rate_pct, prev_good_rate),
            delta_pts(avg_yield_pct, prev_yield),
            Some(total_mortality - prev_mort),
        )
    } else {
        (None, None, None, None, None)
    };

    // Aggregate custom daily summary totals present in the period
    let mut custom_summary_days = 0usize;
    let mut custom_broken_trays = 0.0;
    let mut custom_dirty_reg_trays = 0.0;
    let mut custom_dirty_large_trays = 0.0;
    for d in by_date.keys() {
        let key = d.format("%Y-%m-%d").to_string();
        if let Some(st) = summary_map.get(key.as_str()) {
            custom_summary_days += 1;
            custom_broken_trays += st.total_broken_trays;
            custom_dirty_reg_trays += st.total_dirty_reg_trays;
            custom_dirty_large_trays += st.total_dirty_large_trays;
        }
    }

    // Build Trend Series
    let date_keys: Vec<NaiveDate> = by_date.keys().copied().collect();
    let effective_granularity = if timeframe == Timeframe::All {
        granularity_override.unwrap_or_else(|| auto_granularity(timeframe, &date_keys))
    } else {
        ChartGranularity::Daily
    };

    let trend: Vec<TrendPoint> = match timeframe {
        Timeframe::Daily => {
            // Show 14-day rolling context trend ending at `anchor` for single-day mode
            let start = anchor - Duration::days(13);
            let mut ctx_map: BTreeMap<NaiveDate, Vec<&DailyProduction>> = BTreeMap::new();
            for &(d, r) in &parsed_all {
                if batch_matches(r) && d >= start && d <= anchor {
                    ctx_map.entry(d).or_default().push(r);
                }
            }
            let mut pts = Vec::with_capacity(14);
            for offset in 0..14 {
                let d = start + Duration::days(offset);
                let entries = ctx_map.get(&d).map(Vec::as_slice).unwrap_or(&[]);
                pts.push(build_trend_point(
                    d.format("%Y-%m-%d").to_string(),
                    d.format("%-d %b").to_string(),
                    d.format("%a, %b %-d, %Y").to_string(),
                    entries,
                    true,
                ));
            }
            pts
        }
        Timeframe::Weekly => {
            let start = window.start.unwrap_or(anchor - Duration::days(6));
            let mut pts = Vec::with_capacity(7);
            for offset in 0..7 {
                let d = start + Duration::days(offset);
                let entries = by_date.get(&d).map(Vec::as_slice).unwrap_or(&[]);
                pts.push(build_trend_point(
                    d.format("%Y-%m-%d").to_string(),
                    d.format("%a %-d").to_string(),
                    d.format("%a, %b %-d, %Y").to_string(),
                    entries,
                    true,
                ));
            }
            pts
        }
        Timeframe::Monthly => {
            let start = window.start.unwrap_or(anchor);
            let month_end = window.end.unwrap_or(anchor);
            let display_end = if anchor.year() == today.year() && anchor.month() == today.month() {
                let latest_in_month = date_keys.last().copied().unwrap_or(today);
                today.max(latest_in_month).min(month_end)
            } else {
                month_end
            };
            let days = (display_end - start).num_days().max(0);
            let mut pts = Vec::with_capacity((days + 1) as usize);
            for offset in 0..=days {
                let d = start + Duration::days(offset);
                let entries = by_date.get(&d).map(Vec::as_slice).unwrap_or(&[]);
                pts.push(build_trend_point(
                    d.format("%Y-%m-%d").to_string(),
                    d.format("%-d").to_string(),
                    d.format("%a, %b %-d, %Y").to_string(),
                    entries,
                    true,
                ));
            }
            pts
        }
        Timeframe::All => match effective_granularity {
            ChartGranularity::Daily => by_date
                .iter()
                .map(|(d, entries)| {
                    build_trend_point(
                        d.format("%Y-%m-%d").to_string(),
                        d.format("%-d %b").to_string(),
                        d.format("%a, %b %-d, %Y").to_string(),
                        entries,
                        true,
                    )
                })
                .collect(),
            ChartGranularity::Weekly => {
                let mut week_map: BTreeMap<NaiveDate, Vec<&DailyProduction>> = BTreeMap::new();
                for &(d, r) in &current_dated {
                    let days_from_mon = d.weekday().num_days_from_monday() as i64;
                    let monday = d - Duration::days(days_from_mon);
                    week_map.entry(monday).or_default().push(r);
                }
                week_map
                    .into_iter()
                    .map(|(monday, entries)| {
                        let sunday = monday + Duration::days(6);
                        build_trend_point(
                            monday.format("%Y-%m-%d").to_string(),
                            monday.format("%-d %b").to_string(),
                            format!("{} – {}", monday.format("%b %-d"), sunday.format("%b %-d, %Y")),
                            &entries,
                            false,
                        )
                    })
                    .collect()
            }
            ChartGranularity::Monthly => {
                let mut month_map: BTreeMap<(i32, u32), Vec<&DailyProduction>> = BTreeMap::new();
                for &(d, r) in &current_dated {
                    month_map.entry((d.year(), d.month())).or_default().push(r);
                }
                month_map
                    .into_iter()
                    .map(|((y, m), entries)| {
                        let first = NaiveDate::from_ymd_opt(y, m, 1).unwrap_or(today);
                        build_trend_point(
                            format!("{y:04}-{m:02}"),
                            first.format("%b '%y").to_string(),
                            first.format("%B %Y").to_string(),
                            &entries,
                            false,
                        )
                    })
                    .collect()
            }
        },
    };

    // Sparkline arrays (skip leading zero-only days only if there's data elsewhere)
    let sparkline_eggs: Vec<f64> = trend.iter().map(|p| p.total_eggs as f64).collect();
    let sparkline_yield: Vec<f64> = trend
        .iter()
        .filter(|p| p.avg_yield_pct > 0.0)
        .map(|p| p.avg_yield_pct)
        .collect();

    // Batch Leaderboard (always computed across ALL batches in period so switching is effortless)
    let mut batch_groups: BTreeMap<String, Vec<(NaiveDate, &DailyProduction)>> = BTreeMap::new();
    let mut all_batches_period_eggs = 0i64;
    for &(d, r) in &current_all_batches {
        let name = r.shed_name.trim().to_string();
        if name.is_empty() {
            continue;
        }
        all_batches_period_eggs += record_total_eggs(r) as i64;
        batch_groups.entry(name).or_default().push((d, r));
    }

    let mut batch_stats: Vec<BatchStat> = batch_groups
        .into_iter()
        .map(|(name, items)| {
            let mut b_total = 0i64;
            let mut b_good = 0i64;
            let mut b_bad = 0i64;
            let mut b_good_trays = 0.0;
            let mut b_broken = 0.0;
            let mut b_dirty = 0.0;
            let mut b_mort = 0i64;
            let mut b_days: Vec<NaiveDate> = Vec::new();
            let mut yield_sum = 0.0;
            let mut yield_cnt = 0usize;
            let mut latest_flock = 0i64;
            let mut latest_d: Option<NaiveDate> = None;

            for (d, r) in &items {
                let g = record_good_eggs(r) as i64;
                let b = record_bad_eggs(r) as i64;
                b_good += g;
                b_bad += b;
                b_total += g + b;
                b_good_trays += record_good_trays(r);
                b_broken += r.egg_count_damaged;
                b_dirty += r.dirty_cat1 + r.dirty_cat2;
                b_mort += r.mortality_count as i64;
                if !b_days.contains(d) {
                    b_days.push(*d);
                }
                if r.production_percentage > 0.0 {
                    yield_sum += r.production_percentage;
                    yield_cnt += 1;
                }
                if r.flock_size > 0 && latest_d.map_or(true, |ld| *d >= ld) {
                    latest_d = Some(*d);
                    latest_flock = r.flock_size as i64;
                }
            }

            let active_days = b_days.len();
            let avg_per_day = if active_days > 0 {
                b_total as f64 / active_days as f64
            } else {
                0.0
            };
            let share_pct = if all_batches_period_eggs > 0 {
                (b_total as f64 / all_batches_period_eggs as f64) * 100.0
            } else {
                0.0
            };
            let quality_pct = if b_total > 0 {
                (b_good as f64 / b_total as f64) * 100.0
            } else {
                0.0
            };
            let avg_yield_pct = if yield_cnt > 0 {
                yield_sum / (yield_cnt as f64)
            } else {
                0.0
            };

            BatchStat {
                name,
                total_eggs: b_total,
                good_eggs: b_good,
                bad_eggs: b_bad,
                total_trays: b_good_trays + b_broken + b_dirty,
                broken_trays: b_broken,
                dirty_trays: b_dirty,
                share_pct,
                active_days,
                avg_per_day,
                avg_yield_pct,
                quality_pct,
                mortality: b_mort,
                latest_flock,
            }
        })
        .collect();

    batch_stats.sort_by(|a, b| {
        b.total_eggs
            .cmp(&a.total_eggs)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    // Recent daily snapshot rows (descending, up to 10)
    let recent_days: Vec<DailySnapshotRow> = by_date
        .iter()
        .rev()
        .take(10)
        .map(|(d, entries)| {
            let date_str = d.format("%Y-%m-%d").to_string();
            let mut g_eggs = 0i64;
            let mut b_eggs = 0i64;
            let mut g_trays = 0.0;
            let mut brk = 0.0;
            let mut d1 = 0.0;
            let mut d2 = 0.0;
            let mut stock = 0.0;
            let mut mort = 0i64;
            let mut batches: Vec<String> = Vec::new();
            for r in entries {
                g_eggs += record_good_eggs(r) as i64;
                b_eggs += record_bad_eggs(r) as i64;
                g_trays += record_good_trays(r);
                brk += r.egg_count_damaged;
                d1 += r.dirty_cat1;
                d2 += r.dirty_cat2;
                stock += r.stock_in_trays;
                mort += r.mortality_count as i64;
                let bn = r.shed_name.trim().to_lowercase();
                if !batches.contains(&bn) {
                    batches.push(bn);
                }
            }
            DailySnapshotRow {
                display_date: d.format("%a, %b %-d").to_string(),
                has_custom_summary: summary_map.contains_key(date_str.as_str()),
                date: date_str,
                batch_count: batches.len(),
                good_trays: g_trays,
                good_eggs: g_eggs,
                bad_eggs: b_eggs,
                total_eggs: g_eggs + b_eggs,
                broken_trays: brk,
                dirty_reg_trays: d1,
                dirty_large_trays: d2,
                avg_yield_pct: calc_avg_yield(entries),
                stock_trays: stock,
                mortality: mort,
            }
        })
        .collect();

    // Generate smart operational insights
    let mut insights: Vec<InsightItem> = Vec::new();

    if total_eggs > 0 {
        if let Some(delta) = total_eggs_delta_pct {
            if delta >= 2.0 {
                insights.push(InsightItem {
                    tone: InsightTone::Positive,
                    title: format!("Output up {:.1}% {}", delta, window.prev_label),
                    detail: format!(
                        "{} eggs collected across {} active {}.",
                        format_int(total_eggs),
                        active_days,
                        if active_days == 1 { "day" } else { "days" }
                    ),
                });
            } else if delta <= -2.0 {
                insights.push(InsightItem {
                    tone: InsightTone::Warning,
                    title: format!("Output down {:.1}% {}", delta.abs(), window.prev_label),
                    detail: format!(
                        "Down from {} eggs. Review flock health or feed intake.",
                        format_int(prev_total)
                    ),
                });
            }
        }

        if selected_batch.is_none() {
            if let Some(top) = batch_stats.first() {
                if batch_stats.len() > 1 {
                    insights.push(InsightItem {
                        tone: InsightTone::Positive,
                        title: format!("{} leads production", top.name),
                        detail: format!(
                            "{:.1}% share ({} eggs) at {:.1}% laying yield.",
                            top.share_pct,
                            format_int(top.total_eggs),
                            top.avg_yield_pct
                        ),
                    });
                }
            }
        }

        if let Some((ref pd, pe)) = peak_day {
            if active_days > 1 {
                insights.push(InsightItem {
                    tone: InsightTone::Neutral,
                    title: format!("Peak day: {}", format_short_date(pd)),
                    detail: format!(
                        "{} eggs ({} trays) — {:.0}% above daily avg.",
                        format_int(pe),
                        format_trays(pe as f64 / 30.0),
                        if avg_eggs_per_day > 0.0 {
                            ((pe as f64 - avg_eggs_per_day) / avg_eggs_per_day) * 100.0
                        } else {
                            0.0
                        }
                    ),
                });
            }
        }

        let defect_rate = 100.0 - good_rate_pct;
        if defect_rate >= 5.0 {
            insights.push(InsightItem {
                tone: InsightTone::Alert,
                title: format!("Defect rate elevated at {:.1}%", defect_rate),
                detail: format!(
                    "{} broken + dirty trays ({} eggs) — inspect egg belts & shell quality.",
                    format_trays(broken_trays + dirty_reg_trays + dirty_large_trays),
                    format_int(bad_eggs)
                ),
            });
        } else if good_rate_pct >= 96.0 {
            insights.push(InsightItem {
                tone: InsightTone::Positive,
                title: format!("Strong grade-A quality ({:.1}%)", good_rate_pct),
                detail: format!(
                    "Only {} defect eggs across {} total trays.",
                    format_int(bad_eggs),
                    format_trays(total_trays)
                ),
            });
        }

        if total_mortality > 0 && mortality_rate_pct >= 0.5 {
            insights.push(InsightItem {
                tone: InsightTone::Warning,
                title: format!("Mortality check: {} birds", format_int(total_mortality)),
                detail: format!(
                    "{:.2}% of active flock in this period.",
                    mortality_rate_pct
                ),
            });
        }
    }

    DashboardAnalytics {
        window,
        effective_granularity,
        all_batches,
        latest_date_overall,
        earliest_date_overall,
        kpis: PeriodKpis {
            total_eggs,
            good_eggs,
            bad_eggs,
            good_trays,
            total_trays,
            broken_trays,
            dirty_reg_trays,
            dirty_large_trays,
            good_rate_pct,
            active_days,
            entry_count: current_recs.len(),
            avg_eggs_per_day,
            avg_yield_pct,
            latest_flock_total,
            latest_stock_trays,
            total_mortality,
            total_culls,
            mortality_rate_pct,
            peak_day,
            low_day,
            total_eggs_delta_pct,
            avg_per_day_delta_pct,
            good_rate_delta_pts,
            yield_delta_pts,
            mortality_delta,
            custom_summary_days,
            custom_broken_trays,
            custom_dirty_reg_trays,
            custom_dirty_large_trays,
        },
        trend,
        sparkline_eggs,
        sparkline_yield,
        batch_stats,
        recent_days,
        insights,
    }
}

pub fn format_int(value: i64) -> String {
    let neg = value < 0;
    let s = value.unsigned_abs().to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 1);
    if neg {
        out.push('-');
    }
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

pub fn format_compact(value: i64) -> String {
    let abs = value.unsigned_abs() as f64;
    let sign = if value < 0 { "-" } else { "" };
    if abs >= 1_000_000.0 {
        format!("{sign}{:.1}M", abs / 1_000_000.0)
    } else if abs >= 1_000.0 {
        let k = abs / 1_000.0;
        if (k.fract()).abs() < 0.05 {
            format!("{sign}{:.0}k", k)
        } else {
            format!("{sign}{:.1}k", k)
        }
    } else {
        format!("{value}")
    }
}

pub fn format_trays(val: f64) -> String {
    if val.abs() < 0.001 {
        "0".to_string()
    } else if (val.fract()).abs() < 0.05 {
        format!("{:.0}", val)
    } else {
        format!("{:.1}", val)
    }
}

pub fn format_short_date(date_str: &str) -> String {
    match parse_record_date(date_str) {
        Some(d) => d.format("%b %-d, %Y").to_string(),
        None => date_str.to_string(),
    }
}

pub fn yield_badge_meta(yield_pct: f64) -> (&'static str, &'static str) {
    if yield_pct >= 85.0 {
        ("Peak", "peak")
    } else if yield_pct >= 75.0 {
        ("Healthy", "healthy")
    } else if yield_pct >= 60.0 {
        ("Moderate", "moderate")
    } else if yield_pct > 0.0 {
        ("Watch", "low")
    } else {
        ("No data", "muted")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(
        id: &str,
        date: &str,
        shed: &str,
        good_eggs: i32,
        broken: f64,
        dirty1: f64,
        dirty2: f64,
        yield_pct: f64,
        flock: i32,
        mortality: i32,
        stock: f64,
    ) -> DailyProduction {
        DailyProduction {
            id: id.to_string(),
            date: date.to_string(),
            shed_name: shed.to_string(),
            total_trays: (good_eggs as f64) / 30.0 + broken + dirty1 + dirty2,
            egg_count_good: good_eggs,
            egg_count_damaged: broken,
            dirty_cat1: dirty1,
            dirty_cat2: dirty2,
            production_percentage: yield_pct,
            stock_in_trays: stock,
            mortality_count: mortality,
            cull_count: 0,
            feed_consumed_kg: 0.0,
            flock_size: flock,
            notes: None,
            user_id: None,
            created_at: None,
        }
    }

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn test_format_helpers() {
        assert_eq!(format_int(0), "0");
        assert_eq!(format_int(950), "950");
        assert_eq!(format_int(1234), "1,234");
        assert_eq!(format_int(48600), "48,600");
        assert_eq!(format_int(1250000), "1,250,000");
        assert_eq!(format_int(-4200), "-4,200");

        assert_eq!(format_compact(500), "500");
        assert_eq!(format_compact(1000), "1k");
        assert_eq!(format_compact(1450), "1.4k");
        assert_eq!(format_compact(48600), "48.6k");
        assert_eq!(format_compact(1500000), "1.5M");
    }

    #[test]
    fn test_period_windows_and_shift() {
        let anchor = d("2026-12-24");

        let daily = period_window(Timeframe::Daily, anchor);
        assert_eq!(daily.start, Some(d("2026-12-24")));
        assert_eq!(daily.end, Some(d("2026-12-24")));
        assert_eq!(daily.prev_start, Some(d("2026-12-23")));
        assert_eq!(shift_anchor(Timeframe::Daily, anchor, -1), d("2026-12-23"));

        let weekly = period_window(Timeframe::Weekly, anchor);
        assert_eq!(weekly.start, Some(d("2026-12-18")));
        assert_eq!(weekly.end, Some(d("2026-12-24")));
        assert_eq!(weekly.prev_start, Some(d("2026-12-11")));
        assert_eq!(weekly.prev_end, Some(d("2026-12-17")));

        let monthly = period_window(Timeframe::Monthly, anchor);
        assert_eq!(monthly.start, Some(d("2026-12-01")));
        assert_eq!(monthly.end, Some(d("2026-12-31")));
        assert_eq!(monthly.prev_start, Some(d("2026-11-01")));
        assert_eq!(monthly.prev_end, Some(d("2026-11-30")));
        assert_eq!(shift_anchor(Timeframe::Monthly, anchor, -1), d("2026-11-01"));

        // Year boundary shift
        let jan = d("2026-01-15");
        let jan_w = period_window(Timeframe::Monthly, jan);
        assert_eq!(jan_w.prev_start, Some(d("2025-12-01")));
        assert_eq!(jan_w.prev_end, Some(d("2025-12-31")));
    }

    #[test]
    fn test_weekly_analytics_with_delta_and_batch_filter() {
        let records = vec![
            // Current week (Dec 18..=24)
            rec("1", "2026-12-24", "Batch A", 1500, 1.0, 1.0, 0.0, 80.0, 1950, 2, 100.0),
            rec("2", "2026-12-24", "Batch B", 1200, 0.5, 0.5, 0.0, 85.0, 1450, 1, 80.0),
            rec("3", "2026-12-22", "Batch A", 1470, 1.0, 0.0, 0.0, 78.0, 1952, 0, 90.0),
            // Previous week (Dec 11..=17)
            rec("4", "2026-12-17", "Batch A", 1200, 1.0, 0.0, 0.0, 75.0, 1955, 3, 70.0),
        ];

        let analytics = compute_analytics(
            &records,
            &[],
            Timeframe::Weekly,
            d("2026-12-24"),
            d("2026-12-24"),
            None,
            None,
        );

        // Current week good = 4170, bad = (1+1+0.5+0.5+1)*30 = 120, total = 4290
        assert_eq!(analytics.kpis.good_eggs, 4170);
        assert_eq!(analytics.kpis.bad_eggs, 120);
        assert_eq!(analytics.kpis.total_eggs, 4290);
        assert_eq!(analytics.kpis.active_days, 2);
        assert!((analytics.kpis.avg_eggs_per_day - 2145.0).abs() < 1e-6);
        assert_eq!(analytics.kpis.latest_flock_total, 3400); // 1950 + 1450
        assert_eq!(analytics.kpis.latest_stock_trays, 180.0); // Dec 24: 100 + 80
        assert_eq!(analytics.kpis.total_mortality, 3);
        assert_eq!(analytics.trend.len(), 7);
        assert!(analytics.kpis.total_eggs_delta_pct.unwrap() > 100.0);
        assert_eq!(analytics.batch_stats.len(), 2);
        assert_eq!(analytics.batch_stats[0].name, "Batch A");

        // Now filter strictly by Batch B
        let batch_b = compute_analytics(
            &records,
            &[],
            Timeframe::Weekly,
            d("2026-12-24"),
            d("2026-12-24"),
            Some("Batch B"),
            None,
        );
        assert_eq!(batch_b.kpis.good_eggs, 1200);
        assert_eq!(batch_b.kpis.bad_eggs, 30);
        assert_eq!(batch_b.kpis.total_eggs, 1230);
        assert_eq!(batch_b.kpis.active_days, 1);
        assert_eq!(batch_b.kpis.latest_flock_total, 1450);
        // Leaderboard still shows all batches in period for effortless switching
        assert_eq!(batch_b.batch_stats.len(), 2);
    }

    #[test]
    fn test_all_time_auto_granularity_and_custom_summary() {
        let records = vec![
            rec("1", "2026-01-10", "Batch A", 900, 1.0, 0.0, 0.0, 72.0, 1300, 1, 50.0),
            rec("2", "2026-06-10", "Batch A", 1200, 0.5, 0.5, 0.0, 82.0, 1480, 0, 65.0),
            rec("3", "2026-12-10", "Batch A", 1500, 0.0, 1.0, 0.0, 88.0, 1720, 2, 95.0),
        ];
        let summaries = vec![DailySummaryTotals {
            date: "2026-12-10".to_string(),
            total_broken_trays: 2.0,
            total_dirty_reg_trays: 1.5,
            total_dirty_large_trays: 0.5,
            updated_at: None,
        }];

        let all = compute_analytics(
            &records,
            &summaries,
            Timeframe::All,
            d("2026-12-24"),
            d("2026-12-24"),
            None,
            None,
        );
        assert_eq!(all.effective_granularity, ChartGranularity::Monthly);
        assert_eq!(all.trend.len(), 3);
        assert_eq!(all.kpis.custom_summary_days, 1);
        assert!((all.kpis.custom_broken_trays - 2.0).abs() < 1e-6);
        assert_eq!(all.recent_days[0].has_custom_summary, true);
        assert_eq!(all.recent_days[0].date, "2026-12-10");
        assert!(all.kpis.total_eggs_delta_pct.is_none());

        // Override granularity to Weekly
        let weekly_override = compute_analytics(
            &records,
            &summaries,
            Timeframe::All,
            d("2026-12-24"),
            d("2026-12-24"),
            None,
            Some(ChartGranularity::Weekly),
        );
        assert_eq!(weekly_override.effective_granularity, ChartGranularity::Weekly);
        assert_eq!(weekly_override.trend.len(), 3);
    }

    #[test]
    fn test_empty_records_graceful() {
        let analytics = compute_analytics(
            &[],
            &[],
            Timeframe::Monthly,
            d("2026-12-24"),
            d("2026-12-24"),
            None,
            None,
        );
        assert_eq!(analytics.kpis.total_eggs, 0);
        assert_eq!(analytics.kpis.avg_yield_pct, 0.0);
        assert_eq!(analytics.kpis.good_rate_pct, 0.0);
        assert!(analytics.kpis.peak_day.is_none());
        assert!(analytics.insights.is_empty());
    }
}
