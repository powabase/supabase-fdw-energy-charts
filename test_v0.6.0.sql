-- =============================================================================
-- Energy Charts FDW v0.6.0 - Local Testing Suite
-- =============================================================================

-- Clean slate
DROP SCHEMA IF EXISTS fdw_energy_charts CASCADE;
DROP SERVER IF EXISTS energy_charts_server CASCADE;

-- Create server with local WASM binary
-- NOTE: Update checksum after building v0.6.0 release
-- Get checksum: shasum -a 256 target/wasm32-unknown-unknown/release/energy_charts_fdw.wasm
CREATE SERVER energy_charts_server
  FOREIGN DATA WRAPPER wasm_wrapper
  OPTIONS (
    fdw_package_url 'http://host.docker.internal:8000/energy_charts_fdw.wasm',
    fdw_package_name 'powabase:supabase-fdw-energy-charts',
    fdw_package_version '0.6.0',
    fdw_package_checksum '<update-after-v0.6.0-build>',
    api_url 'https://api.energy-charts.info'
  );

CREATE SCHEMA IF NOT EXISTS fdw_energy_charts;

-- =============================================================================
-- TEST 1: Signal Endpoint
-- =============================================================================
\echo 'TEST 1: Signal endpoint with new column names'

CREATE FOREIGN TABLE fdw_energy_charts.signal (
  observed_at TIMESTAMPTZ,
  renewable_share_percent NUMERIC,
  signal INTEGER,
  country TEXT,
  postal_code TEXT
)
SERVER energy_charts_server
OPTIONS (object 'signal');

-- Test query with native TIMESTAMPTZ operations
SELECT
  observed_at,
  renewable_share_percent,
  signal,
  observed_at + INTERVAL '1 hour' as one_hour_later,  -- Native temporal ops!
  EXTRACT(EPOCH FROM observed_at) as unix_timestamp
FROM fdw_energy_charts.signal
WHERE country = 'de'
  AND observed_at > NOW() - INTERVAL '4 hours'
LIMIT 5;

-- =============================================================================
-- TEST 2: Price Endpoint (renamed columns)
-- =============================================================================
\echo 'TEST 2: Price endpoint with bidding_zone_code'

CREATE FOREIGN TABLE fdw_energy_charts.price (
  observed_at TIMESTAMPTZ,
  price_eur_per_mwh NUMERIC,
  bidding_zone_code TEXT
)
SERVER energy_charts_server
OPTIONS (object 'price');

SELECT
  observed_at,
  price_eur_per_mwh,
  bidding_zone_code,
  TO_CHAR(observed_at, 'YYYY-MM-DD HH24:MI') as formatted_time
FROM fdw_energy_charts.price
WHERE bidding_zone_code = 'DE-LU'  -- NEW column name!
LIMIT 5;

-- =============================================================================
-- TEST 3: Renewable Share Forecast (RENAMED TABLE!)
-- =============================================================================
\echo 'TEST 3: Renewable share forecast (renamed table + columns)'

CREATE FOREIGN TABLE fdw_energy_charts.renewable_share_forecast (
  forecast_at TIMESTAMPTZ,
  renewable_share_percent NUMERIC,
  solar_share_percent NUMERIC,
  wind_onshore_share_percent NUMERIC,
  wind_offshore_share_percent NUMERIC,
  country TEXT
)
SERVER energy_charts_server
OPTIONS (object 'renewable_share_forecast');  -- NEW table name!

-- Test NULL handling for solar (no solar at night)
SELECT
  forecast_at,
  renewable_share_percent,
  solar_share_percent,  -- May be NULL after sunset
  wind_onshore_share_percent,
  wind_offshore_share_percent,
  CASE WHEN solar_share_percent IS NULL THEN 'Night' ELSE 'Day' END as period
FROM fdw_energy_charts.renewable_share_forecast
WHERE country = 'de'
ORDER BY forecast_at
LIMIT 20;

-- =============================================================================
-- TEST 4: Public Power Endpoint
-- =============================================================================
\echo 'TEST 4: Public power endpoint'

CREATE FOREIGN TABLE fdw_energy_charts.public_power (
  observed_at TIMESTAMPTZ,
  production_type TEXT,
  power_mw NUMERIC,
  country TEXT
)
SERVER energy_charts_server
OPTIONS (object 'public_power');

