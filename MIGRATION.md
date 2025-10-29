# Migration Guide: v0.5.0 → v0.6.0

⚠️ **BREAKING CHANGES** - This release requires recreating all foreign tables and updating all queries.

## Overview

Version 0.6.0 introduces breaking changes to achieve **100% compliance** with PostgreSQL and Supabase best practices for foreign data wrapper schema design.

### What Changed

1. **All temporal columns**: BIGINT `unix_seconds` → TIMESTAMPTZ (`observed_at`, `forecast_at`, or `data_year`)
2. **Table rename**: `ren_share_forecast` → `renewable_share_forecast`
3. **22 column renames** across 6 endpoints for standards compliance
4. **Native PostgreSQL temporal support** enabled

### Why These Changes?

The v0.5.0 schema had 23 violations of the Powabase Database Schema Design Standards:

- **Temporal fields as BIGINT**: Prevented native PostgreSQL temporal operations
- **Missing unit suffixes**: `price` → `price_eur_per_mwh`, `share` → `renewable_share_percent`
- **Abbreviations**: `bzn` → `bidding_zone_code`, `ren_` → `renewable_`
- **Generic names**: `year` → `data_year` (contextualized)

v0.6.0 fixes all violations and provides:
- ✅ Native TIMESTAMPTZ operations (INTERVAL, date arithmetic, timezone support)
- ✅ Cross-endpoint JOINs on timestamps
- ✅ Consistent naming matching 8M+ row MaStR database patterns
- ✅ AI-friendly schema for LLM query generation

---

## Complete Column Mapping

### Signal Endpoint
| v0.5.0 Column | v0.5.0 Type | v0.6.0 Column | v0.6.0 Type |
|---------------|-------------|---------------|-------------|
| `unix_seconds` | BIGINT | `observed_at` | TIMESTAMPTZ |
| `share` | NUMERIC | `renewable_share_percent` | NUMERIC |
| `signal` | INTEGER | `signal` | INTEGER _(no change)_ |
| `country` | TEXT | `country` | TEXT _(no change)_ |
| `postal_code` | TEXT | `postal_code` | TEXT _(no change)_ |

### Price Endpoint
| v0.5.0 Column | v0.5.0 Type | v0.6.0 Column | v0.6.0 Type |
|---------------|-------------|---------------|-------------|
| `unix_seconds` | BIGINT | `observed_at` | TIMESTAMPTZ |
| `price` | NUMERIC | `price_eur_per_mwh` | NUMERIC |
| `bzn` | TEXT | `bidding_zone_code` | TEXT |

### Renewable Share Forecast Endpoint ⚠️ TABLE RENAMED

**Table Name Change**: `ren_share_forecast` → `renewable_share_forecast`

| v0.5.0 Column | v0.5.0 Type | v0.6.0 Column | v0.6.0 Type |
|---------------|-------------|---------------|-------------|
| `unix_seconds` | BIGINT | `forecast_at` | TIMESTAMPTZ |
| `ren_share` | NUMERIC | `renewable_share_percent` | NUMERIC |
| `solar_share` | NUMERIC | `solar_share_percent` | NUMERIC |
| `wind_onshore_share` | NUMERIC | `wind_onshore_share_percent` | NUMERIC |
| `wind_offshore_share` | NUMERIC | `wind_offshore_share_percent` | NUMERIC |
| `country` | TEXT | `country` | TEXT _(no change)_ |

### Public Power Endpoint
| v0.5.0 Column | v0.5.0 Type | v0.6.0 Column | v0.6.0 Type |
|---------------|-------------|---------------|-------------|
| `unix_seconds` | BIGINT | `observed_at` | TIMESTAMPTZ |
| `production_type` | TEXT | `production_type` | TEXT _(no change)_ |
| `power_mw` | NUMERIC | `power_mw` | NUMERIC _(no change)_ |
| `country` | TEXT | `country` | TEXT _(no change)_ |

