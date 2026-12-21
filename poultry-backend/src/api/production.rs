use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::api::models::{
    CreateDailyProduction, DailyDirtyStock, DailyProduction, DailySummaryTotals,
    UpsertDailyDirtyStock, UpsertDailySummaryTotals,
};
use crate::auth::AuthenticatedUser;

pub async fn get_daily_production(
    user: AuthenticatedUser,
    State(pool): State<PgPool>,
) -> Result<Json<Vec<DailyProduction>>, (StatusCode, String)> {
    let records = sqlx::query_as::<_, DailyProduction>(
        r#"SELECT id, date, shed_name, total_trays, egg_count_good, egg_count_damaged, dirty_cat1, dirty_cat2, production_percentage, stock_in_trays, mortality_count, cull_count, feed_consumed_kg, flock_size, notes, user_id, created_at 
           FROM daily_production WHERE user_id = $1 ORDER BY date DESC, LOWER(shed_name) ASC, created_at DESC"#,
    )
    .bind(&user.user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(records))
}

pub async fn create_daily_production(
    user: AuthenticatedUser,
    State(pool): State<PgPool>,
    Json(payload): Json<CreateDailyProduction>,
) -> Result<Json<DailyProduction>, (StatusCode, String)> {
    let record = sqlx::query_as::<_, DailyProduction>(
        r#"INSERT INTO daily_production (
            date, shed_name, total_trays, egg_count_good, egg_count_damaged, dirty_cat1, dirty_cat2, production_percentage, stock_in_trays, mortality_count, cull_count, feed_consumed_kg, flock_size, notes, user_id
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15) 
        RETURNING id, date, shed_name, total_trays, egg_count_good, egg_count_damaged, dirty_cat1, dirty_cat2, production_percentage, stock_in_trays, mortality_count, cull_count, feed_consumed_kg, flock_size, notes, user_id, created_at"#,
    )
    .bind(&payload.date)
    .bind(&payload.shed_name)
    .bind(payload.total_trays)
    .bind(payload.egg_count_good)
    .bind(payload.egg_count_damaged)
    .bind(payload.dirty_cat1)
    .bind(payload.dirty_cat2)
    .bind(payload.production_percentage)
    .bind(payload.stock_in_trays)
    .bind(payload.mortality_count)
    .bind(payload.cull_count)
    .bind(payload.feed_consumed_kg)
    .bind(payload.flock_size)
    .bind(&payload.notes)
    .bind(&user.user_id)
    .fetch_one(&pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(record))
}

pub async fn update_daily_production(
    Path(id): Path<Uuid>,
    user: AuthenticatedUser,
    State(pool): State<PgPool>,
    Json(p): Json<DailyProduction>,
) -> Result<Json<DailyProduction>, (StatusCode, String)> {
    let record = sqlx::query_as::<_, DailyProduction>(
        r#"UPDATE daily_production SET 
            date=$1, shed_name=$2, total_trays=$3, egg_count_good=$4, egg_count_damaged=$5, dirty_cat1=$6, dirty_cat2=$7, production_percentage=$8, stock_in_trays=$9, mortality_count=$10, cull_count=$11, feed_consumed_kg=$12, flock_size=$13, notes=$14
        WHERE id=$15 AND user_id = $16 
        RETURNING id, date, shed_name, total_trays, egg_count_good, egg_count_damaged, dirty_cat1, dirty_cat2, production_percentage, stock_in_trays, mortality_count, cull_count, feed_consumed_kg, flock_size, notes, user_id, created_at"#,
    )
    .bind(p.date)
    .bind(p.shed_name)
    .bind(p.total_trays)
    .bind(p.egg_count_good)
    .bind(p.egg_count_damaged)
    .bind(p.dirty_cat1)
    .bind(p.dirty_cat2)
    .bind(p.production_percentage)
    .bind(p.stock_in_trays)
    .bind(p.mortality_count)
    .bind(p.cull_count)
    .bind(p.feed_consumed_kg)
    .bind(p.flock_size)
    .bind(p.notes)
    .bind(id)
    .bind(&user.user_id)
    .fetch_one(&pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(record))
}

