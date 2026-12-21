use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EggSale {
    pub id: String,
    pub date: String,
    pub party_name: String,
    pub party_id: Option<String>,
    pub quantity_boxes: i32,
    pub total_eggs: i32,
    pub size: String,
    pub gross_rate: f64,
    pub less_discount: f64,
    pub net_rate: f64,
    pub total_amount: f64,
    pub received_amount: f64,
    pub payment_mode: String,
    pub balance: f64,
    pub user_id: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BrokenEggSale {
    pub id: String,
    pub date: String,
    pub bakery_name: String,
    pub party_id: Option<String>,
    pub trays_sold: i32,
    pub rate: f64,
    pub amount: f64,
    pub payment_received: f64,
    pub return_trays: i32,
    pub empty_trays_balance: i32,
    pub balance_amount: f64,
    pub user_id: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MaterialPurchase {
    pub id: String,
    pub date: String,
    pub material_name: String,
    pub party_name: String,
    pub party_id: Option<String>,
    pub quantity_kg: f64,
    pub rate_per_kg: f64,
    pub total_amount: f64,
    pub advance_paid: f64,
    pub status: String,
    pub balance: f64,
    pub user_id: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FeedBatch {
    pub id: String,
    pub date: String,
    pub batch_id: String,
    pub feed_type: String,
    pub rate: f64,
    pub total_amount: f64,
    pub payment: f64,
    pub opening_balance: f64,
    pub closing_balance: f64,
    pub user_id: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LaborRecord {
    pub id: String,
    pub date: String,
    pub employee_name: String,
    pub employee_id: Option<String>,
    pub attendance: f64,
    pub advance_given: f64,
    pub user_id: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LaborPayrollSummary {
    pub employee_id: Option<String>,
    pub employee_name: String,
    pub daily_wage: f64,
    pub total_attendance: f64,
    pub total_earned: f64,
    pub total_advance: f64,
    pub opening_balance: f64,
    pub net_balance: f64,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Employee {
    pub id: String,
    pub name: String,
    pub role: String,
    pub daily_wage: f64,
    pub current_balance: f64,
    pub user_id: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Party {
    pub id: String,
    pub name: String,
    pub party_type: String,
    pub current_balance: f64,
    pub user_id: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DailyProduction {
    pub id: String,
    pub date: String,
    pub shed_name: String,
    pub total_trays: f64,
    pub egg_count_good: i32,
    pub egg_count_damaged: f64,
    pub dirty_cat1: f64,
    pub dirty_cat2: f64,
    pub production_percentage: f64,
    pub stock_in_trays: f64,
    pub mortality_count: i32,
    #[serde(default)]
    pub cull_count: i32,
    pub feed_consumed_kg: f64,
    #[serde(default)]
    pub flock_size: i32,
    pub notes: Option<String>,
    pub user_id: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DailySummaryTotals {
    pub date: String,
    pub total_broken_trays: f64,
    pub total_dirty_reg_trays: f64,
    pub total_dirty_large_trays: f64,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpsertDailySummaryTotals {
    pub total_broken_trays: f64,
    pub total_dirty_reg_trays: f64,
    pub total_dirty_large_trays: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[allow(dead_code)]
pub struct DashboardStats {
    pub today_sales: f64,
    pub eggs_sold_today: i32,
    pub today_purchases: f64,
    pub active_parties: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LedgerEntry {
    pub date: String,
    pub description: String,
    pub charge: f64,
    pub payment: f64,
    pub created_at: Option<String>,
}
