# Endpoints Overview - Energy Charts WASM FDW

**Version:** v0.6.0 ⚠️ **BREAKING CHANGES** - See [MIGRATION.md](../../MIGRATION.md)
**Total Endpoints:** 6
**Total Columns:** 26
**Last Updated:** October 29, 2025

This directory contains detailed documentation for all Energy Charts WASM FDW endpoints.

---

## Quick Comparison

| Endpoint | Rows | Data Type | Columns | Update Freq | Response Size | Use Case |
|----------|------|-----------|---------|-------------|---------------|----------|
| **[signal](signal.md)** | 96 | Time series | 5 | 15 min | 1.8 KB | 🚦 Traffic light system for optimal energy usage timing |
| **[price](price.md)** | 96 | Time series | 3 | 15 min | 1.9 KB | 💰 Day-ahead electricity prices for cost optimization |
| **[renewable_share_forecast](renewable-share-forecast.md)** | 96 | Time series | 6 | 15 min | 2.5 KB | 🌱 Renewable energy forecast with solar/wind breakdown |
| **[public_power](public-power.md)** | 96-1,632 | Time series | 4 | 15 min | 2-12 KB | ⚡ Actual power production by source (17 types) |
| **[installed_power](installed-power.md)** | 1-1,241 | Historical | 4 | Annual | 3-10 KB | 🏭 Historical installed capacity data with sparse arrays |
| **[public_power_forecast](public-power-forecast.md)** | 96 | Time series | 4 | 15 min | 2.1 KB | 🔮 Renewable power forecasts (solar/wind) |

---

## Endpoint Categories

### Real-Time Data (15-Minute Intervals)

These endpoints provide current and near-future data updated every 15 minutes:

- **signal** - Energy usage recommendations
- **price** - Electricity pricing
- **renewable_share_forecast** - Renewable share predictions
- **public_power** - Current production levels
- **public_power_forecast** - Production forecasts

### Historical Data

- **installed_power** - Annual capacity data (1990-2023)

---

## Column Summary

**Total: 26 columns across all endpoints**

### Common Columns (Appear in Multiple Endpoints)
- `observed_at` / `forecast_at` / `data_year` - Temporal columns (TIMESTAMPTZ or TEXT)
- `production_type` - Energy source (3 endpoints)
- `country` - Country code (5 endpoints)

### Endpoint-Specific Columns (v0.6.0)
- **signal:** `renewable_share_percent`, `signal`, `postal_code`
- **price:** `price_eur_per_mwh`, `bidding_zone_code`
- **renewable_share_forecast:** `renewable_share_percent`, `solar_share_percent`, `wind_onshore_share_percent`, `wind_offshore_share_percent`
- **public_power:** `power_mw`
- **installed_power:** `capacity_gw`
- **public_power_forecast:** `forecast_mw`

**Key v0.6.0 Changes:**
- All temporal columns now use native TIMESTAMPTZ (was BIGINT)
- Unit suffixes added: `_percent`, `_eur_per_mwh`, `_gw`
- No abbreviations: `bzn` → `bidding_zone_code`

---

## Query Patterns

### Single Value Queries (= Operator)

**Returns fixed number of rows per endpoint:**

```sql
-- Signal: 96 rows
SELECT * FROM fdw_energy_charts.signal WHERE country = 'de';

-- Public power: 96 rows
SELECT * FROM fdw_energy_charts.public_power WHERE production_type = 'Solar';
```

### Multi-Value Queries (IN Clause)

**Triggers multiple API calls, returns merged results:**

```sql
-- 2 API calls → 192 rows (96 × 2)
SELECT * FROM fdw_energy_charts.public_power
WHERE production_type IN ('Solar', 'Wind');

-- 17 API calls → 1,632 rows (96 × 17 production types)
SELECT * FROM fdw_energy_charts.public_power;  -- No WHERE clause
```

### Cross-Endpoint Queries

**Combine multiple endpoints for richer analysis:**

```sql
-- Find optimal charging windows (green signal + low price)
SELECT
  s.observed_at,
  s.signal,
  s.renewable_share_percent as renewable_pct,
  p.price_eur_per_mwh as eur_mwh
FROM fdw_energy_charts.signal s
JOIN fdw_energy_charts.price p ON s.observed_at = p.observed_at
WHERE s.signal = 2 AND p.price_eur_per_mwh < 50 AND p.bidding_zone_code = 'DE-LU';
```

---

## WHERE Clause Parameters

### signal
- `country` (optional, default: 'de')
- `postal_code` (optional)

### price
- `bidding_zone_code` (optional, default: 'DE-LU')

### renewable_share_forecast
- No WHERE clause parameters (always Germany)

### public_power
- `production_type` (optional, default: all 17 types)
- Supports `=` and `IN` operators

### installed_power
- `production_type` (optional, default: all types)
- `data_year` (optional, range: 1990-2023)

### public_power_forecast
- `production_type` (optional, default: all types)
- Supports `=` and `IN` operators

---

## Performance Characteristics

### Query Response Times

- **Single endpoint:** < 2 seconds
- **With IN clause (2-3 values):** 2-4 seconds
- **With IN clause (all values):** 5-10 seconds
- **Cross-endpoint JOINs:** 3-5 seconds

