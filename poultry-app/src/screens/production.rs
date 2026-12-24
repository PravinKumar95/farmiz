use dioxus::prelude::*;
use chrono::Utc;
use crate::components::toast::{use_toast, ToastOptions};
use crate::i18n::tr;

use crate::components::button::{Button, ButtonVariant};
use crate::components::card::Card;
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::empty_state::{EmptyState, ErrorState, LoadingState};
use crate::components::input::Input;
use crate::components::label::Label;
use crate::components::date_range_filter::{DateRange, DateRangeFilter};
use crate::components::layout_toggle::{LayoutToggle, ViewLayout};
use crate::components::sheet::{Sheet, SheetFooter, SheetHeader, SheetTitle};
use crate::models::{DailyProduction, DailySummaryTotals, UpsertDailySummaryTotals};
use crate::services::*;

/// Returns bad (broken + dirty) trays for a saved record.
pub fn record_bad_trays(r: &DailyProduction) -> f64 {
    r.egg_count_damaged + r.dirty_cat1 + r.dirty_cat2
}

/// Returns bad (broken + dirty) eggs for a saved record.
pub fn record_bad_eggs(r: &DailyProduction) -> i32 {
    (record_bad_trays(r) * 30.0).round() as i32
}

/// Returns good egg trays for a saved record.
pub fn record_good_trays(r: &DailyProduction) -> f64 {
    if r.egg_count_good > 0 {
        (r.egg_count_good as f64) / 30.0
    } else if r.total_trays > 0.0 {
        (r.total_trays - record_bad_trays(r)).max(0.0)
    } else {
        0.0
    }
}

/// Returns good eggs for a saved record.
pub fn record_good_eggs(r: &DailyProduction) -> i32 {
    if r.egg_count_good > 0 {
        r.egg_count_good
    } else {
        (record_good_trays(r) * 30.0).round() as i32
    }
}

/// Returns total eggs (good + bad) for a saved record.
pub fn record_total_eggs(r: &DailyProduction) -> i32 {
    record_good_eggs(r) + record_bad_eggs(r)
}

#[derive(Debug, Clone, PartialEq)]
struct DailySummary {
    date: String,
    entry_count: usize,
    good_trays: f64,
    total_eggs: i32,
    good_eggs: i32,
    bad_eggs: i32,
    damaged_trays: f64,
    dirty_cat1: f64,
    dirty_cat2: f64,
    avg_yield: f64,
    stock_trays: f64,
    mortality: i32,
}

#[derive(Debug, Clone, PartialEq)]
struct DailyLogGroup {
    entries: Vec<DailyProduction>,
    summary: DailySummary,
}

/// Aggregates all entries for a single day (sum of all quantities, average of yield %).
fn summarize_day(date: String, entries: &[DailyProduction]) -> DailySummary {
    let entry_count = entries.len();
    let good_trays = entries.iter().map(record_good_trays).sum();
    let total_eggs = entries.iter().map(record_total_eggs).sum();
    let good_eggs = entries.iter().map(record_good_eggs).sum();
    let bad_eggs = entries.iter().map(record_bad_eggs).sum();
    let damaged_trays = entries.iter().map(|r| r.egg_count_damaged).sum();
    let dirty_cat1 = entries.iter().map(|r| r.dirty_cat1).sum();
    let dirty_cat2 = entries.iter().map(|r| r.dirty_cat2).sum();
    let avg_yield = if entry_count > 0 {
        entries.iter().map(|r| r.production_percentage).sum::<f64>() / (entry_count as f64)
    } else {
        0.0
    };
    let stock_trays = entries.iter().map(|r| r.stock_in_trays).sum();
    let mortality = entries.iter().map(|r| r.mortality_count).sum();

    DailySummary {
        date,
        entry_count,
        good_trays,
        total_eggs,
        good_eggs,
        bad_eggs,
        damaged_trays,
        dirty_cat1,
        dirty_cat2,
        avg_yield,
        stock_trays,
        mortality,
    }
}

/// Groups production records by date (descending), sorting each day's entries by batch name,
/// with a daily summary for each day.
fn group_records_by_date(records: Vec<DailyProduction>) -> Vec<DailyLogGroup> {
    let mut grouped: Vec<(String, Vec<DailyProduction>)> = Vec::new();
    for rec in records {
        if let Some((_, list)) = grouped.iter_mut().find(|(d, _)| d == &rec.date) {
            list.push(rec);
        } else {
            grouped.push((rec.date.clone(), vec![rec]));
        }
    }
    grouped.sort_by(|a, b| b.0.cmp(&a.0));
    grouped
        .into_iter()
        .map(|(date, mut entries)| {
            entries.sort_by(|a, b| {
                a.shed_name
                    .to_lowercase()
                    .cmp(&b.shed_name.to_lowercase())
                    .then_with(|| a.shed_name.cmp(&b.shed_name))
            });
            let summary = summarize_day(date, &entries);
            DailyLogGroup { entries, summary }
        })
        .collect()
}

/// Sorts records chronologically by date, creation timestamp, and ID.
fn sort_records_chronologically(records: &mut [DailyProduction]) {
    records.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then_with(|| {
                a.created_at
                    .as_deref()
                    .unwrap_or("")
                    .cmp(b.created_at.as_deref().unwrap_or(""))
            })
            .then_with(|| a.id.cmp(&b.id))
    });
}

/// Returns true if `r` occurred chronologically before `target_date` / `current_rec`.
fn is_record_before(
    r: &DailyProduction,
    target_date: &str,
    current_rec: Option<&DailyProduction>,
) -> bool {
    if r.date.as_str() < target_date {
        return true;
    }
    if r.date.as_str() > target_date {
        return false;
    }
    match current_rec {
        Some(cur) if cur.date == target_date => {
            (r.created_at.as_deref().unwrap_or(""), r.id.as_str())
                < (cur.created_at.as_deref().unwrap_or(""), cur.id.as_str())
        }
        _ => true,
    }
}

/// Deduces a batch's initial (pre-mortality) flock size from its earliest saved record.
fn initial_flock_from_records(records: &[DailyProduction], shed: &str) -> Option<u32> {
    let mut shed_records: Vec<DailyProduction> = records
        .iter()
        .filter(|r| r.shed_name.eq_ignore_ascii_case(shed))
        .cloned()
        .collect();
    sort_records_chronologically(&mut shed_records);

    let first_rec = shed_records.first()?;
    if first_rec.flock_size > 0 {
        let starting =
            (first_rec.flock_size + first_rec.mortality_count + first_rec.cull_count).max(0) as u32;
        return Some(starting);
    }

    let total_eggs = record_total_eggs(first_rec) as f64;
    if first_rec.production_percentage > 0.0 && total_eggs > 0.0 {
        let post_mort = total_eggs / (first_rec.production_percentage / 100.0);
        let starting =
            (post_mort + (first_rec.mortality_count + first_rec.cull_count) as f64).round() as u32;
        if starting > 0 {
            return Some(starting);
        }
    }
    None
}

/// Calculates opening flock on `target_date` by subtracting attrition from prior records only.
fn opening_flock_for_date(
    records: &[DailyProduction],
    initial: u32,
    shed: &str,
    target_date: &str,
    current_edit_id: Option<&str>,
) -> f64 {
    let current_rec = current_edit_id.and_then(|cid| records.iter().find(|r| r.id == cid));
    let past_attrition: f64 = records
        .iter()
        .filter(|r| r.shed_name.eq_ignore_ascii_case(shed))
        .filter(|r| current_edit_id.map_or(true, |cid| r.id != cid))
        .filter(|r| is_record_before(r, target_date, current_rec))
        .map(|r| (r.mortality_count + r.cull_count) as f64)
        .sum();
    (initial as f64 - past_attrition).max(0.0)
}

/// Determines whether the form should edit/enter the batch's initial flock size.
fn is_first_shed_entry(
    records: &[DailyProduction],
    stored_initial: Option<u32>,
    shed: &str,
    current_edit_id: Option<&str>,
) -> bool {
    let mut shed_records: Vec<DailyProduction> = records
        .iter()
        .filter(|r| r.shed_name.eq_ignore_ascii_case(shed))
        .cloned()
        .collect();
    sort_records_chronologically(&mut shed_records);

    let has_initial = stored_initial.is_some() || initial_flock_from_records(records, shed).is_some();
    if shed_records.is_empty() || !has_initial {
        return true;
    }

    match current_edit_id {
        Some(cid) => shed_records.first().map_or(true, |r| r.id == cid),
        None => false,
    }
}

fn active_flock_after_mortality(opening_or_initial: f64, mortality_today: f64) -> f64 {
    (opening_or_initial - mortality_today).max(0.0)
}

fn calc_yield_str(eggs: f64, active_birds: f64) -> String {
    if active_birds > 0.0 && eggs > 0.0 {
        format!("{:.1}", (eggs / active_birds) * 100.0)
    } else {
        "0.0".to_string()
    }
}

/// Parses a custom daily summary tray input (empty string -> 0.0).
fn parse_summary_tray_input(raw: &str, field_label: &str) -> Result<f64, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(0.0);
    }
    let val = trimmed
        .parse::<f64>()
        .map_err(|_| format!("Enter a valid number for {field_label}."))?;
    if !val.is_finite() || val < 0.0 {
        return Err(format!("{field_label} cannot be negative."));
    }
    Ok(val)
}

/// Formats a saved daily summary tray value cleanly without trailing float noise.
pub fn format_summary_tray_value(val: f64) -> String {
    if (val.fract()).abs() < 0.001 {
        format!("{:.0}", val)
    } else {
        format!("{:.1}", val)
    }
}