-- Test aggregation with new column names
SELECT
  production_type,
  COUNT(*) as data_points,
  ROUND(AVG(power_mw), 0) as avg_power_mw,
  ROUND(MAX(power_mw), 0) as max_power_mw
FROM fdw_energy_charts.public_power
WHERE country = 'de'
  AND observed_at > NOW() - INTERVAL '1 hour'
GROUP BY production_type
ORDER BY avg_power_mw DESC
LIMIT 10;

-- =============================================================================
-- TEST 5: Installed Power Endpoint (data_year)
-- =============================================================================
\echo 'TEST 5: Installed power endpoint with data_year'

CREATE FOREIGN TABLE fdw_energy_charts.installed_power (
  data_year TEXT,
  production_type TEXT,
  capacity_gw NUMERIC,
  country TEXT
)
SERVER energy_charts_server
OPTIONS (object 'installed_power');

-- Test sparse data handling
SELECT
  data_year,
  production_type,
  ROUND(capacity_gw, 2) as capacity_gw
FROM fdw_energy_charts.installed_power
WHERE country = 'de'
  AND data_year IN ('2023', '2024', '2025')
ORDER BY data_year DESC, capacity_gw DESC
LIMIT 15;

-- =============================================================================
-- TEST 6: Public Power Forecast Endpoint
-- =============================================================================
\echo 'TEST 6: Public power forecast endpoint'

CREATE FOREIGN TABLE fdw_energy_charts.public_power_forecast (
  forecast_at TIMESTAMPTZ,
  production_type TEXT,
  forecast_mw NUMERIC,
  country TEXT
)
SERVER energy_charts_server
OPTIONS (object 'public_power_forecast');

-- Test multi-request with IN clause (triggers 2 API calls)
SELECT
  production_type,
  COUNT(*) as forecast_points,
  ROUND(AVG(forecast_mw), 0) as avg_forecast_mw
FROM fdw_energy_charts.public_power_forecast
WHERE country = 'de'
  AND production_type IN ('solar', 'wind_onshore')  -- Triggers 2 API requests!
GROUP BY production_type;

-- =============================================================================
-- TEST 7: Cross-Endpoint JOIN (TIMESTAMPTZ enables this!)
-- =============================================================================
\echo 'TEST 7: Join signal and price on timestamp'

SELECT
  s.observed_at,
  s.renewable_share_percent,
  s.signal,
  p.price_eur_per_mwh,
  CASE
    WHEN s.signal = 2 AND p.price_eur_per_mwh < 50 THEN 'Good time to consume'
    WHEN s.signal = 0 AND p.price_eur_per_mwh > 100 THEN 'Expensive non-renewable'
    ELSE 'Normal'
  END as market_insight
FROM fdw_energy_charts.signal s
JOIN fdw_energy_charts.price p
  ON s.observed_at = p.observed_at  -- Native TIMESTAMPTZ join!
WHERE s.country = 'de'
  AND p.bidding_zone_code = 'DE-LU'
LIMIT 10;

-- =============================================================================
-- VALIDATION TESTS
-- =============================================================================

-- Test 8: Verify TIMESTAMPTZ type
\echo 'TEST 8: Verify column types'
SELECT
  column_name,
  data_type,
  udt_name
FROM information_schema.columns
WHERE table_schema = 'fdw_energy_charts'
  AND table_name = 'signal'
ORDER BY ordinal_position;

-- Test 9: Verify old column names are rejected
\echo 'TEST 9: Verify old column names rejected (should ERROR)'
\echo 'Skipping actual error test - would break script execution'
-- This should fail:
-- SELECT unix_seconds FROM fdw_energy_charts.signal LIMIT 1;
-- SELECT bzn FROM fdw_energy_charts.price LIMIT 1;

-- Test 10: Performance check
\echo 'TEST 10: Query performance'
\timing on
SELECT COUNT(*) FROM fdw_energy_charts.signal WHERE country = 'de';
\timing off

\echo '==============================================================================='
\echo 'TEST SUITE COMPLETE'
\echo 'Expected results:'
\echo '  - All queries return data successfully'
\echo '  - All TIMESTAMPTZ columns have type "timestamp with time zone"'
\echo '  - Native temporal operations work (INTERVAL, JOIN on timestamp)'
\echo '  - Old column names are rejected with errors'
\echo '  - Query times < 2 seconds per endpoint'
\echo '==============================================================================='