### Caching Strategy

For frequently accessed data, use materialized views:

```sql
-- Create cache (refreshed every 15 minutes)
CREATE MATERIALIZED VIEW mv_signal_cache AS
SELECT * FROM fdw_energy_charts.signal WHERE country = 'de';

-- Query cache (sub-millisecond)
SELECT * FROM mv_signal_cache;
```

---

## Use Case Matrix

| Use Case | Recommended Endpoints | Query Type |
|----------|----------------------|------------|
| **EV Charging Optimization** | signal + price | JOIN |
| **Smart Home Scheduling** | signal + public_power_forecast | JOIN |
| **Cost Analysis** | price + renewable_share_forecast | JOIN |
| **Production Monitoring** | public_power + public_power_forecast | JOIN |
| **Capacity Planning** | installed_power + public_power | Historical + Current |
| **Renewable Forecasting** | renewable_share_forecast + public_power_forecast | Multiple time series |

---

## Common Query Examples

### Find Best Time for Energy-Intensive Tasks

```sql
SELECT
  s.observed_at as time,
  s.signal,
  ROUND(s.renewable_share_percent, 1) as renewable_pct,
  ROUND(p.price_eur_per_mwh, 2) as price_eur_mwh
FROM fdw_energy_charts.signal s
JOIN fdw_energy_charts.price p ON s.observed_at = p.observed_at
WHERE s.signal = 2  -- Green signal
  AND p.bidding_zone_code = 'DE-LU'
ORDER BY p.price_eur_per_mwh ASC
LIMIT 5;
```

### Compare Forecast vs Actual Production

```sql
WITH forecast AS (
  SELECT forecast_at, forecast_mw
  FROM fdw_energy_charts.public_power_forecast
  WHERE production_type = 'solar'
),
actual AS (
  SELECT observed_at, power_mw
  FROM fdw_energy_charts.public_power
  WHERE production_type = 'Solar'  -- Note: capitalized
)
SELECT
  f.forecast_at as time,
  ROUND(f.forecast_mw, 0) as forecast_mw,
  ROUND(a.power_mw, 0) as actual_mw,
  ROUND(100.0 * (a.power_mw - f.forecast_mw) / NULLIF(f.forecast_mw, 0), 1) as error_pct
FROM forecast f
LEFT JOIN actual a ON f.forecast_at = a.observed_at
LIMIT 10;
```

### Analyze Renewable Mix

```sql
WITH total AS (
  SELECT SUM(power_mw) as total_mw
  FROM fdw_energy_charts.public_power
)
SELECT
  p.production_type,
  ROUND(AVG(p.power_mw), 0) as avg_mw,
  ROUND(100.0 * AVG(p.power_mw) / t.total_mw, 1) as share_pct
FROM fdw_energy_charts.public_power p
CROSS JOIN total t
GROUP BY p.production_type, t.total_mw
ORDER BY avg_mw DESC;
```

---

## Data Quality & Validation

### Expected Row Counts

- **signal:** Always 96 rows
- **price:** Always 96 rows
- **renewable_share_forecast:** Always 96 rows
- **public_power (single type):** Always 96 rows
- **public_power (IN clause):** 96 × N rows (N = number of types)
- **installed_power:** 1-1,241 rows (depends on filters)
- **public_power_forecast:** 96 rows per production type

### Common Data Issues

**NULL Values:**
- All time series endpoints: Should have no NULLs in required fields
- `installed_power`: May have NULLs for years without data (sparse arrays)
- `postal_code` in signal: NULL unless explicitly filtered

**Timestamp Intervals:**
- Time series: 15 minutes between rows
- Verify: `observed_at - LAG(observed_at) = INTERVAL '15 minutes'`

---

## Migration Guide

### Version History

- **v0.1.0:** signal endpoint only (7 columns)
- **v0.2.0:** Added price, renewable_share_forecast; cleaned signal schema (5 columns)
- **v0.3.0:** Added public_power, installed_power
- **v0.5.0:** Added public_power_forecast with IN clause support

### Breaking Changes in v0.2.0

**signal endpoint:**
- ❌ Removed: `substitute`, `deprecated` columns
- ✅ Now: 5 columns instead of 7

**Impact:**
- `SELECT *` queries return fewer columns
- Applications must update to remove removed column references

---

## Testing Checklist

When testing endpoint integration:

- [ ] Query returns expected row count
- [ ] All columns present (no unexpected NULLs)
- [ ] Timestamps sequential (15-min intervals for time series)
- [ ] WHERE clause parameters filter correctly
- [ ] IN clause triggers multiple requests (check logs)
- [ ] Aggregations complete without errors (GROUP BY, AVG, etc.)
- [ ] JOINs with other endpoints work
- [ ] Performance acceptable (< 5 seconds for most queries)

---

## See Also

- **[CLAUDE.md](../../CLAUDE.md)** - Quick reference and development guide
- **[SQL Examples](../reference/SQL_EXAMPLES.md)** - Cross-endpoint query patterns
- **[Supabase v2 API Reference](../reference/SUPABASE_V2_API.md)** - Implementation patterns
- **[Troubleshooting Guide](../guides/TROUBLESHOOTING.md)** - Common issues and solutions
