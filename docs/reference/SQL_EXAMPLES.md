# SQL Query Examples

Best query patterns for Energy Charts WASM FDW.

## Single-Endpoint Queries

### Signal - Traffic Light System

```sql
-- Get current renewable signal
SELECT
  observed_at as time,
  renewable_share_percent as renewable_pct,
  CASE signal
    WHEN 2 THEN 'Green - Best time'
    WHEN 1 THEN 'Yellow - OK'
    WHEN 0 THEN 'Red - Avoid'
  END as recommendation
FROM fdw_energy_charts.signal
WHERE country = 'de'
ORDER BY observed_at DESC
LIMIT 10;
```

### Price - Find Cheapest Hours

```sql
-- Find 5 cheapest hours for energy consumption
SELECT
  observed_at as time,
  ROUND(price_eur_per_mwh, 2) as eur_mwh,
  EXTRACT(HOUR FROM observed_at) as hour
FROM fdw_energy_charts.price
WHERE bidding_zone_code = 'DE-LU'
ORDER BY price_eur_per_mwh ASC
LIMIT 5;
```

### Renewable Share Forecast - Peak Solar Hours

```sql
-- Find hours with highest solar forecast (daytime only)
SELECT
  forecast_at as time,
  ROUND(solar_share_percent, 1) as solar_pct,
  ROUND(renewable_share_percent, 1) as total_renewable_pct
FROM fdw_energy_charts.renewable_share_forecast
WHERE solar_share_percent IS NOT NULL  -- Exclude nighttime
ORDER BY solar_share_percent DESC
LIMIT 10;
```

### Public Power - Production Mix

```sql
-- Compare renewable energy sources (IN clause = 3 API calls)
SELECT
  production_type,
  ROUND(AVG(power_mw), 0) as avg_mw,
  ROUND(MAX(power_mw), 0) as peak_mw
FROM fdw_energy_charts.public_power
WHERE production_type IN ('Solar', 'Wind onshore', 'Wind offshore')
GROUP BY production_type
ORDER BY avg_mw DESC;
```

### Installed Power - Capacity Growth

```sql
-- Track solar capacity growth over time
SELECT
  data_year,
  ROUND(capacity_gw, 1) as capacity_gw
FROM fdw_energy_charts.installed_power
WHERE production_type = 'Solar'
  AND data_year BETWEEN '2015' AND '2023'
ORDER BY data_year;
```

### Public Power Forecast - Compare Solar Forecasts

```sql
-- Get solar and wind forecasts (2 API calls)
SELECT
  production_type,
  ROUND(AVG(forecast_mw), 0) as avg_forecast_mw
FROM fdw_energy_charts.public_power_forecast
WHERE production_type IN ('solar', 'wind_onshore')
GROUP BY production_type;
```

---

## Native TIMESTAMPTZ Operations (v0.6.0+)

All temporal columns are now native TIMESTAMPTZ, enabling powerful PostgreSQL date/time operations without conversions:

### Interval Arithmetic

```sql
-- Get data from last 4 hours (no TO_TIMESTAMP needed!)
SELECT observed_at, renewable_share_percent, signal
FROM fdw_energy_charts.signal
WHERE country = 'de'
  AND observed_at > NOW() - INTERVAL '4 hours'
ORDER BY observed_at DESC;

-- Find tomorrow's morning forecast
SELECT forecast_at, solar_share_percent
FROM fdw_energy_charts.renewable_share_forecast
WHERE forecast_at BETWEEN
  DATE_TRUNC('day', NOW() + INTERVAL '1 day') + INTERVAL '6 hours'
  AND DATE_TRUNC('day', NOW() + INTERVAL '1 day') + INTERVAL '12 hours'
ORDER BY forecast_at;
```

### Native Time Extraction

```sql
-- Group by hour of day (no conversions!)
SELECT
  EXTRACT(HOUR FROM observed_at) as hour_of_day,
  ROUND(AVG(renewable_share_percent), 1) as avg_renewable_pct,
  COUNT(*) as samples
FROM fdw_energy_charts.signal
WHERE country = 'de'
GROUP BY EXTRACT(HOUR FROM observed_at)
ORDER BY hour_of_day;
```

### Timezone Operations

```sql
-- Convert to local timezone
SELECT
  observed_at AT TIME ZONE 'Europe/Berlin' as berlin_time,
  price_eur_per_mwh
FROM fdw_energy_charts.price
WHERE bidding_zone_code = 'DE-LU'
LIMIT 10;
```