### Installed Power Endpoint
| v0.5.0 Column | v0.5.0 Type | v0.6.0 Column | v0.6.0 Type |
|---------------|-------------|---------------|-------------|
| `year` | TEXT | `data_year` | TEXT |
| `production_type` | TEXT | `production_type` | TEXT _(no change)_ |
| `capacity_gw` | NUMERIC | `capacity_gw` | NUMERIC _(no change)_ |
| `country` | TEXT | `country` | TEXT _(no change)_ |

### Public Power Forecast Endpoint
| v0.5.0 Column | v0.5.0 Type | v0.6.0 Column | v0.6.0 Type |
|---------------|-------------|---------------|-------------|
| `unix_seconds` | BIGINT | `forecast_at` | TIMESTAMPTZ |
| `production_type` | TEXT | `production_type` | TEXT _(no change)_ |
| `forecast_mw` | NUMERIC | `forecast_mw` | NUMERIC _(no change)_ |
| `country` | TEXT | `country` | TEXT _(no change)_ |

---

## Migration Steps

### Step 1: Back Up Existing Queries

Save your current queries and table definitions for reference:

```sql
-- Export existing foreign table definitions
\d+ fdw_energy_charts.signal
\d+ fdw_energy_charts.price
-- ... repeat for all tables
```

### Step 2: Drop Old Foreign Tables

```sql
-- This will drop all 6 foreign tables in the schema
DROP SCHEMA IF EXISTS fdw_energy_charts CASCADE;
```

### Step 3: Update Server to v0.6.0

```sql
-- Update the FDW server configuration
ALTER SERVER energy_charts_server OPTIONS (
  SET fdw_package_version '0.6.0'
);

-- Note: Get latest checksum from GitHub Releases
-- https://github.com/powabase/supabase-fdw-energy-charts/releases/latest
```

### Step 4: Recreate Foreign Tables

Recreate all foreign tables with the new v0.6.0 schemas.

**See [QUICKSTART.md](QUICKSTART.md)** for complete schemas for all 6 endpoints.

Quick example:
```sql
CREATE SCHEMA IF NOT EXISTS fdw_energy_charts;

-- Signal endpoint (new schema)
CREATE FOREIGN TABLE fdw_energy_charts.signal (
  observed_at TIMESTAMPTZ,           -- Was: unix_seconds BIGINT
  renewable_share_percent NUMERIC,   -- Was: share NUMERIC
  signal INTEGER,
  country TEXT,
  postal_code TEXT
)
SERVER energy_charts_server
OPTIONS (object 'signal');

-- Repeat for all 6 endpoints - see QUICKSTART.md
```

### Step 5: Update Application Queries

