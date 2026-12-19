-- Store custom daily Dirty Stock (in trays) entered on the Daily Summary row
CREATE TABLE IF NOT EXISTS daily_dirty_stock (
    user_id VARCHAR(255) NOT NULL,
    date VARCHAR(50) NOT NULL,
    dirty_stock_trays DOUBLE PRECISION NOT NULL DEFAULT 0.0,
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id, date)
);