### Direct TIMESTAMPTZ JOINs

```sql
-- Native join without conversions (cleaner + faster!)
SELECT
  s.observed_at,
  s.renewable_share_percent,
  p.price_eur_per_mwh
FROM fdw_energy_charts.signal s
JOIN fdw_energy_charts.price p ON s.observed_at = p.observed_at
WHERE s.country = 'de'
  AND p.bidding_zone_code = 'DE-LU'
ORDER BY s.observed_at DESC
LIMIT 10;
```

---

## Cross-Endpoint Queries

### Optimal Charging Windows (Signal + Price)

```sql
-- Find cheap AND green hours for EV charging
SELECT
  s.observed_at as time,
  s.signal,
  ROUND(s.renewable_share_percent, 1) as renewable_pct,
  ROUND(p.price_eur_per_mwh, 2) as price_eur_mwh
FROM fdw_energy_charts.signal s
JOIN fdw_energy_charts.price p ON s.observed_at = p.observed_at
WHERE s.signal = 2  -- Green signal only
  AND p.price_eur_per_mwh < 50  -- Below 50 EUR/MWh
  AND s.country = 'de'
  AND p.bidding_zone_code = 'DE-LU'
ORDER BY p.price_eur_per_mwh ASC
LIMIT 10;
```

### Forecast vs Actual (Forecast + Actual)

```sql
-- Compare solar forecast vs actual production
WITH forecast AS (
  SELECT forecast_at, forecast_mw
  FROM fdw_energy_charts.public_power_forecast
  WHERE production_type = 'solar'
),
actual AS (
  SELECT observed_at, power_mw
  FROM fdw_energy_charts.public_power
  WHERE production_type = 'Solar'  -- Note: capitalized in public_power
)
SELECT
  f.forecast_at as time,
  ROUND(f.forecast_mw, 0) as forecast_mw,
  ROUND(a.power_mw, 0) as actual_mw,
  ROUND(a.power_mw - f.forecast_mw, 0) as error_mw,
  ROUND(100.0 * (a.power_mw - f.forecast_mw) / NULLIF(f.forecast_mw, 0), 1) as error_pct
FROM forecast f
LEFT JOIN actual a ON f.forecast_at = a.observed_at
ORDER BY f.forecast_at
LIMIT 10;
```

### Capacity Factor Analysis (Installed + Actual)

```sql
-- Calculate solar capacity factor (actual vs installed)
WITH production AS (
  SELECT AVG(power_mw) as avg_production_mw
  FROM fdw_energy_charts.public_power
  WHERE production_type = 'Solar'
),
capacity AS (
  SELECT capacity_gw * 1000 as installed_mw
  FROM fdw_energy_charts.installed_power
  WHERE production_type = 'Solar'
    AND data_year = '2023'
)
SELECT
  ROUND(p.avg_production_mw, 0) as avg_production_mw,
  ROUND(c.installed_mw, 0) as installed_mw,
  ROUND(100.0 * p.avg_production_mw / c.installed_mw, 1) as capacity_factor_pct
FROM production p
CROSS JOIN capacity c;
```

### Energy Dashboard (All Real-Time Endpoints)

```sql
-- Complete real-time energy dashboard
SELECT
  s.observed_at as time,
  s.signal,
  ROUND(s.renewable_share_percent, 1) as renewable_pct,
  ROUND(p.price_eur_per_mwh, 2) as price_eur_mwh,
  ROUND(pp.power_mw, 0) as solar_actual_mw,
  ROUND(pf.forecast_mw, 0) as solar_forecast_mw,
  CASE s.signal
    WHEN 2 THEN 'Green - Best time'
    WHEN 1 THEN 'Yellow - OK'
    WHEN 0 THEN 'Red - Avoid'
  END as recommendation
FROM fdw_energy_charts.signal s
JOIN fdw_energy_charts.price p
  ON s.observed_at = p.observed_at
  AND p.bidding_zone_code = 'DE-LU'
JOIN fdw_energy_charts.public_power pp
  ON s.observed_at = pp.observed_at
  AND pp.production_type = 'Solar'
JOIN fdw_energy_charts.public_power_forecast pf
  ON s.observed_at = pf.forecast_at
  AND pf.production_type = 'solar'
WHERE s.country = 'de'
ORDER BY s.observed_at
LIMIT 10;
```