#[component]
pub fn Production() -> Element {
    let mut logs = use_daily_production();
    let mut daily_summary_res = use_daily_summary_totals();
    let api = use_auth();
    let toast_api = use_toast();

    // Daily Summary edit dialog state (3 custom editable tray totals persisted in DB)
    let mut editing_summary = use_signal(|| Option::<DailySummary>::None);
    let mut summary_broken_input = use_signal(String::new);
    let mut summary_dirty_reg_input = use_signal(String::new);
    let mut summary_dirty_large_input = use_signal(String::new);
    let mut summary_form_error = use_signal(String::new);
    let mut is_saving_summary = use_signal(|| false);

    // UI state
    let mut view_layout = use_signal(ViewLayout::default);
    let mut is_sheet_open = use_signal(|| false);
    let mut is_manage_batches_open = use_signal(|| false);

    // Available batches list
    // Available batches list & persistent flock sizes
    let mut available_batches = use_signal(|| vec![
        "Batch A".to_string(),
        "Batch B".to_string(),
        "Batch C".to_string(),
        "Batch D".to_string(),
        "Batch E".to_string(),
        "Batch F".to_string(),
    ]);
    let mut batch_flock_sizes = dioxus_sdk::storage::use_storage::<dioxus_sdk::storage::LocalStorage, std::collections::HashMap<String, u32>>(
        "batch_flock_sizes".to_string(),
        || std::collections::HashMap::new(),
    );
    let mut new_batch_name_input = use_signal(String::new);

    // Filters
    let mut date_range = use_signal(DateRange::default);
    let mut selected_batch = use_signal(|| Option::<String>::None); // None = All Batches
    let mut search_query = use_signal(String::new);

    // Dialog & Form states
    let mut delete_id = use_signal(|| Option::<String>::None);
    let mut form_id = use_signal(|| Option::<String>::None);

    let today_str = Utc::now().format("%Y-%m-%d").to_string();

    let mut form_date = use_signal(move || today_str.clone());
    let mut form_shed = use_signal(|| "Batch A".to_string());
    let mut is_first_entry = use_signal(|| false);
    let mut form_opening_flock = use_signal(|| 0.0f64);
    let mut form_flock_size = use_signal(String::new);
    let mut form_trays = use_signal(String::new);
    let mut form_good = use_signal(String::new);
    let mut form_damaged = use_signal(String::new);
    let mut form_dirty1 = use_signal(String::new);
    let mut form_dirty2 = use_signal(String::new);
    let mut form_yield = use_signal(|| "0.0".to_string());
    let mut form_stock = use_signal(String::new);
    let mut form_mortality = use_signal(String::new);
    let mut form_notes = use_signal(String::new);
    let mut form_error = use_signal(String::new);

    let mut is_submitting = use_signal(|| false);
    let mut is_deleting = use_signal(|| false);

    // Helper: Lookup initial flock size for a batch from stored config or past records
    let get_initial_flock_for_shed = move |shed: &str| -> Option<u32> {
        let sizes = batch_flock_sizes();
        if let Some(&size) = sizes.get(shed) {
            if size > 0 {
                return Some(size);
            }
        }
        let list = logs.cloned().and_then(|r| r.ok()).unwrap_or_default();
        initial_flock_from_records(&list, shed)
    };

    // Helper: Determine if this is the first entry for this batch (or editing the earliest one)
    let is_first_entry_for_shed = move |shed: &str, current_id: Option<&str>| -> bool {
        let list = logs.cloned().and_then(|r| r.ok()).unwrap_or_default();
        let stored = batch_flock_sizes().get(shed).copied().filter(|&s| s > 0);
        is_first_shed_entry(&list, stored, shed, current_id)
    };

    // Helper: Calculate opening flock on `target_date` (initial batch size minus prior mortality & culls)
    let get_opening_flock_for_shed = move |shed: &str, target_date: &str, current_edit_id: Option<&str>| -> f64 {
        let initial = get_initial_flock_for_shed(shed).unwrap_or(0);
        let list = logs.cloned().and_then(|r| r.ok()).unwrap_or_default();
        opening_flock_for_date(&list, initial, shed, target_date, current_edit_id)
    };

    // Helper: Sanitize numeric input by stripping prepended/leading zeros (except for decimals like "0.5")
    let sanitize_numeric = |val: &str| -> String {
        let trimmed = val.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        if trimmed.len() > 1 && trimmed.starts_with('0') && !trimmed.starts_with("0.") {
            let stripped = trimmed.trim_start_matches('0');
            if stripped.is_empty() {
                "0".to_string()
            } else if stripped.starts_with('.') {
                format!("0{}", stripped)
            } else {
                stripped.to_string()
            }
        } else {
            trimmed.to_string()
        }
    };

    // Helper: Format tray count cleanly without trailing float noise
    let format_trays = |val: f64| -> String {
        if (val.fract()).abs() < 0.001 {
            format!("{:.0}", val)
        } else {
            format!("{:.1}", val)
        }
    };

    // Helper: Resolve good eggs from Good Trays / Good Eggs inputs
    let resolve_good_eggs = |trays_val: &str, eggs_val: &str| -> f64 {
        let trays = trays_val.parse::<f64>().unwrap_or(0.0);
        eggs_val
            .parse::<f64>()
            .ok()
            .filter(|&e| e > 0.0)
            .unwrap_or_else(|| (trays * 30.0).round())
    };

    // Helper: Resolve bad eggs (Broken + Dirty Regular + Dirty Large) from defect tray inputs
    let resolve_bad_trays = |damaged_val: &str, dirty1_val: &str, dirty2_val: &str| -> f64 {
        damaged_val.parse::<f64>().unwrap_or(0.0)
            + dirty1_val.parse::<f64>().unwrap_or(0.0)
            + dirty2_val.parse::<f64>().unwrap_or(0.0)
    };

    // Helper: Recalculate live flock size and laying yield % from Total Eggs (Good + Bad) and mortality
    let mut recalc_flock_and_yield = move || {
        let good_eggs = resolve_good_eggs(&form_trays(), &form_good());
        let bad_eggs = (resolve_bad_trays(&form_damaged(), &form_dirty1(), &form_dirty2()) * 30.0).round();
        let total_eggs = good_eggs + bad_eggs;
        let mort = form_mortality().parse::<f64>().unwrap_or(0.0);

        if is_first_entry() {
            let initial = form_flock_size().parse::<f64>().unwrap_or(0.0);
            let active = active_flock_after_mortality(initial, mort);
            form_yield.set(calc_yield_str(total_eggs, active));
        } else {
            let active_flock = active_flock_after_mortality(form_opening_flock(), mort);
            form_flock_size.set(format!("{:.0}", active_flock));
            form_yield.set(calc_yield_str(total_eggs, active_flock));
        }
    };

    // Auto-sync Good Trays -> Good Eggs + Auto-calc Yield from Total Eggs (Good + Bad)
    let mut handle_trays_change = move |val: String| {
        let clean = sanitize_numeric(&val);
        form_trays.set(clean.clone());
        if clean.is_empty() {
            form_good.set(String::new());
            recalc_flock_and_yield();
            return;
        }
        let trays = clean.parse::<f64>().unwrap_or(0.0);
        let eggs = (trays * 30.0).round() as i32;
        form_good.set(eggs.to_string());
        recalc_flock_and_yield();
    };

    // Auto-sync Good Eggs -> Good Trays + Auto-calc Yield from Total Eggs (Good + Bad)
    let mut handle_eggs_change = move |val: String| {
        let clean = sanitize_numeric(&val);
        form_good.set(clean.clone());
        if clean.is_empty() {
            form_trays.set(String::new());
            recalc_flock_and_yield();
            return;
        }
        let eggs = clean.parse::<i32>().unwrap_or(0);
        let trays = (eggs as f64) / 30.0;
        form_trays.set(format_trays(trays));
        recalc_flock_and_yield();
    };

    // When defect tray inputs (Broken / Dirty) change -> recalculate Total Eggs and Yield %
    let mut handle_defect_change = move |mut target: Signal<String>, val: String| {
        target.set(sanitize_numeric(&val));
        recalc_flock_and_yield();
    };

    // When user types the starting flock size for a new batch
    let mut handle_flock_change = move |val: String| {
        let clean = sanitize_numeric(&val);
        form_flock_size.set(clean.clone());
        let initial = clean.parse::<f64>().unwrap_or(0.0);
        form_opening_flock.set(initial);
        recalc_flock_and_yield();
    };

    // When mortality is updated -> deduct from live flock and recalculate yield
    let mut handle_mortality_change = move |val: String| {
        let clean = sanitize_numeric(&val);
        form_mortality.set(clean);
        recalc_flock_and_yield();
    };

    // When date changes -> recalculate opening flock up to that date and yield
    let mut handle_date_change = move |new_date: String| {
        form_date.set(new_date.clone());
        let opening = get_opening_flock_for_shed(&form_shed(), &new_date, form_id().as_deref());
        form_opening_flock.set(opening);
        if !is_first_entry() {
            let mort = form_mortality().parse::<f64>().unwrap_or(0.0);
            let active = active_flock_after_mortality(opening, mort);
            form_flock_size.set(format!("{:.0}", active));
        }
        recalc_flock_and_yield();
    };

    // When shed / batch dropdown changes in the form
    let mut handle_shed_change = move |new_shed: String| {
        form_shed.set(new_shed.clone());

        let first_time = is_first_entry_for_shed(&new_shed, form_id().as_deref());
        is_first_entry.set(first_time);

        if first_time {
            form_opening_flock.set(0.0);
            form_flock_size.set(String::new());
            form_yield.set("0.0".to_string());
        } else {
            let opening = get_opening_flock_for_shed(&new_shed, &form_date(), form_id().as_deref());
            form_opening_flock.set(opening);
            let mort = form_mortality().parse::<f64>().unwrap_or(0.0);
            let active = active_flock_after_mortality(opening, mort);
            form_flock_size.set(format!("{:.0}", active));
        }

        recalc_flock_and_yield();
    };

    // Helper: Populate form fields and open sheet when editing a production record
    let mut open_edit_sheet = move |edit_item: DailyProduction| {
        form_id.set(Some(edit_item.id.clone()));
        form_date.set(edit_item.date.clone());
        form_shed.set(edit_item.shed_name.clone());

        let edit_shed = edit_item.shed_name.clone();
        let first_time = is_first_entry_for_shed(&edit_shed, Some(&edit_item.id));
        is_first_entry.set(first_time);

        let opening = get_opening_flock_for_shed(&edit_shed, &edit_item.date, Some(&edit_item.id));
        form_opening_flock.set(opening);
        if first_time {
            form_flock_size.set(if opening > 0.0 {
                format!("{:.0}", opening)
            } else if edit_item.flock_size > 0 {
                (edit_item.flock_size + edit_item.mortality_count + edit_item.cull_count).to_string()
            } else {
                String::new()
            });
        } else {
            let active = active_flock_after_mortality(opening, edit_item.mortality_count as f64);
            form_flock_size.set(format!("{:.0}", active));
        }

        let edit_good_trays = record_good_trays(&edit_item);
        let edit_good_eggs = record_good_eggs(&edit_item);
        form_trays.set(if edit_good_trays == 0.0 { String::new() } else { format_trays(edit_good_trays) });
        form_good.set(if edit_good_eggs == 0 { String::new() } else { edit_good_eggs.to_string() });
        form_damaged.set(if edit_item.egg_count_damaged == 0.0 { String::new() } else { edit_item.egg_count_damaged.to_string() });
        form_dirty1.set(if edit_item.dirty_cat1 == 0.0 { String::new() } else { edit_item.dirty_cat1.to_string() });
        form_dirty2.set(if edit_item.dirty_cat2 == 0.0 { String::new() } else { edit_item.dirty_cat2.to_string() });
        form_yield.set(edit_item.production_percentage.to_string());
        form_stock.set(if edit_item.stock_in_trays == 0.0 { String::new() } else { edit_item.stock_in_trays.to_string() });
        form_mortality.set(if edit_item.mortality_count == 0 { String::new() } else { edit_item.mortality_count.to_string() });
        form_notes.set(edit_item.notes.clone().unwrap_or_default());
        is_sheet_open.set(true);
    };

    let submit_handler = move |_| {
        if is_submitting() {
            return;
        }

        let date = form_date().trim().to_string();
        let shed_name = form_shed().trim().to_string();

        if date.is_empty() {
            form_error.set("Date is required.".to_string());
            return;
        }
        if shed_name.is_empty() {
            form_error.set("Batch/Shed name is required.".to_string());
            return;
        }

        if is_first_entry() {
            let flock_num = form_flock_size().parse::<u32>().unwrap_or(0);
            if flock_num == 0 {
                form_error.set("Please enter the initial flock size (starting bird count) for this batch.".to_string());
                return;
            }
        }

        let is_first = is_first_entry();
        let initial_flock_to_save = form_flock_size().parse::<u32>().unwrap_or(0);
        let shed_for_save = shed_name.clone();

        let good_trays: f64 = form_trays().parse().unwrap_or(0.0);
        let good: i32 = form_good()
            .parse()
            .unwrap_or_else(|_| (good_trays * 30.0).round() as i32);
        let damaged: f64 = form_damaged().parse().unwrap_or(0.0);
        let dirty1: f64 = form_dirty1().parse().unwrap_or(0.0);
        let dirty2: f64 = form_dirty2().parse().unwrap_or(0.0);
        let total_trays: f64 = (if good_trays > 0.0 { good_trays } else { (good as f64) / 30.0 }) + damaged + dirty1 + dirty2;
        let yield_pct: f64 = form_yield().parse().unwrap_or(0.0);
        let stock_trays: f64 = form_stock().parse().unwrap_or(0.0);
        let mortality: i32 = form_mortality().parse().unwrap_or(0);
        let cull: i32 = 0;
        let feed: f64 = 0.0;
        let saved_flock_size: i32 = if is_first {
            (initial_flock_to_save as i32 - mortality).max(0)
        } else {
            form_flock_size().parse::<i32>().unwrap_or(0)
        };

        let notes_val = if form_notes().trim().is_empty() {
            None
        } else {
            Some(form_notes().trim().to_string())
        };

        form_error.set(String::new());
        is_submitting.set(true);

        let is_edit = form_id().is_some();
        let record = DailyProduction {
            id: form_id().unwrap_or_default(),
            date,
            shed_name,
            total_trays,
            egg_count_good: good,
            egg_count_damaged: damaged,
            dirty_cat1: dirty1,
            dirty_cat2: dirty2,
            production_percentage: yield_pct,
            stock_in_trays: stock_trays,
            mortality_count: mortality,
            cull_count: cull,
            feed_consumed_kg: feed,
            flock_size: saved_flock_size,
            notes: notes_val,
            user_id: None,
            created_at: None,
        };

        spawn(async move {
            let res = if let Some(id) = form_id() {
                api.put(&format!("/api/production/{}", id), &record).await
            } else {
                api.post("/api/production", &record).await
            };

            is_submitting.set(false);

            match res {
                Ok(_) => {
                    if is_first && initial_flock_to_save > 0 {
                        let mut sizes = batch_flock_sizes();
                        sizes.insert(shed_for_save, initial_flock_to_save);
                        batch_flock_sizes.set(sizes);
                    }
                    is_sheet_open.set(false);
                    form_error.set(String::new());
                    logs.restart();
                    let desc = if is_edit { "Production record updated successfully." } else { "Production record logged successfully." };
                    toast_api.success(tr("success"), ToastOptions::new().description(desc));
                }
                Err(e) => {
                    form_error.set(e.clone());
                    toast_api.error(tr("error"), ToastOptions::new().description(e));
                }
            }
        });
    };

    let confirm_delete = move |_| {
        if is_deleting() {
            return;
        }
        if let Some(id) = delete_id() {
            is_deleting.set(true);
            spawn(async move {
                let res = api.delete(&format!("/api/production/{}", id)).await;
                if let Ok(_) = res {
                    delete_id.set(None);
                    logs.restart();
                    toast_api.success(tr("success"), ToastOptions::new().description("Production record deleted successfully."));
                } else if let Err(e) = res {
                    toast_api.error(tr("error"), ToastOptions::new().description(e));
                }
                is_deleting.set(false);
            });
        }
    };

    let records_list = logs.cloned().and_then(|r| r.ok()).unwrap_or_default();
    let daily_summary_saved: std::collections::HashMap<String, DailySummaryTotals> = daily_summary_res
        .cloned()
        .and_then(|r| r.ok())
        .unwrap_or_default()
        .into_iter()
        .map(|d| (d.date.clone(), d))
        .collect();

    let open_edit_summary = Callback::new(move |(summary, saved): (DailySummary, Option<DailySummaryTotals>)| {
        if let Some(totals) = saved {
            summary_broken_input.set(format_summary_tray_value(totals.total_broken_trays));
            summary_dirty_reg_input.set(format_summary_tray_value(totals.total_dirty_reg_trays));
            summary_dirty_large_input.set(format_summary_tray_value(totals.total_dirty_large_trays));
        } else {
            summary_broken_input.set(String::new());
            summary_dirty_reg_input.set(String::new());
            summary_dirty_large_input.set(String::new());
        }
        summary_form_error.set(String::new());
        editing_summary.set(Some(summary));
    });

    let save_daily_summary = move |_| {
        if is_saving_summary() {
            return;
        }
        let Some(summary) = editing_summary() else {
            return;
        };
        let total_broken_trays = match parse_summary_tray_input(&summary_broken_input(), "Total Broken Tray") {
            Ok(v) => v,
            Err(msg) => {
                summary_form_error.set(msg.clone());
                toast_api.error(tr("error"), ToastOptions::new().description(msg));
                return;
            }
        };
        let total_dirty_reg_trays = match parse_summary_tray_input(&summary_dirty_reg_input(), "Total Dirty Reg Trays") {
            Ok(v) => v,
            Err(msg) => {
                summary_form_error.set(msg.clone());
                toast_api.error(tr("error"), ToastOptions::new().description(msg));
                return;
            }
        };
        let total_dirty_large_trays = match parse_summary_tray_input(&summary_dirty_large_input(), "Total Dirty Large Trays") {
            Ok(v) => v,
            Err(msg) => {
                summary_form_error.set(msg.clone());
                toast_api.error(tr("error"), ToastOptions::new().description(msg));
                return;
            }
        };

        let date = summary.date;
        let payload = UpsertDailySummaryTotals {
            total_broken_trays,
            total_dirty_reg_trays,
            total_dirty_large_trays,
        };
        summary_form_error.set(String::new());
        is_saving_summary.set(true);

        spawn(async move {
            let res = api
                .put(&format!("/api/production/summary/{}", date), &payload)
                .await;
            is_saving_summary.set(false);
            match res {
                Ok(_) => {
                    editing_summary.set(None);
                    daily_summary_res.restart();
                    toast_api.success(
                        tr("success"),
                        ToastOptions::new().description(format!("Daily summary updated for {}.", date)),
                    );
                }
                Err(e) => {
                    summary_form_error.set(e.clone());
                    toast_api.error(tr("error"), ToastOptions::new().description(e));
                }
            }
        });
    };
    let q = search_query().trim().to_lowercase();
    
    // Dynamically derive complete list of active batches (from custom list + database records)
    let mut all_batches = available_batches();
    for r in &records_list {
        if !r.shed_name.trim().is_empty() && !all_batches.contains(&r.shed_name) {
            all_batches.push(r.shed_name.clone());
        }
    }
    all_batches.sort();
    all_batches.dedup();

    // Filter records by Date Range, Batch, and Search query
    let filtered_records: Vec<_> = records_list.into_iter().filter(|r| {
        let matches_date = date_range().matches(&r.date);
        let matches_batch = if let Some(ref b) = selected_batch() {
            r.shed_name.eq_ignore_ascii_case(b)
        } else {
            true
        };
        let matches_search = if q.is_empty() {
            true
        } else {
            r.shed_name.to_lowercase().contains(&q)
                || r.date.contains(&q)
                || r.notes.as_deref().unwrap_or("").to_lowercase().contains(&q)
        };
        matches_date && matches_batch && matches_search
    }).collect();

    let daily_groups = group_records_by_date(filtered_records);

    let title_str = tr("production");
    let log_btn_str = tr("log-production");
    let search_ph = tr("search-placeholder");
    let edit_str = tr("edit");
    let delete_str = tr("delete");

    rsx! {
        div { class: "flex flex-col h-full w-full min-h-0",

            // SECTION 1: FIXED HEADER — does NOT scroll
            div { class: "shrink-0 p-3 md:p-6 pb-2 md:pb-3 border-b border-stone-200/60 dark:border-stone-800 bg-white dark:bg-stone-900 flex flex-col gap-2 md:gap-3",
                div { class: "flex justify-between items-center gap-2",
                    div { class: "min-w-0",
                        h1 { class: "text-lg md:text-2xl font-bold tracking-tight text-gray-900 dark:text-gray-100 truncate", "🥚 {title_str}" }
                        p { class: "hidden sm:block text-xs md:text-sm text-gray-500 dark:text-gray-400 mt-0.5", "Daily Batch Production, Dirty/Broken Egg Register & Stock Inventory" }
                    }
                    div { class: "flex items-center gap-1.5 shrink-0",
                        Button {
                            variant: ButtonVariant::Outline,
                            onclick: move |_| is_manage_batches_open.set(true),
                            span { "⚙️" }
                            span { class: "hidden sm:inline", " Manage Batches" }
                        }
                        Button {
                            onclick: move |_| {
                                logs.restart();
                                form_id.set(None);
                                let new_date = Utc::now().format("%Y-%m-%d").to_string();
                                form_date.set(new_date.clone());
                                let first_b = available_batches().first().cloned().unwrap_or_else(|| "Batch A".to_string());
                                form_shed.set(first_b.clone());

                                let first_time = is_first_entry_for_shed(&first_b, None);
                                is_first_entry.set(first_time);

                                if first_time {
                                    form_opening_flock.set(0.0);
                                    form_flock_size.set(String::new());
                                    form_yield.set("0.0".to_string());
                                } else {
                                    let opening = get_opening_flock_for_shed(&first_b, &new_date, None);
                                    form_opening_flock.set(opening);
                                    form_flock_size.set(format!("{:.0}", opening));
                                }

                                form_stock.set(String::new());
                                form_trays.set(String::new());
                                form_good.set(String::new());
                                form_damaged.set(String::new());
                                form_dirty1.set(String::new());
                                form_dirty2.set(String::new());
                                form_mortality.set(String::new());
                                form_notes.set(String::new());
                                form_error.set(String::new());
                                is_sheet_open.set(true);
                            },
                            "+ {log_btn_str}"
                        }
                    }
                }

                // Filter controls: Search, Batch Filter, Date Range Filter, Layout Toggle
                div { class: "flex flex-col gap-2",
                    div { class: "flex items-center gap-2",
                        div { class: "flex-1 min-w-0",
                            Input {
                                placeholder: "{search_ph}",
                                value: "{search_query}",
                                oninput: move |e: Event<FormData>| search_query.set(e.value())
                            }
                        }
                        // Batch Filter Select
                        div { class: "relative shrink-0",
                            select {
                                class: "h-9 rounded-md border border-stone-300 dark:border-stone-700 bg-white dark:bg-stone-800 px-2 sm:px-3 text-xs md:text-sm font-medium text-stone-700 dark:text-stone-300 shadow-xs focus:outline-none focus:ring-2 focus:ring-amber-500 cursor-pointer max-w-[110px] sm:max-w-none",
                                value: selected_batch().unwrap_or_default(),
                                onchange: move |e: Event<FormData>| {
                                    let val = e.value();
                                    if val.is_empty() {
                                        selected_batch.set(None);
                                    } else {
                                        selected_batch.set(Some(val));
                                    }
                                },
                                option { value: "", "All Batches" }
                                for b in all_batches.iter() {
                                    option { key: "{b}", value: "{b}", "{b}" }
                                }
                            }
                        }
                        LayoutToggle {
                            selected: view_layout(),
                            onchange: move |vl| view_layout.set(vl)
                        }
                    }
                    DateRangeFilter {
                        selected: date_range(),
                        onchange: move |dr| date_range.set(dr)
                    }
                }
            }

            // SECTION 2: SCROLLABLE CONTENT — Register Table or Cards
            div { class: "flex-1 overflow-y-auto min-h-0 p-3 md:p-6",
                div { class: "flex flex-col gap-4 md:gap-6 w-full max-w-6xl mx-auto pb-16 md:pb-20",

                    // Production Register Table or Cards
                    match logs.cloned() {
                        Some(Ok(_)) if !daily_groups.is_empty() && view_layout() == ViewLayout::Table => rsx! {
                            Card {
                                div { class: "overflow-x-auto",
                                    table { class: "w-full text-sm text-left border-collapse",
                                        thead { class: "text-xs text-gray-500 uppercase bg-gray-50 dark:bg-stone-800 border-b border-stone-200 dark:border-stone-700",
                                            tr {
                                                th { class: "px-4 py-3", "Date" }
                                                th { class: "px-4 py-3", "Batch / Shed" }
                                                th { class: "px-4 py-3 text-right", "Good Trays" }
                                                th { class: "px-4 py-3 text-right", "Total Eggs" }
                                                th { class: "px-4 py-3 text-right", "Broken Egg Trays" }
                                                th { class: "px-4 py-3 text-center", "Dirty (Regular | Large)" }
                                                th { class: "px-4 py-3 text-right", "Yield %" }
                                                th { class: "px-4 py-3 text-right", "Stock (Trays)" }
                                                th { class: "px-4 py-3 text-right", "Actions" }
                                            }
                                        }
                                        tbody { class: "divide-y divide-stone-200 dark:divide-stone-800",
                                            for group in daily_groups.iter() {
                                                for item in group.entries.iter() {
                                                    {
                                                        let edit_item = item.clone();
                                                        let del_id = item.id.clone();
                                                        let item_good_trays = record_good_trays(item);
                                                        let item_good_eggs = record_good_eggs(item);
                                                        let item_bad_eggs = record_bad_eggs(item);
                                                        let item_total_eggs = record_total_eggs(item);
                                                        rsx! {
                                                            tr {
                                                                key: "{item.id}",
                                                                class: "hover:bg-gray-50 dark:hover:bg-stone-800/60 transition-colors",
                                                                td { class: "px-4 py-3 font-medium text-stone-900 dark:text-stone-100 whitespace-nowrap", "{item.date}" }
                                                                td { class: "px-4 py-3 font-semibold text-amber-600 dark:text-amber-400 whitespace-nowrap", "{item.shed_name}" }
                                                                td { class: "px-4 py-3 text-right font-medium text-stone-700 dark:text-stone-300", "{item_good_trays:.1}" }
                                                                td { class: "px-4 py-3 text-right font-semibold text-emerald-600 dark:text-emerald-400 whitespace-nowrap",
                                                                    div { "{item_total_eggs}" }
                                                                    if item_bad_eggs > 0 {
                                                                        span { class: "text-[10px] sm:text-xs text-stone-400 font-normal block", "Good: {item_good_eggs} + Bad: {item_bad_eggs}" }
                                                                    }
                                                                }
                                                                td { class: "px-4 py-3 text-right font-medium text-red-600 dark:text-red-400", "{item.egg_count_damaged:.1}" }
                                                                td { class: "px-4 py-3 text-center font-medium text-amber-600 dark:text-amber-300", "{item.dirty_cat1:.1} | {item.dirty_cat2:.1}" }
                                                                td { class: "px-4 py-3 text-right font-medium text-emerald-600 dark:text-emerald-400",
                                                                    if item.production_percentage > 0.0 { "{item.production_percentage:.1}%" } else { "-" }
                                                                }
                                                                td { class: "px-4 py-3 text-right font-medium text-blue-600 dark:text-blue-400 whitespace-nowrap",
                                                                    "{item.stock_in_trays:.1}"
                                                                }
                                                                td { class: "px-4 py-3 text-right whitespace-nowrap",
                                                                    div { class: "flex items-center justify-end gap-2",
                                                                        Button {
                                                                            variant: ButtonVariant::Outline,
                                                                            onclick: move |_| open_edit_sheet(edit_item.clone()),
                                                                            "{edit_str}"
                                                                        }
                                                                        Button {
                                                                            variant: ButtonVariant::Destructive,
                                                                            onclick: move |_| {
                                                                                delete_id.set(Some(del_id.clone()));
                                                                            },
                                                                            "{delete_str}"
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                                if group.entries.len() > 1 {
                                                    {
                                                        let summary = &group.summary;
                                                        let summary_for_edit = summary.clone();
                                                        let saved_totals = daily_summary_saved.get(&summary.date).cloned();
                                                        let saved_for_edit = saved_totals.clone();
                                                        let broken_display = saved_totals
                                                            .as_ref()
                                                            .map(|t| format_summary_tray_value(t.total_broken_trays))
                                                            .unwrap_or_else(|| "-".to_string());
                                                        let dirty_reg_display = saved_totals
                                                            .as_ref()
                                                            .map(|t| format_summary_tray_value(t.total_dirty_reg_trays))
                                                            .unwrap_or_else(|| "-".to_string());
                                                        let dirty_large_display = saved_totals
                                                            .as_ref()
                                                            .map(|t| format_summary_tray_value(t.total_dirty_large_trays))
                                                            .unwrap_or_else(|| "-".to_string());
                                                        rsx! {
                                                            tr {
                                                                key: "summary-{summary.date}",
                                                                class: "bg-blue-100 dark:bg-blue-950 font-semibold border-t border-b border-blue-200 dark:border-blue-800 text-stone-900 dark:text-stone-100",
                                                                td { class: "px-4 py-2.5 whitespace-nowrap border-l-4 border-l-blue-500 dark:border-l-blue-400 text-blue-900 dark:text-blue-200", "{summary.date}" }
                                                                td { class: "px-4 py-2.5 text-blue-900 dark:text-blue-200",
                                                                    div { class: "flex flex-col gap-1",
                                                                        span { class: "whitespace-nowrap", "Daily Summary ({summary.entry_count} entries)" }
                                                                        div { class: "flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11px] font-medium text-blue-800/90 dark:text-blue-200/90",
                                                                            span { "Total Broken Tray: {broken_display}" }
                                                                            span { "•" }
                                                                            span { "Total Dirty Reg Trays: {dirty_reg_display}" }
                                                                            span { "•" }
                                                                            span { "Total Dirty Large Trays: {dirty_large_display}" }
                                                                        }
                                                                    }
                                                                }
                                                                td { class: "px-4 py-2.5 text-right text-amber-800 dark:text-amber-200", "{summary.good_trays:.1}" }
                                                                td { class: "px-4 py-2.5 text-right text-emerald-800 dark:text-emerald-300 whitespace-nowrap",
                                                                    div { "{summary.total_eggs}" }
                                                                    if summary.bad_eggs > 0 {
                                                                        span { class: "text-[10px] sm:text-xs text-stone-700 dark:text-blue-200 font-normal block", "Good: {summary.good_eggs} + Bad: {summary.bad_eggs}" }
                                                                    }
                                                                }
                                                                td { class: "px-4 py-2.5 text-right text-red-700 dark:text-red-300", "{summary.damaged_trays:.1}" }
                                                                td { class: "px-4 py-2.5 text-center text-amber-800 dark:text-amber-200", "{summary.dirty_cat1:.1} | {summary.dirty_cat2:.1}" }
                                                                td { class: "px-4 py-2.5 text-right whitespace-nowrap",
                                                                    if summary.avg_yield > 0.0 {
                                                                        span { class: "inline-flex items-center px-2 py-0.5 rounded-full text-xs sm:text-sm font-bold bg-emerald-600 text-white shadow-xs",
                                                                            "{summary.avg_yield:.1}% avg"
                                                                        }
                                                                    } else {
                                                                        span { class: "text-stone-700 dark:text-blue-200", "-" }
                                                                    }
                                                                }
                                                                td { class: "px-4 py-2.5 text-right text-blue-900 dark:text-blue-200 whitespace-nowrap", "{summary.stock_trays:.1}" }
                                                                td { class: "px-4 py-2.5 text-right whitespace-nowrap",
                                                                    div { class: "flex items-center justify-end gap-2",
                                                                        span { class: "inline-flex items-center px-2 py-0.5 rounded text-[11px] sm:text-xs font-semibold bg-blue-600 dark:bg-blue-600 text-white shadow-xs",
                                                                            "Daily Total"
                                                                        }
                                                                        Button {
                                                                            variant: ButtonVariant::Outline,
                                                                            onclick: move |_| open_edit_summary.call((summary_for_edit.clone(), saved_for_edit.clone())),
                                                                            "{edit_str}"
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
                        },
                        Some(Ok(_)) if !daily_groups.is_empty() => rsx! {
                            div { class: "flex flex-col gap-4",
                                for group in daily_groups.iter() {
                                    for item in group.entries.iter() {
                                        {
                                            let edit_item = item.clone();
                                            let del_id = item.id.clone();
                                            let card_good_trays = record_good_trays(item);
                                            let card_good_eggs = record_good_eggs(item);
                                            let card_bad_eggs = record_bad_eggs(item);
                                            let card_total_eggs = record_total_eggs(item);
                                            rsx! {
                                                Card { key: "{item.id}", class: "border-l-4 border-l-amber-500 dark:border-l-amber-400",
                                                    div { class: "p-4 sm:p-5 flex flex-col gap-3",
                                                        div { class: "flex justify-between items-center",
                                                            div { class: "flex items-center gap-2",
                                                                span { class: "text-sm font-semibold text-stone-900 dark:text-stone-100", "🗓️ {item.date}" }
                                                                span { class: "px-2.5 py-0.5 rounded-full text-xs font-bold bg-amber-100 text-amber-800 dark:bg-amber-950 dark:text-amber-300 border border-amber-200 dark:border-amber-800",
                                                                    "🏷️ {item.shed_name}"
                                                                }
                                                            }
                                                            if item.production_percentage > 0.0 {
                                                                span { class: "px-2.5 py-0.5 rounded-full text-xs font-bold bg-emerald-100 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-300 border border-emerald-200 dark:border-emerald-800",
                                                                    "Yield: {item.production_percentage:.1}%"
                                                                }
                                                            }
                                                        }
                                                        div { class: "grid grid-cols-2 sm:grid-cols-4 gap-2.5 py-2 bg-stone-50 dark:bg-stone-800/50 rounded-lg p-3 border border-stone-200/60 dark:border-stone-700/60 text-xs",
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Good Trays" }
                                                                p { class: "text-base font-bold text-amber-600 dark:text-amber-400 mt-0.5", "{card_good_trays:.1}" }
                                                            }
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Total Eggs" }
                                                                p { class: "text-base font-bold text-emerald-600 dark:text-emerald-400 mt-0.5", "{card_total_eggs}" }
                                                                if card_bad_eggs > 0 {
                                                                    p { class: "text-[10px] sm:text-xs text-stone-400 font-normal", "Good: {card_good_eggs} + Bad: {card_bad_eggs}" }
                                                                }
                                                            }
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Broken Egg Trays" }
                                                                p { class: "text-base font-bold text-rose-600 dark:text-rose-400 mt-0.5", "{item.egg_count_damaged:.1}" }
                                                            }
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Stock in Trays" }
                                                                p { class: "text-base font-bold text-blue-600 dark:text-blue-400 mt-0.5", "{item.stock_in_trays:.1}" }
                                                            }
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Dirty (Regular | Large)" }
                                                                p { class: "text-sm font-semibold text-stone-700 dark:text-stone-300 mt-0.5", "{item.dirty_cat1:.1} | {item.dirty_cat2:.1}" }
                                                            }
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Laying Yield" }
                                                                p { class: "text-sm font-semibold text-emerald-600 dark:text-emerald-400 mt-0.5",
                                                                    if item.production_percentage > 0.0 { "{item.production_percentage:.1}%" } else { "-" }
                                                                }
                                                            }
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Mortality" }
                                                                p { class: "text-sm font-semibold text-stone-700 dark:text-stone-300 mt-0.5", "{item.mortality_count}" }
                                                            }
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Status" }
                                                                p { class: "text-sm font-bold text-emerald-600 dark:text-emerald-400 mt-0.5", "Logged" }
                                                            }
                                                        }
                                                        if let Some(notes) = &item.notes {
                                                            if !notes.is_empty() {
                                                                p { class: "text-xs text-stone-500 dark:text-stone-400 italic bg-stone-100/50 dark:bg-stone-800/30 p-2 rounded", "Note: {notes}" }
                                                            }
                                                        }
                                                        div { class: "flex justify-end gap-2 pt-1 border-t border-stone-100 dark:border-stone-800",
                                                            Button {
                                                                variant: ButtonVariant::Outline,
                                                                onclick: move |_| open_edit_sheet(edit_item.clone()),
                                                                "{edit_str}"
                                                            }
                                                            Button {
                                                                variant: ButtonVariant::Destructive,
                                                                onclick: move |_| {
                                                                    delete_id.set(Some(del_id.clone()));
                                                                },
                                                                "{delete_str}"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    if group.entries.len() > 1 {
                                        {
                                            let summary = &group.summary;
                                            let summary_for_edit = summary.clone();
                                            let saved_totals = daily_summary_saved.get(&summary.date).cloned();
                                            let saved_for_edit = saved_totals.clone();
                                            let broken_display = saved_totals
                                                .as_ref()
                                                .map(|t| format_summary_tray_value(t.total_broken_trays))
                                                .unwrap_or_else(|| "-".to_string());
                                            let dirty_reg_display = saved_totals
                                                .as_ref()
                                                .map(|t| format_summary_tray_value(t.total_dirty_reg_trays))
                                                .unwrap_or_else(|| "-".to_string());
                                            let dirty_large_display = saved_totals
                                                .as_ref()
                                                .map(|t| format_summary_tray_value(t.total_dirty_large_trays))
                                                .unwrap_or_else(|| "-".to_string());
                                            rsx! {
                                                Card { key: "summary-{summary.date}", class: "border-l-4 border-l-blue-500 dark:border-l-blue-400 border-blue-200 dark:border-blue-800",
                                                    div { class: "p-4 sm:p-5 flex flex-col gap-3 bg-blue-100 dark:bg-blue-950",
                                                        div { class: "flex justify-between items-center",
                                                            div { class: "flex items-center gap-2",
                                                                span { class: "text-sm font-semibold text-blue-900 dark:text-blue-200", "📊 {summary.date}" }
                                                                span { class: "px-2.5 py-0.5 rounded-full text-xs font-bold bg-blue-600 dark:bg-blue-600 text-white shadow-xs",
                                                                    "Daily Summary ({summary.entry_count} entries)"
                                                                }
                                                            }
                                                            if summary.avg_yield > 0.0 {
                                                                span { class: "px-2.5 py-0.5 rounded-full text-xs font-bold bg-emerald-600 text-white shadow-xs",
                                                                    "Avg Yield: {summary.avg_yield:.1}%"
                                                                }
                                                            }
                                                        }
                                                        div { class: "grid grid-cols-2 sm:grid-cols-4 gap-2.5 py-2 bg-white dark:bg-stone-900 rounded-lg p-3 border border-blue-200 dark:border-blue-800 text-xs",
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Good Trays" }
                                                                p { class: "text-base font-bold text-amber-600 dark:text-amber-400 mt-0.5", "{summary.good_trays:.1}" }
                                                            }
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Total Eggs" }
                                                                p { class: "text-base font-bold text-emerald-600 dark:text-emerald-400 mt-0.5", "{summary.total_eggs}" }
                                                                if summary.bad_eggs > 0 {
                                                                    p { class: "text-[10px] sm:text-xs text-stone-400 font-normal", "Good: {summary.good_eggs} + Bad: {summary.bad_eggs}" }
                                                                }
                                                            }
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Broken Egg Trays" }
                                                                p { class: "text-base font-bold text-rose-600 dark:text-rose-400 mt-0.5", "{summary.damaged_trays:.1}" }
                                                            }
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Stock in Trays" }
                                                                p { class: "text-base font-bold text-blue-600 dark:text-blue-400 mt-0.5", "{summary.stock_trays:.1}" }
                                                            }
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Dirty (Regular | Large)" }
                                                                p { class: "text-sm font-semibold text-stone-700 dark:text-stone-300 mt-0.5", "{summary.dirty_cat1:.1} | {summary.dirty_cat2:.1}" }
                                                            }
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Avg Laying Yield" }
                                                                p { class: "text-sm font-semibold text-emerald-600 dark:text-emerald-400 mt-0.5",
                                                                    if summary.avg_yield > 0.0 { "{summary.avg_yield:.1}%" } else { "-" }
                                                                }
                                                            }
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Total Mortality" }
                                                                p { class: "text-sm font-semibold text-stone-700 dark:text-stone-300 mt-0.5", "{summary.mortality}" }
                                                            }
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Type" }
                                                                p { class: "text-sm font-bold text-blue-600 dark:text-blue-400 mt-0.5", "Daily Total" }
                                                            }
                                                        }
                                                        div { class: "grid grid-cols-1 sm:grid-cols-3 gap-2.5 bg-white dark:bg-stone-900 rounded-lg p-3 border border-blue-200 dark:border-blue-800 text-xs",
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Total Broken Tray" }
                                                                p { class: "text-sm font-bold text-rose-600 dark:text-rose-400 mt-0.5", "{broken_display}" }
                                                            }
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Total Dirty Reg Trays" }
                                                                p { class: "text-sm font-bold text-amber-600 dark:text-amber-400 mt-0.5", "{dirty_reg_display}" }
                                                            }
                                                            div {
                                                                p { class: "text-stone-500 dark:text-stone-400 font-medium", "Total Dirty Large Trays" }
                                                                p { class: "text-sm font-bold text-amber-600 dark:text-amber-400 mt-0.5", "{dirty_large_display}" }
                                                            }
                                                        }
                                                        div { class: "flex justify-end pt-1 border-t border-blue-200/80 dark:border-blue-800/80",
                                                            Button {
                                                                variant: ButtonVariant::Outline,
                                                                onclick: move |_| open_edit_summary.call((summary_for_edit.clone(), saved_for_edit.clone())),
                                                                "{edit_str}"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        },
                        Some(Ok(_)) => rsx! {
                            EmptyState {
                                icon: "🥚",
                                title: "No production records found",
                                description: "No production logs match your search criteria or batch/date filter."
                            }
                        },
                        Some(Err(err)) => rsx! {
                            ErrorState { message: err }
                        },
                        None => rsx! { LoadingState {} }
                    }

                    ConfirmDialog {
                        is_open: delete_id().is_some(),
                        is_deleting: is_deleting(),
                        title: "Delete Production Record".to_string(),
                        description: "Are you sure you want to delete this production record? This action cannot be undone.".to_string(),
                        onconfirm: confirm_delete,
                        oncancel: move |_| {
                            if !is_deleting() {
                                delete_id.set(None);
                            }
                        }
                    }
                }
            }

            // SECTION 3: LOG PRODUCTION SHEET MODAL
            if is_sheet_open() {
                Sheet {
                    open: Some(is_sheet_open()),
                    on_open_change: move |open| is_sheet_open.set(open),
                    SheetHeader {
                        SheetTitle {
                            if form_id().is_some() { "Edit Production Record" } else { "Log Daily Production" }
                        }
                    }
                    div { class: "flex flex-col gap-4 py-4 px-6 overflow-y-auto max-h-[75vh]",
                        if !form_error().is_empty() {
                            div { class: "p-3 rounded bg-red-50 text-red-600 text-sm border border-red-200", "{form_error}" }
                        }

                        // Date, Batch Dropdown & Flock Size
                        div { class: "grid grid-cols-1 sm:grid-cols-3 gap-4",
                            div { class: "flex flex-col gap-2",
                                Label { html_for: "prod-date", "Date" }
                                Input { r#type: "date", value: "{form_date}", oninput: move |e: Event<FormData>| handle_date_change(e.value()) }
                            }
                            div { class: "flex flex-col gap-2",
                                div { class: "flex items-center justify-between",
                                    Label { html_for: "prod-shed", "Batch / Shed" }
                                    button {
                                        class: "text-xs text-amber-600 dark:text-amber-400 hover:underline font-medium",
                                        onclick: move |_| is_manage_batches_open.set(true),
                                        "+ Manage"
                                    }
                                }
                                select {
                                    class: "flex h-10 w-full rounded-md border border-stone-300 dark:border-stone-700 bg-white dark:bg-stone-900 px-3 py-2 text-sm text-stone-900 dark:text-stone-100 shadow-sm focus:outline-none focus:ring-2 focus:ring-amber-500",
                                    value: form_shed(),
                                    onchange: move |e: Event<FormData>| handle_shed_change(e.value()),
                                    for b in all_batches.iter() {
                                        option { key: "{b}", value: "{b}", "{b}" }
                                    }
                                }
                            }
                            div { class: "flex flex-col gap-2",
                                div { class: "flex items-center justify-between",
                                    Label { html_for: "prod-flock",
                                        if is_first_entry() { "Initial Flock Size (Birds)" } else { "Live Birds (Flock)" }
                                    }
                                    if is_first_entry() {
                                        span { class: "text-[11px] sm:text-xs text-amber-600 dark:text-amber-400 font-semibold", "✏️ First entry: Enter count" }
                                    } else {
                                        span { class: "text-[11px] sm:text-xs text-emerald-600 dark:text-emerald-400 font-semibold", "⚡ Auto-calculated" }
                                    }
                                }
                                Input {
                                    r#type: "number",
                                    disabled: !is_first_entry(),
                                    placeholder: if is_first_entry() { "e.g. 10000" } else { "" },
                                    value: "{form_flock_size}",
                                    oninput: move |e: Event<FormData>| handle_flock_change(e.value())
                                }
                                span { class: "text-[11px] sm:text-xs text-stone-500 dark:text-stone-400",
                                    if is_first_entry() {
                                        {
                                            let init_val = form_flock_size().parse::<f64>().unwrap_or(0.0);
                                            let mort_val = form_mortality().parse::<f64>().unwrap_or(0.0);
                                            let live_val = active_flock_after_mortality(init_val, mort_val);
                                            if init_val > 0.0 && mort_val > 0.0 {
                                                format!("First log for {}: {:.0} initial - {:.0} mortality = {:.0} live", form_shed(), init_val, mort_val, live_val)
                                            } else {
                                                format!("First log for {}: set starting flock count", form_shed())
                                            }
                                        }
                                    } else {
                                        "Opening ({form_opening_flock:.0}) - Mortality today ({form_mortality})"
                                    }
                                }
                            }
                        }

                        // Collection: Good Trays & Good Eggs (Dual 2-Way Converter) + Total (Good + Bad)
                        div { class: "p-3 rounded-lg border border-amber-200/80 dark:border-amber-950/60 bg-amber-50/40 dark:bg-amber-950/20 flex flex-col gap-3",
                            span { class: "text-xs font-semibold uppercase text-amber-800 dark:text-amber-300 tracking-wider", "Good Egg Collection (1 Tray = 30 Eggs)" }
                            div { class: "grid grid-cols-2 gap-4",
                                div { class: "flex flex-col gap-1.5",
                                    Label { html_for: "prod-trays", "Good Trays" }
                                    Input {
                                        r#type: "number",
                                        step: "0.1",
                                        placeholder: "0",
                                        value: "{form_trays}",
                                        oninput: move |e: Event<FormData>| handle_trays_change(e.value())
                                    }
                                }
                                div { class: "flex flex-col gap-1.5",
                                    Label { html_for: "prod-good", "Good Eggs" }
                                    Input {
                                        r#type: "number",
                                        placeholder: "0",
                                        value: "{form_good}",
                                        oninput: move |e: Event<FormData>| handle_eggs_change(e.value())
                                    }
                                }
                            }
                            {
                                let good_eggs_val = resolve_good_eggs(&form_trays(), &form_good());
                                let good_trays_val = form_trays().parse::<f64>().unwrap_or_else(|_| good_eggs_val / 30.0);
                                let bad_trays_val = resolve_bad_trays(&form_damaged(), &form_dirty1(), &form_dirty2());
                                let bad_eggs_val = (bad_trays_val * 30.0).round();
                                let total_trays_val = good_trays_val + bad_trays_val;
                                let total_eggs_val = good_eggs_val + bad_eggs_val;
                                rsx! {
                                    if total_eggs_val > 0.0 || bad_trays_val > 0.0 {
                                        div { class: "text-[11px] sm:text-xs flex flex-wrap items-center justify-between gap-2 pt-1 border-t border-amber-200/60 dark:border-amber-900/40",
                                            span { class: "text-emerald-700 dark:text-emerald-400 font-semibold",
                                                "Total Eggs (Good + Bad): {total_eggs_val:.0} ({total_trays_val:.1} Trays)"
                                            }
                                            span { class: "text-stone-600 dark:text-stone-400",
                                                "Bad (Broken + Dirty): {bad_eggs_val:.0} Eggs ({bad_trays_val:.1} Trays)"
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Quality & Defects: Broken & Dirty Eggs
                        div { class: "p-3 rounded-lg border border-stone-200 dark:border-stone-800 bg-stone-50/50 dark:bg-stone-900/50 flex flex-col gap-3",
                            span { class: "text-xs font-semibold uppercase text-stone-600 dark:text-stone-400 tracking-wider", "Defects & Quality (Broken / Dirty)" }
                            div { class: "grid grid-cols-3 gap-2 sm:gap-3",
                                div { class: "flex flex-col justify-between gap-1.5 h-full",
                                    div { class: "min-h-[2.5rem] flex items-end",
                                        Label { html_for: "prod-damaged", "Broken Egg Trays" }
                                    }
                                    Input {
                                        r#type: "number",
                                        step: "0.5",
                                        placeholder: "0",
                                        value: "{form_damaged}",
                                        oninput: move |e: Event<FormData>| handle_defect_change(form_damaged, e.value())
                                    }
                                }
                                div { class: "flex flex-col justify-between gap-1.5 h-full",
                                    div { class: "min-h-[2.5rem] flex items-end",
                                        Label { html_for: "prod-dirty1", "Dirty Regular Trays" }
                                    }
                                    Input {
                                        r#type: "number",
                                        step: "0.5",
                                        placeholder: "0",
                                        value: "{form_dirty1}",
                                        oninput: move |e: Event<FormData>| handle_defect_change(form_dirty1, e.value())
                                    }
                                }
                                div { class: "flex flex-col justify-between gap-1.5 h-full",
                                    div { class: "min-h-[2.5rem] flex items-end",
                                        Label { html_for: "prod-dirty2", "Dirty Large Trays" }
                                    }
                                    Input {
                                        r#type: "number",
                                        step: "0.5",
                                        placeholder: "0",
                                        value: "{form_dirty2}",
                                        oninput: move |e: Event<FormData>| handle_defect_change(form_dirty2, e.value())
                                    }
                                }
                            }
                        }

                        // Yield % (Auto-Calculated) & Stock in Trays (Manual)
                        div { class: "grid grid-cols-1 sm:grid-cols-2 gap-4",
                            div { class: "flex flex-col gap-1.5",
                                div { class: "flex items-center justify-between",
                                    Label { html_for: "prod-yield", "Laying Yield (%)" }
                                    span { class: "text-[11px] sm:text-xs text-amber-600 dark:text-amber-400 font-semibold", "⚡ Auto-calculated" }
                                }
                                Input {
                                    r#type: "number",
                                    step: "0.1",
                                    placeholder: "0.0",
                                    value: "{form_yield}",
                                    oninput: move |e: Event<FormData>| form_yield.set(sanitize_numeric(&e.value()))
                                }
                                {
                                    let mort_val = form_mortality().parse::<f64>().unwrap_or(0.0);
                                    let live_birds_for_yield = if is_first_entry() {
                                        active_flock_after_mortality(form_flock_size().parse::<f64>().unwrap_or(0.0), mort_val)
                                    } else {
                                        form_flock_size().parse::<f64>().unwrap_or(0.0)
                                    };
                                    rsx! {
                                        span { class: "text-[11px] sm:text-xs text-stone-500 dark:text-stone-400",
                                            "Total Eggs (Good + Bad) ÷ {live_birds_for_yield:.0} live birds in {form_shed}"
                                        }
                                    }
                                }
                            }
                            div { class: "flex flex-col gap-1.5",
                                Label { html_for: "prod-stock", "Stock in Trays" }
                                Input {
                                    id: "prod-stock",
                                    r#type: "number",
                                    step: "0.5",
                                    placeholder: "0",
                                    value: "{form_stock}",
                                    oninput: move |e: Event<FormData>| form_stock.set(sanitize_numeric(&e.value()))
                                }
                            }
                        }

                        // Flock Health (Mortality)
                        div { class: "p-3 rounded-lg border border-stone-200 dark:border-stone-800 bg-stone-50/50 dark:bg-stone-900/50 flex flex-col gap-3",
                            span { class: "text-xs font-semibold uppercase text-stone-600 dark:text-stone-400 tracking-wider", "Flock Health (Mortality)" }
                            div { class: "flex flex-col gap-1.5",
                                Label { html_for: "prod-mortality", "Mortality (Bird Loss Today)" }
                                Input {
                                    r#type: "number",
                                    placeholder: "0",
                                    value: "{form_mortality}",
                                    oninput: move |e: Event<FormData>| handle_mortality_change(e.value())
                                }
                            }
                        }

                        div { class: "flex flex-col gap-2",
                            Label { html_for: "prod-notes", "Notes (Optional)" }
                            Input { placeholder: "Vaccination, temperature, adjustments...", value: "{form_notes}", oninput: move |e: Event<FormData>| form_notes.set(e.value()) }
                        }
                    }
                    SheetFooter {
                        Button {
                            variant: ButtonVariant::Outline,
                            disabled: is_submitting(),
                            onclick: move |_| is_sheet_open.set(false),
                            "Cancel"
                        }
                        Button {
                            disabled: is_submitting(),
                            loading: is_submitting(),
                            onclick: submit_handler,
                            if form_id().is_some() { "Update Record" } else { "Save Record" }
                        }
                    }
                }
            }

            // SECTION 4: MANAGE BATCHES MODAL
            if is_manage_batches_open() {
                div { class: "fixed inset-0 z-50 bg-black/50 backdrop-blur-sm flex items-center justify-center p-4",
                    div { class: "bg-white dark:bg-stone-900 rounded-xl shadow-xl border border-stone-200 dark:border-stone-800 w-full max-w-md p-6 flex flex-col gap-4",
                        div { class: "flex items-center justify-between border-b border-stone-200 dark:border-stone-800 pb-3",
                            h3 { class: "text-lg font-bold text-stone-900 dark:text-stone-100", "⚙️ Manage Farm Batches" }
                            button {
                                class: "text-stone-400 hover:text-stone-600 dark:hover:text-stone-200 text-lg font-bold",
                                onclick: move |_| is_manage_batches_open.set(false),
                                "✕"
                            }
                        }

                        // Add new batch form
                        div { class: "flex items-center gap-2",
                            Input {
                                placeholder: "Enter batch name (e.g. Batch G, Shed 2)",
                                value: "{new_batch_name_input}",
                                oninput: move |e: Event<FormData>| new_batch_name_input.set(e.value())
                            }
                            Button {
                                onclick: move |_| {
                                    let name = new_batch_name_input().trim().to_string();
                                    if !name.is_empty() && !available_batches().contains(&name) {
                                        let mut list = available_batches();
                                        list.push(name.clone());
                                        available_batches.set(list);
                                        new_batch_name_input.set(String::new());
                                    }
                                },
                                "+ Add"
                            }
                        }

                        // List of active batches
                        div { class: "flex flex-col gap-2 max-h-60 overflow-y-auto divide-y divide-stone-100 dark:divide-stone-800",
                            for b in available_batches() {
                                div {
                                    key: "{b}",
                                    class: "flex items-center justify-between py-2",
                                    div { class: "flex items-center gap-2",
                                        span { class: "font-medium text-stone-800 dark:text-stone-200 text-sm", "{b}" }
                                        if let Some(flock) = get_initial_flock_for_shed(&b) {
                                            span { class: "text-xs font-semibold text-emerald-600 dark:text-emerald-400 bg-emerald-50 dark:bg-emerald-950/40 px-2 py-0.5 rounded-full border border-emerald-200/60 dark:border-emerald-800/60",
                                                "Initial: {flock} birds"
                                            }
                                        } else {
                                            span { class: "text-xs text-stone-400 dark:text-stone-500 bg-stone-100 dark:bg-stone-800 px-2 py-0.5 rounded-full",
                                                "Pending first log"
                                            }
                                        }
                                    }
                                    button {
                                        class: "text-red-500 hover:text-red-700 text-xs font-semibold px-2 py-1 rounded hover:bg-red-50 dark:hover:bg-red-950/30",
                                        onclick: {
                                            let batch_name = b.clone();
                                            move |_| {
                                                let mut list = available_batches();
                                                list.retain(|x| x != &batch_name);
                                                available_batches.set(list);
                                            }
                                        },
                                        "Remove"
                                    }
                                }
                            }
                        }

                        div { class: "flex justify-end pt-2 border-t border-stone-200 dark:border-stone-800",
                            Button {
                                variant: ButtonVariant::Outline,
                                onclick: move |_| is_manage_batches_open.set(false),
                                "Done"
                            }
                        }
                    }
                }
            }

            // SECTION 5: EDIT DAILY SUMMARY DIALOG
            if let Some(summary) = editing_summary() {
                div {
                    role: "dialog",
                    "aria-modal": "true",
                    class: "fixed inset-0 z-50 bg-black/50 backdrop-blur-sm flex items-center justify-center p-4",
                    div { class: "bg-white dark:bg-stone-900 rounded-xl shadow-xl border border-stone-200 dark:border-stone-800 w-full max-w-lg max-h-[90vh] overflow-y-auto p-6 flex flex-col gap-4",
                        div { class: "flex items-center justify-between border-b border-stone-200 dark:border-stone-800 pb-3",
                            div {
                                h3 { class: "text-lg font-bold text-stone-900 dark:text-stone-100", "Edit Daily Summary" }
                                p { class: "text-xs text-stone-500 dark:text-stone-400 mt-0.5", "{summary.date} · {summary.entry_count} entries" }
                            }
                            button {
                                r#type: "button",
                                disabled: is_saving_summary(),
                                class: "text-stone-400 hover:text-stone-600 dark:hover:text-stone-200 text-lg font-bold disabled:opacity-50",
                                onclick: move |_| {
                                    if !is_saving_summary() {
                                        editing_summary.set(None);
                                    }
                                },
                                "✕"
                            }
                        }

                        if !summary_form_error().is_empty() {
                            div { class: "p-3 rounded bg-red-50 text-red-600 text-sm border border-red-200", "{summary_form_error}" }
                        }

                        // Existing summary fields (read-only)
                        div { class: "p-3 rounded-lg border border-stone-200 dark:border-stone-800 bg-stone-50 dark:bg-stone-800/50 flex flex-col gap-2.5",
                            span { class: "text-xs font-semibold uppercase text-stone-500 dark:text-stone-400 tracking-wider", "Existing Summary (Read-only)" }
                            div { class: "grid grid-cols-2 sm:grid-cols-4 gap-3 text-xs",
                                div {
                                    p { class: "text-stone-500 dark:text-stone-400", "Date" }
                                    p { class: "font-semibold text-stone-900 dark:text-stone-100 mt-0.5", "{summary.date}" }
                                }
                                div {
                                    p { class: "text-stone-500 dark:text-stone-400", "Good Trays" }
                                    p { class: "font-semibold text-amber-700 dark:text-amber-300 mt-0.5", "{summary.good_trays:.1}" }
                                }
                                div {
                                    p { class: "text-stone-500 dark:text-stone-400", "Total Eggs" }
                                    p { class: "font-semibold text-emerald-700 dark:text-emerald-300 mt-0.5", "{summary.total_eggs}" }
                                    if summary.bad_eggs > 0 {
                                        p { class: "text-[10px] text-stone-500 dark:text-stone-400", "Good: {summary.good_eggs} + Bad: {summary.bad_eggs}" }
                                    }
                                }
                                div {
                                    p { class: "text-stone-500 dark:text-stone-400", "Broken Egg Trays" }
                                    p { class: "font-semibold text-red-700 dark:text-red-300 mt-0.5", "{summary.damaged_trays:.1}" }
                                }
                                div {
                                    p { class: "text-stone-500 dark:text-stone-400", "Dirty (Regular | Large)" }
                                    p { class: "font-semibold text-amber-700 dark:text-amber-300 mt-0.5", "{summary.dirty_cat1:.1} | {summary.dirty_cat2:.1}" }
                                }
                                div {
                                    p { class: "text-stone-500 dark:text-stone-400", "Avg Yield %" }
                                    p { class: "font-semibold text-emerald-700 dark:text-emerald-300 mt-0.5",
                                        if summary.avg_yield > 0.0 { "{summary.avg_yield:.1}%" } else { "-" }
                                    }
                                }
                                div {
                                    p { class: "text-stone-500 dark:text-stone-400", "Stock (Trays)" }
                                    p { class: "font-semibold text-blue-700 dark:text-blue-300 mt-0.5", "{summary.stock_trays:.1}" }
                                }
                                div {
                                    p { class: "text-stone-500 dark:text-stone-400", "Total Mortality" }
                                    p { class: "font-semibold text-stone-900 dark:text-stone-100 mt-0.5", "{summary.mortality}" }
                                }
                            }
                        }

                        // New editable daily summary fields
                        div { class: "p-3 rounded-lg border border-blue-200 dark:border-blue-800 bg-blue-50/50 dark:bg-blue-950/30 flex flex-col gap-3",
                            span { class: "text-xs font-semibold uppercase text-blue-800 dark:text-blue-300 tracking-wider", "Daily Summary Totals" }
                            div { class: "grid grid-cols-1 sm:grid-cols-3 gap-3",
                                div { class: "flex flex-col gap-1.5",
                                    Label { html_for: "summary-broken-trays", "Total Broken Tray" }
                                    Input {
                                        id: "summary-broken-trays",
                                        r#type: "number",
                                        step: "0.5",
                                        min: "0",
                                        placeholder: "0",
                                        disabled: is_saving_summary(),
                                        value: "{summary_broken_input}",
                                        oninput: move |e: Event<FormData>| summary_broken_input.set(sanitize_numeric(&e.value()))
                                    }
                                }
                                div { class: "flex flex-col gap-1.5",
                                    Label { html_for: "summary-dirty-reg-trays", "Total Dirty Reg Trays" }
                                    Input {
                                        id: "summary-dirty-reg-trays",
                                        r#type: "number",
                                        step: "0.5",
                                        min: "0",
                                        placeholder: "0",
                                        disabled: is_saving_summary(),
                                        value: "{summary_dirty_reg_input}",
                                        oninput: move |e: Event<FormData>| summary_dirty_reg_input.set(sanitize_numeric(&e.value()))
                                    }
                                }
                                div { class: "flex flex-col gap-1.5",
                                    Label { html_for: "summary-dirty-large-trays", "Total Dirty Large Trays" }
                                    Input {
                                        id: "summary-dirty-large-trays",
                                        r#type: "number",
                                        step: "0.5",
                                        min: "0",
                                        placeholder: "0",
                                        disabled: is_saving_summary(),
                                        value: "{summary_dirty_large_input}",
                                        oninput: move |e: Event<FormData>| summary_dirty_large_input.set(sanitize_numeric(&e.value()))
                                    }
                                }
                            }
                        }

                        div { class: "flex items-center justify-end gap-3 pt-2 border-t border-stone-200 dark:border-stone-800",
                            Button {
                                variant: ButtonVariant::Outline,
                                disabled: is_saving_summary(),
                                onclick: move |_| editing_summary.set(None),
                                "Cancel"
                            }
                            Button {
                                disabled: is_saving_summary(),
                                loading: is_saving_summary(),
                                onclick: save_daily_summary,
                                "Save"
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_record(
        id: &str,
        date: &str,
        shed: &str,
        flock_size: i32,
        mortality: i32,
        total_trays: f64,
        yield_pct: f64,
    ) -> DailyProduction {
        DailyProduction {
            id: id.to_string(),
            date: date.to_string(),
            shed_name: shed.to_string(),
            total_trays,
            egg_count_good: (total_trays * 30.0).round() as i32,
            egg_count_damaged: 0.0,
            dirty_cat1: 0.0,
            dirty_cat2: 0.0,
            production_percentage: yield_pct,
            stock_in_trays: 0.0,
            mortality_count: mortality,
            cull_count: 0,
            feed_consumed_kg: 0.0,
            flock_size,
            notes: None,
            user_id: None,
            created_at: None,
        }
    }

    #[test]
    fn test_initial_flock_recovery_from_post_mortality_first_record() {
        // First log: 2000 starting birds, 10 mortality -> saves flock_size = 1990 (post-mortality)
        let records = vec![make_record("r1", "2026-12-10", "Batch A", 1990, 10, 50.0, 75.4)];
        assert_eq!(initial_flock_from_records(&records, "Batch A"), Some(2000));
    }

    #[test]
    fn test_opening_flock_ignores_future_mortality_when_editing_or_backdating() {
        let records = vec![
            make_record("r1", "2026-12-10", "Batch A", 1995, 5, 50.0, 75.2),
            make_record("r2", "2026-12-11", "Batch A", 1985, 10, 50.0, 75.6),
        ];

        // Editing Day 1 (Dec 10) must NOT subtract Day 2's mortality
        let day1_opening = opening_flock_for_date(&records, 2000, "Batch A", "2026-12-10", Some("r1"));
        assert_eq!(day1_opening, 2000.0);
        let day1_active = active_flock_after_mortality(day1_opening, 5.0);
        assert_eq!(day1_active, 1995.0);
        assert_eq!(calc_yield_str(1500.0, day1_active), "75.2");

        // Editing Day 2 (Dec 11) subtracts only Day 1's mortality
        let day2_opening = opening_flock_for_date(&records, 2000, "Batch A", "2026-12-11", Some("r2"));
        assert_eq!(day2_opening, 1995.0);
        let day2_active = active_flock_after_mortality(day2_opening, 10.0);
        assert_eq!(day2_active, 1985.0);
        assert_eq!(calc_yield_str(1500.0, day2_active), "75.6");

        // Backdated entry on Dec 09 has 0 prior mortality
        let backdated_opening = opening_flock_for_date(&records, 2000, "Batch A", "2026-12-09", None);
        assert_eq!(backdated_opening, 2000.0);

        // New entry on Dec 12 subtracts both Day 1 and Day 2 mortality
        let dec12_opening = opening_flock_for_date(&records, 2000, "Batch A", "2026-12-12", None);
        assert_eq!(dec12_opening, 1985.0);
    }

    #[test]
    fn test_is_first_shed_entry_for_edit_vs_new() {
        let records = vec![
            make_record("r1", "2026-12-10", "Batch A", 1995, 5, 50.0, 75.2),
            make_record("r2", "2026-12-11", "Batch A", 1985, 10, 50.0, 75.6),
        ];

        assert!(is_first_shed_entry(&records, Some(2000), "Batch A", Some("r1")));
        assert!(!is_first_shed_entry(&records, Some(2000), "Batch A", Some("r2")));
        assert!(!is_first_shed_entry(&records, Some(2000), "Batch A", None));
        assert!(is_first_shed_entry(&records, None, "Batch C", None));
    }

    #[test]
    fn test_group_records_by_date_five_entries_daily_summary() {
        let mut r1 = make_record("1", "2026-12-12", "Batch A", 1995, 5, 10.0, 70.0);
        r1.egg_count_good = 270;
        r1.egg_count_damaged = 0.5;
        r1.dirty_cat1 = 0.5;
        r1.dirty_cat2 = 0.0;
        r1.stock_in_trays = 20.0;

        let mut r2 = make_record("2", "2026-12-12", "Batch B", 1998, 2, 20.0, 80.0);
        r2.egg_count_good = 540;
        r2.egg_count_damaged = 1.0;
        r2.dirty_cat1 = 0.5;
        r2.dirty_cat2 = 0.5;
        r2.stock_in_trays = 30.0;

        let mut r3 = make_record("3", "2026-12-12", "Batch C", 1999, 1, 30.0, 90.0);
        r3.egg_count_good = 870;
        r3.egg_count_damaged = 1.0;
        r3.dirty_cat1 = 0.0;
        r3.dirty_cat2 = 0.0;
        r3.stock_in_trays = 40.0;

        let mut r4 = make_record("4", "2026-12-12", "Batch D", 1997, 3, 15.0, 75.0);
        r4.egg_count_good = 420;
        r4.egg_count_damaged = 0.5;
        r4.dirty_cat1 = 0.5;
        r4.dirty_cat2 = 0.0;
        r4.stock_in_trays = 25.0;

        let mut r5 = make_record("5", "2026-12-12", "Batch E", 1996, 4, 25.0, 85.0);
        r5.egg_count_good = 705;
        r5.egg_count_damaged = 0.5;
        r5.dirty_cat1 = 0.5;
        r5.dirty_cat2 = 0.5;
        r5.stock_in_trays = 35.0;

        let r_prev = make_record("6", "2026-12-11", "Batch A", 2000, 0, 10.0, 72.0);

        let groups = group_records_by_date(vec![r1, r2, r3, r4, r5, r_prev]);
        assert_eq!(groups.len(), 2);

        // First group: 2026-12-12 with 5 entries
        let dec12 = &groups[0];
        assert_eq!(dec12.entries.len(), 5);
        assert_eq!(dec12.summary.date, "2026-12-12");
        assert_eq!(dec12.summary.entry_count, 5);
        assert!((dec12.summary.good_trays - 93.5).abs() < 1e-6);
        assert_eq!(dec12.summary.good_eggs, 2805);
        assert_eq!(dec12.summary.bad_eggs, 195);
        assert_eq!(dec12.summary.total_eggs, 3000);
        assert!((dec12.summary.damaged_trays - 3.5).abs() < 1e-6);
        assert!((dec12.summary.dirty_cat1 - 2.0).abs() < 1e-6);
        assert!((dec12.summary.dirty_cat2 - 1.0).abs() < 1e-6);
        assert!((dec12.summary.avg_yield - 80.0).abs() < 1e-6);
        assert!((dec12.summary.stock_trays - 150.0).abs() < 1e-6);
        assert_eq!(dec12.summary.mortality, 15);

        // Second group: 2026-12-11 with 1 entry
        let dec11 = &groups[1];
        assert_eq!(dec11.entries.len(), 1);
        assert_eq!(dec11.summary.date, "2026-12-11");
    }

    #[test]
    fn test_good_trays_and_total_eggs_with_defects() {
        let mut r = make_record("g1", "2026-12-13", "Batch A", 1995, 5, 53.5, 80.5);
        r.egg_count_good = 1500;
        r.egg_count_damaged = 2.0;
        r.dirty_cat1 = 1.0;
        r.dirty_cat2 = 0.5;

        assert!((record_good_trays(&r) - 50.0).abs() < 1e-6);
        assert_eq!(record_good_eggs(&r), 1500);
        assert_eq!(record_bad_eggs(&r), 105);
        assert_eq!(record_total_eggs(&r), 1605);
        assert_eq!(calc_yield_str(record_total_eggs(&r) as f64, 1995.0), "80.5");
    }

    #[test]
    fn test_group_records_by_date_sorts_entries_by_batch() {
        let records = vec![
            make_record("1", "2026-12-12", "Batch C", 1000, 0, 10.0, 80.0),
            make_record("2", "2026-12-11", "Batch D", 1000, 0, 10.0, 80.0),
            make_record("3", "2026-12-12", "batch a", 1000, 0, 10.0, 80.0),
            make_record("4", "2026-12-12", "Batch B", 1000, 0, 10.0, 80.0),
            make_record("5", "2026-12-11", "Batch A", 1000, 0, 10.0, 80.0),
        ];

        let groups = group_records_by_date(records);
        assert_eq!(groups.len(), 2);

        let dec12_batches: Vec<&str> = groups[0]
            .entries
            .iter()
            .map(|r| r.shed_name.as_str())
            .collect();
        assert_eq!(dec12_batches, vec!["batch a", "Batch B", "Batch C"]);

        let dec11_batches: Vec<&str> = groups[1]
            .entries
            .iter()
            .map(|r| r.shed_name.as_str())
            .collect();
        assert_eq!(dec11_batches, vec!["Batch A", "Batch D"]);
    }

    #[test]
    fn test_parse_and_format_summary_tray_input() {
        assert_eq!(parse_summary_tray_input("", "Total Broken Tray"), Ok(0.0));
        assert_eq!(parse_summary_tray_input("   ", "Total Broken Tray"), Ok(0.0));
        assert_eq!(parse_summary_tray_input("12.5", "Total Dirty Reg Trays"), Ok(12.5));
        assert_eq!(parse_summary_tray_input("0", "Total Dirty Large Trays"), Ok(0.0));
        assert!(parse_summary_tray_input("-1", "Total Broken Tray").is_err());
        assert!(parse_summary_tray_input("abc", "Total Dirty Reg Trays").is_err());
        assert!(parse_summary_tray_input("NaN", "Total Dirty Large Trays").is_err());
        assert_eq!(format_summary_tray_value(12.0), "12");
        assert_eq!(format_summary_tray_value(12.5), "12.5");
    }
}
