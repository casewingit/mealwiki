CREATE TABLE IF NOT EXISTS coupang_price_cache (
 cache_key TEXT PRIMARY KEY, slug TEXT NOT NULL, side TEXT NOT NULL, keyword TEXT NOT NULL,
 product_id INTEGER, product_name TEXT NOT NULL, product_price INTEGER NOT NULL,
 weight_g INTEGER, unit_price_100g INTEGER, product_image TEXT NOT NULL DEFAULT '',
 product_url TEXT NOT NULL DEFAULT '', is_rocket INTEGER NOT NULL DEFAULT 0,
 is_free_shipping INTEGER NOT NULL DEFAULT 0, fetched_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_coupang_cache_slug ON coupang_price_cache(slug);
CREATE TABLE IF NOT EXISTS coupang_rate_gate (id INTEGER PRIMARY KEY CHECK(id=1), next_at INTEGER NOT NULL);
INSERT OR IGNORE INTO coupang_rate_gate VALUES (1,0);
CREATE TABLE IF NOT EXISTS coupang_attempts (cache_key TEXT PRIMARY KEY, attempted_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS coupang_stock_status (
 cache_key TEXT PRIMARY KEY, slug TEXT NOT NULL, side TEXT NOT NULL,
 stock_status TEXT NOT NULL, miss_streak INTEGER NOT NULL DEFAULT 0, checked_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_coupang_stock_slug ON coupang_stock_status(slug);
