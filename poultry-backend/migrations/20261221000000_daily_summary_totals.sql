-- Store custom daily summary totals entered via the Daily Summary edit dialog
CREATE TABLE IF NOT EXISTS daily_summary_totals (
    user_id VARCHAR(255) NOT NULL,
    date VARCHAR(50) NOT NULL,
    total_broken_trays DOUBLE PRECISION NOT NULL DEFAULT 0.0,
    total_dirty_reg_trays DOUBLE PRECISION NOT NULL DEFAULT 0.0,
    total_dirty_large_trays DOUBLE PRECISION NOT NULL DEFAULT 0.0,
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id, date)
);