---

## Performance Patterns

### Use WHERE Clause Pushdown

```sql
-- ✅ Good: Pushed to API (1 API call)
SELECT * FROM fdw_energy_charts.public_power
WHERE production_type = 'Solar';

-- ❌ Bad: Fetches all data then filters (17 API calls)
SELECT * FROM fdw_energy_charts.public_power
WHERE LOWER(production_type) = 'solar';
```

### Use IN Clause for Multiple Types

```sql
-- ✅ Efficient: 2 API calls
SELECT * FROM fdw_energy_charts.public_power
WHERE production_type IN ('Solar', 'Wind onshore');

-- ❌ Inefficient: Multiple queries
SELECT * FROM fdw_energy_charts.public_power WHERE production_type = 'Solar'
UNION ALL
SELECT * FROM fdw_energy_charts.public_power WHERE production_type = 'Wind onshore';
```

### Materialized Views for Caching

```sql
-- Create materialized view (refresh every 15 min)
CREATE MATERIALIZED VIEW mv_current_signal AS
SELECT * FROM fdw_energy_charts.signal WHERE country = 'de';

-- Refresh periodically
REFRESH MATERIALIZED VIEW mv_current_signal;

-- Query cache (sub-millisecond response)
SELECT * FROM mv_current_signal WHERE signal = 2;
```

---

## Aggregation Patterns

### Time-Based Aggregations

```sql
-- Hourly renewable share averages
SELECT
  DATE_TRUNC('hour', observed_at) as hour,
  ROUND(AVG(renewable_share_percent), 1) as avg_renewable_pct,
  COUNT(*) as data_points
FROM fdw_energy_charts.signal
WHERE country = 'de'
GROUP BY DATE_TRUNC('hour', observed_at)
ORDER BY hour;
```

### Production Mix Percentages

```sql
-- Calculate renewable mix percentages
WITH total_production AS (
  SELECT SUM(power_mw) as total_mw
  FROM fdw_energy_charts.public_power
)
SELECT
  p.production_type,
  ROUND(AVG(p.power_mw), 0) as avg_mw,
  ROUND(100.0 * AVG(p.power_mw) / t.total_mw, 1) as share_pct
FROM fdw_energy_charts.public_power p
CROSS JOIN total_production t
GROUP BY p.production_type, t.total_mw
ORDER BY avg_mw DESC;
```

### Signal Distribution

```sql
-- Analyze signal distribution
SELECT
  signal,
  COUNT(*) as count,
  ROUND(AVG(renewable_share_percent), 1) as avg_renewable_pct,
  ROUND(100.0 * COUNT(*) / SUM(COUNT(*)) OVER (), 1) as pct_of_day
FROM fdw_energy_charts.signal
WHERE country = 'de'
GROUP BY signal
ORDER BY signal;
```

---

## Testing Queries

### Verify Row Counts

```sql
-- Signal: Should return 96
SELECT COUNT(*) FROM fdw_energy_charts.signal WHERE country = 'de';

-- Public power with filter: Should return 96
SELECT COUNT(*) FROM fdw_energy_charts.public_power WHERE production_type = 'Solar';

-- Public power with IN clause: Should return 192 (96 × 2)
SELECT production_type, COUNT(*)
FROM fdw_energy_charts.public_power
WHERE production_type IN ('Solar', 'Wind onshore')
GROUP BY production_type;
```

### Check Data Quality

```sql
-- Verify no unexpected NULLs (except solar_share_percent at night)
SELECT
  COUNT(*) as total_rows,
  COUNT(observed_at) as has_timestamp,
  COUNT(renewable_share_percent) as has_share,
  COUNT(signal) as has_signal
FROM fdw_energy_charts.signal;

-- Verify timestamp intervals (should be 15 minutes)
SELECT
  observed_at,
  observed_at - LAG(observed_at) OVER (ORDER BY observed_at) as interval
FROM fdw_energy_charts.signal
LIMIT 10;
```

---

## Related Documentation

- **[Endpoints](../endpoints/)** - Complete endpoint specifications
- **[QUICKSTART](../../QUICKSTART.md)** - Quick setup guide
- **[DEPLOYMENT_GUIDE](../guides/DEPLOYMENT_GUIDE.md)** - Deployment instructions