Update all SQL queries to use new column names. See [Query Examples](#query-examples-before--after) below.

### Step 6: Test

Run comprehensive tests to verify migration:

- [ ] All 6 foreign tables created successfully
- [ ] All queries return data (no empty results)
- [ ] TIMESTAMPTZ columns show correct timestamps (not NULL)
- [ ] Native temporal operations work (INTERVAL, EXTRACT, date arithmetic)
- [ ] Cross-endpoint JOINs work on TIMESTAMPTZ fields
- [ ] Application queries updated and tested
- [ ] Performance acceptable (query times < 2 seconds per endpoint)

---

## Query Examples: Before & After

### Example 1: Basic Signal Query

**Before (v0.5.0):**
```sql
SELECT
  TO_TIMESTAMP(unix_seconds) as time,
  share as renewable_pct,
  signal
FROM fdw_energy_charts.signal
WHERE country = 'de'
LIMIT 10;
```

**After (v0.6.0):**
```sql
SELECT
  observed_at as time,  -- Native TIMESTAMPTZ!
  renewable_share_percent as renewable_pct,
  signal
FROM fdw_energy_charts.signal
WHERE country = 'de'
LIMIT 10;
```

**New Capabilities** (impossible in v0.5.0):
```sql
-- Date arithmetic
WHERE observed_at > NOW() - INTERVAL '4 hours'

-- Date range
WHERE observed_at BETWEEN '2025-10-29 00:00' AND '2025-10-29 23:59'

-- Extract time components
SELECT EXTRACT(HOUR FROM observed_at) as hour, COUNT(*)
FROM fdw_energy_charts.signal
GROUP BY hour;
```

### Example 2: Price Queries

**Before (v0.5.0):**
```sql
SELECT
  TO_TIMESTAMP(unix_seconds) as time,
  price as eur_per_mwh,
  bzn as zone
FROM fdw_energy_charts.price
WHERE bzn = 'DE-LU'
LIMIT 5;
```

**After (v0.6.0):**
```sql
SELECT
  observed_at as time,
  price_eur_per_mwh as eur_per_mwh,
  bidding_zone_code as zone
FROM fdw_energy_charts.price
WHERE bidding_zone_code = 'DE-LU'
LIMIT 5;
```

### Example 3: Renewable Share Forecast (TABLE RENAMED!)

**Before (v0.5.0):**
```sql
SELECT
  TO_TIMESTAMP(unix_seconds) as forecast_time,
  ren_share,
  solar_share,
  wind_onshore_share
FROM fdw_energy_charts.ren_share_forecast  -- Old table name
WHERE country = 'de'
LIMIT 10;
```

**After (v0.6.0):**
```sql
SELECT
  forecast_at as forecast_time,
  renewable_share_percent,
  solar_share_percent,
  wind_onshore_share_percent
FROM fdw_energy_charts.renewable_share_forecast  -- New table name!
WHERE country = 'de'
LIMIT 10;
```

### Example 4: Public Power Aggregation

**Before (v0.5.0):**
```sql
SELECT
  production_type,
  ROUND(AVG(power_mw), 0) as avg_power
FROM fdw_energy_charts.public_power
WHERE country = 'de'
GROUP BY production_type
ORDER BY avg_power DESC;
```

**After (v0.6.0):**
```sql
-- Column names unchanged, but can now filter by time natively
SELECT
  production_type,
  ROUND(AVG(power_mw), 0) as avg_power
FROM fdw_energy_charts.public_power
WHERE country = 'de'
  AND observed_at > NOW() - INTERVAL '1 hour'  -- NEW: Native time filter!
GROUP BY production_type
ORDER BY avg_power DESC;
```

### Example 5: Installed Capacity

**Before (v0.5.0):**
```sql
SELECT
  year,
  production_type,
  capacity_gw
FROM fdw_energy_charts.installed_power
WHERE country = 'de'
  AND year IN ('2023', '2024', '2025')
ORDER BY year DESC, capacity_gw DESC;
```

**After (v0.6.0):**
```sql
SELECT
  data_year,  -- Renamed from 'year'
  production_type,
  capacity_gw
FROM fdw_energy_charts.installed_power
WHERE country = 'de'
  AND data_year IN ('2023', '2024', '2025')
ORDER BY data_year DESC, capacity_gw DESC;
```

### Example 6: Production Forecast

**Before (v0.5.0):**
```sql
SELECT
  production_type,
  COUNT(*) as forecast_points,
  ROUND(AVG(forecast_mw), 0) as avg_forecast
FROM fdw_energy_charts.public_power_forecast
WHERE country = 'de'
  AND production_type IN ('solar', 'wind_onshore')
GROUP BY production_type;
```

**After (v0.6.0):**
```sql
-- Same query, but 'forecast_at' is now TIMESTAMPTZ (was unix_seconds)
SELECT
  production_type,
  COUNT(*) as forecast_points,
  ROUND(AVG(forecast_mw), 0) as avg_forecast,
  MIN(forecast_at) as first_forecast,  -- NEW: Can use timestamp directly
  MAX(forecast_at) as last_forecast
FROM fdw_energy_charts.public_power_forecast
WHERE country = 'de'
  AND production_type IN ('solar', 'wind_onshore')
GROUP BY production_type;
```

### Example 7: Cross-Endpoint JOIN (NEW CAPABILITY!)

**Before (v0.5.0):**
```sql
-- Had to convert BIGINT unix_seconds first (messy!)
WITH signal_data AS (
  SELECT
    TO_TIMESTAMP(unix_seconds) as time,
    share,
    signal
  FROM fdw_energy_charts.signal
  WHERE country = 'de'
),
price_data AS (
  SELECT
    TO_TIMESTAMP(unix_seconds) as time,
    price
  FROM fdw_energy_charts.price
  WHERE bzn = 'DE-LU'
)
SELECT
  s.time,
  s.share,
  s.signal,
  p.price
FROM signal_data s
JOIN price_data p ON s.time = p.time;
```

**After (v0.6.0):**
```sql
-- Native TIMESTAMPTZ JOIN - clean and fast!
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
```

### Example 8: Time Series Analysis

**After (v0.6.0) - New Capabilities:**
```sql
-- Hourly averages with native time operations
SELECT
  DATE_TRUNC('hour', observed_at) as hour,
  ROUND(AVG(renewable_share_percent), 1) as avg_renewable_pct,
  ROUND(AVG(price_eur_per_mwh), 2) as avg_price
FROM fdw_energy_charts.signal s
JOIN fdw_energy_charts.price p
  ON s.observed_at = p.observed_at
WHERE s.country = 'de'
  AND p.bidding_zone_code = 'DE-LU'
  AND observed_at > NOW() - INTERVAL '24 hours'
GROUP BY hour
ORDER BY hour DESC;
```

---

## Rollback Plan

If you need to rollback to v0.5.0:

```sql
-- Step 1: Drop v0.6.0 foreign tables
DROP SCHEMA IF EXISTS fdw_energy_charts CASCADE;

-- Step 2: Downgrade server
ALTER SERVER energy_charts_server OPTIONS (
  SET fdw_package_version '0.5.0',
  SET fdw_package_checksum 'c9eb725afe719387c68dfc36d00037ce4946cea0333ef3824e146a750bb97190'
);

-- Step 3: Recreate v0.5.0 foreign tables
-- See v0.5.0 documentation or backup from Step 1 of migration
```

---

## Common Migration Errors

### Error: Column does not exist

```
ERROR: column "unix_seconds" does not exist
```

**Solution**: Update query to use `observed_at`, `forecast_at`, or `data_year` (depending on endpoint).

### Error: Table not found

```
ERROR: relation "fdw_energy_charts.ren_share_forecast" does not exist
```

**Solution**: Table renamed to `renewable_share_forecast` in v0.6.0.

### Error: Invalid TIMESTAMPTZ value

```
ERROR: invalid input syntax for type timestamp with time zone
```

**Solution**: v0.6.0 uses native TIMESTAMPTZ. Remove `TO_TIMESTAMP()` conversions from queries.

### Warning: Query returns no data

**Possible causes**:
1. Wrong column names (check against mapping table above)
2. Wrong table name (`ren_share_forecast` → `renewable_share_forecast`)
3. Server not updated to v0.6.0 (check with `\des+`)

---

## Need Help?

- **Full Schemas**: See [QUICKSTART.md](QUICKSTART.md) for all 6 endpoint schemas
- **SQL Examples**: See [docs/reference/SQL_EXAMPLES.md](docs/reference/SQL_EXAMPLES.md) for 30+ query examples
- **API Documentation**: See [docs/reference/API_OVERVIEW.md](docs/reference/API_OVERVIEW.md)
- **Troubleshooting**: See [docs/guides/TROUBLESHOOTING.md](docs/guides/TROUBLESHOOTING.md)
- **GitHub Issues**: [Report issues](https://github.com/powabase/supabase-fdw-energy-charts/issues)

---

## Additional Resources

- **Release Notes**: See [RELEASES.md](RELEASES.md) for version history
- **Deployment Guide**: See [docs/guides/DEPLOYMENT_GUIDE.md](docs/guides/DEPLOYMENT_GUIDE.md)
- **Supabase Wrappers**: [Official WASM FDW Documentation](https://fdw.dev)
