# SQL Query Examples

Best query patterns for Energy Charts WASM FDW.

## Single-Endpoint Queries

### Signal - Traffic Light System

```sql
-- Get current renewable signal
SELECT
  TO_TIMESTAMP(unix_seconds) as time,
  share as renewable_pct,
  CASE signal
    WHEN 2 THEN 'Green - Best time'
    WHEN 1 THEN 'Yellow - OK'
    WHEN 0 THEN 'Red - Avoid'
  END as recommendation
FROM fdw_energy_charts.signal
WHERE country = 'de'
ORDER BY unix_seconds DESC
LIMIT 10;
```

### Price - Find Cheapest Hours

```sql
-- Find 5 cheapest hours for energy consumption
SELECT
  TO_TIMESTAMP(unix_seconds) as time,
  ROUND(price, 2) as eur_mwh,
  EXTRACT(HOUR FROM TO_TIMESTAMP(unix_seconds)) as hour
FROM fdw_energy_charts.price
WHERE bzn = 'DE-LU'
ORDER BY price ASC
LIMIT 5;
```

### Renewable Share Forecast - Peak Solar Hours

```sql
-- Find hours with highest solar forecast (daytime only)
SELECT
  TO_TIMESTAMP(unix_seconds) as time,
  ROUND(solar_share, 1) as solar_pct,
  ROUND(ren_share, 1) as total_renewable_pct
FROM fdw_energy_charts.ren_share_forecast
WHERE solar_share IS NOT NULL  -- Exclude nighttime
ORDER BY solar_share DESC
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
  ROUND(capacity_mw / 1000, 1) as capacity_gw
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

## Cross-Endpoint Queries

### Optimal Charging Windows (Signal + Price)

```sql
-- Find cheap AND green hours for EV charging
SELECT
  TO_TIMESTAMP(s.unix_seconds) as time,
  s.signal,
  ROUND(s.share, 1) as renewable_pct,
  ROUND(p.price, 2) as price_eur_mwh
FROM fdw_energy_charts.signal s
JOIN fdw_energy_charts.price p ON s.unix_seconds = p.unix_seconds
WHERE s.signal = 2  -- Green signal only
  AND p.price < 50  -- Below 50 EUR/MWh
  AND s.country = 'de'
  AND p.bzn = 'DE-LU'
ORDER BY p.price ASC
LIMIT 10;
```

### Forecast vs Actual (Forecast + Actual)

```sql
-- Compare solar forecast vs actual production
WITH forecast AS (
  SELECT unix_seconds, forecast_mw
  FROM fdw_energy_charts.public_power_forecast
  WHERE production_type = 'solar'
),
actual AS (
  SELECT unix_seconds, power_mw
  FROM fdw_energy_charts.public_power
  WHERE production_type = 'Solar'  -- Note: capitalized in public_power
)
SELECT
  TO_TIMESTAMP(f.unix_seconds) as time,
  ROUND(f.forecast_mw, 0) as forecast_mw,
  ROUND(a.power_mw, 0) as actual_mw,
  ROUND(a.power_mw - f.forecast_mw, 0) as error_mw,
  ROUND(100.0 * (a.power_mw - f.forecast_mw) / NULLIF(f.forecast_mw, 0), 1) as error_pct
FROM forecast f
LEFT JOIN actual a ON f.unix_seconds = a.unix_seconds
ORDER BY f.unix_seconds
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
  SELECT capacity_mw as installed_mw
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
  TO_TIMESTAMP(s.unix_seconds) as time,
  s.signal,
  ROUND(s.share, 1) as renewable_pct,
  ROUND(p.price, 2) as price_eur_mwh,
  ROUND(pp.power_mw, 0) as solar_actual_mw,
  ROUND(pf.forecast_mw, 0) as solar_forecast_mw,
  CASE s.signal
    WHEN 2 THEN 'Green - Best time'
    WHEN 1 THEN 'Yellow - OK'
    WHEN 0 THEN 'Red - Avoid'
  END as recommendation
FROM fdw_energy_charts.signal s
JOIN fdw_energy_charts.price p
  ON s.unix_seconds = p.unix_seconds
  AND p.bzn = 'DE-LU'
JOIN fdw_energy_charts.public_power pp
  ON s.unix_seconds = pp.unix_seconds
  AND pp.production_type = 'Solar'
JOIN fdw_energy_charts.public_power_forecast pf
  ON s.unix_seconds = pf.unix_seconds
  AND pf.production_type = 'solar'
WHERE s.country = 'de'
ORDER BY s.unix_seconds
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
  DATE_TRUNC('hour', TO_TIMESTAMP(unix_seconds)) as hour,
  ROUND(AVG(share), 1) as avg_renewable_pct,
  COUNT(*) as data_points
FROM fdw_energy_charts.signal
WHERE country = 'de'
GROUP BY DATE_TRUNC('hour', TO_TIMESTAMP(unix_seconds))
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
  ROUND(AVG(share), 1) as avg_renewable_pct,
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
-- Verify no unexpected NULLs (except solar_share at night)
SELECT
  COUNT(*) as total_rows,
  COUNT(unix_seconds) as has_timestamp,
  COUNT(share) as has_share,
  COUNT(signal) as has_signal
FROM fdw_energy_charts.signal;

-- Verify timestamp intervals (should be 900 seconds = 15 minutes)
SELECT
  unix_seconds,
  unix_seconds - LAG(unix_seconds) OVER (ORDER BY unix_seconds) as interval_seconds
FROM fdw_energy_charts.signal
LIMIT 10;
```

---

## Related Documentation

- **[Endpoints](../endpoints/)** - Complete endpoint specifications
- **[QUICKSTART](../../QUICKSTART.md)** - Quick setup guide
- **[DEPLOYMENT_GUIDE](../guides/DEPLOYMENT_GUIDE.md)** - Deployment instructions