pub async fn delete_daily_production(
    Path(id): Path<Uuid>,
    user: AuthenticatedUser,
    State(pool): State<PgPool>,
) -> Result<StatusCode, (StatusCode, String)> {
    sqlx::query("DELETE FROM daily_production WHERE id=$1 AND user_id = $2")
        .bind(id)
        .bind(&user.user_id)
        .execute(&pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_daily_dirty_stock(
    user: AuthenticatedUser,
    State(pool): State<PgPool>,
) -> Result<Json<Vec<DailyDirtyStock>>, (StatusCode, String)> {
    let records = sqlx::query_as::<_, DailyDirtyStock>(
        r#"SELECT date, dirty_stock_trays, updated_at
           FROM daily_dirty_stock
           WHERE user_id = $1
           ORDER BY date DESC"#,
    )
    .bind(&user.user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(records))
}

pub async fn upsert_daily_dirty_stock(
    Path(date): Path<String>,
    user: AuthenticatedUser,
    State(pool): State<PgPool>,
    Json(payload): Json<UpsertDailyDirtyStock>,
) -> Result<Json<DailyDirtyStock>, (StatusCode, String)> {
    let trimmed_date = date.trim();
    if trimmed_date.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Date is required".to_string()));
    }
    if !payload.dirty_stock_trays.is_finite() || payload.dirty_stock_trays < 0.0 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Dirty stock trays must be a non-negative number".to_string(),
        ));
    }

    let record = sqlx::query_as::<_, DailyDirtyStock>(
        r#"INSERT INTO daily_dirty_stock (user_id, date, dirty_stock_trays, updated_at)
           VALUES ($1, $2, $3, CURRENT_TIMESTAMP)
           ON CONFLICT (user_id, date)
           DO UPDATE SET dirty_stock_trays = EXCLUDED.dirty_stock_trays, updated_at = CURRENT_TIMESTAMP
           RETURNING date, dirty_stock_trays, updated_at"#,
    )
    .bind(&user.user_id)
    .bind(trimmed_date)
    .bind(payload.dirty_stock_trays)
    .fetch_one(&pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(record))
}

fn validate_non_negative_tray(value: f64, field_name: &str) -> Result<(), (StatusCode, String)> {
    if !value.is_finite() || value < 0.0 {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("{field_name} must be a non-negative number"),
        ));
    }
    Ok(())
}

pub async fn get_daily_summary_totals(
    user: AuthenticatedUser,
    State(pool): State<PgPool>,
) -> Result<Json<Vec<DailySummaryTotals>>, (StatusCode, String)> {
    let records = sqlx::query_as::<_, DailySummaryTotals>(
        r#"SELECT date, total_broken_trays, total_dirty_reg_trays, total_dirty_large_trays, updated_at
           FROM daily_summary_totals
           WHERE user_id = $1
           ORDER BY date DESC"#,
    )
    .bind(&user.user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(records))
}

pub async fn upsert_daily_summary_totals(
    Path(date): Path<String>,
    user: AuthenticatedUser,
    State(pool): State<PgPool>,
    Json(payload): Json<UpsertDailySummaryTotals>,
) -> Result<Json<DailySummaryTotals>, (StatusCode, String)> {
    let trimmed_date = date.trim();
    if trimmed_date.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Date is required".to_string()));
    }
    validate_non_negative_tray(payload.total_broken_trays, "Total Broken Tray")?;
    validate_non_negative_tray(payload.total_dirty_reg_trays, "Total Dirty Reg Trays")?;
    validate_non_negative_tray(payload.total_dirty_large_trays, "Total Dirty Large Trays")?;

    let record = sqlx::query_as::<_, DailySummaryTotals>(
        r#"INSERT INTO daily_summary_totals (
               user_id, date, total_broken_trays, total_dirty_reg_trays, total_dirty_large_trays, updated_at
           )
           VALUES ($1, $2, $3, $4, $5, CURRENT_TIMESTAMP)
           ON CONFLICT (user_id, date)
           DO UPDATE SET
               total_broken_trays = EXCLUDED.total_broken_trays,
               total_dirty_reg_trays = EXCLUDED.total_dirty_reg_trays,
               total_dirty_large_trays = EXCLUDED.total_dirty_large_trays,
               updated_at = CURRENT_TIMESTAMP
           RETURNING date, total_broken_trays, total_dirty_reg_trays, total_dirty_large_trays, updated_at"#,
    )
    .bind(&user.user_id)
    .bind(trimmed_date)
    .bind(payload.total_broken_trays)
    .bind(payload.total_dirty_reg_trays)
    .bind(payload.total_dirty_large_trays)
    .fetch_one(&pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(record))
}
