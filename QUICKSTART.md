# Quickstart Guide

Get Energy Charts data in your Supabase database in 3 minutes.

⚠️ **v0.6.0 has breaking changes** - see [MIGRATION.md](MIGRATION.md) to upgrade from v0.5.0.

## Prerequisites

- Existing Supabase project (local or hosted)
- Supabase CLI installed (for local)
- Basic SQL knowledge

## Step 1: Create Foreign Server

Connect to your Supabase database and run:

```sql
-- Enable wrappers extension
CREATE EXTENSION IF NOT EXISTS wrappers WITH SCHEMA extensions;

-- Create WASM FDW wrapper
CREATE FOREIGN DATA WRAPPER IF NOT EXISTS wasm_wrapper
  HANDLER wasm_fdw_handler
  VALIDATOR wasm_fdw_validator;

-- Create Energy Charts server
CREATE SERVER energy_charts_server
  FOREIGN DATA WRAPPER wasm_wrapper
  OPTIONS (
    fdw_package_url 'https://github.com/powabase/supabase-fdw-energy-charts/releases/download/v0.6.0/energy_charts_fdw.wasm',
    fdw_package_name 'powabase:supabase-fdw-energy-charts',
    fdw_package_version '0.6.0',
    api_url 'https://api.energy-charts.info'
  );
-- Get SHA256 checksum from: https://github.com/powabase/supabase-fdw-energy-charts/releases/v0.6.0
```

## Step 2: Create Foreign Table

Choose an endpoint to query. Here's the renewable energy traffic light:

```sql
-- Create schema
CREATE SCHEMA IF NOT EXISTS fdw_energy_charts;

-- Create signal table (renewable energy traffic light)
CREATE FOREIGN TABLE fdw_energy_charts.signal (
  observed_at timestamp with time zone,
  renewable_share_percent numeric,
  signal integer,
  country text,
  postal_code text
)
SERVER energy_charts_server
OPTIONS (object 'signal');
```

## Step 3: Query Data

```sql
-- Get current renewable energy signal for Germany
SELECT
  observed_at as time,  -- Native TIMESTAMPTZ!
  renewable_share_percent as renewable_pct,
  CASE signal
    WHEN 2 THEN '🟢 Green - Use energy now'
    WHEN 1 THEN '🟡 Yellow - OK to use'
    WHEN 0 THEN '🔴 Red - Avoid if possible'
  END as recommendation
FROM fdw_energy_charts.signal
WHERE country = 'de'
  AND observed_at > NOW() - INTERVAL '4 hours'  -- Native temporal operations!
LIMIT 5;
```

**Expected result:** 5 rows showing the next renewable energy forecast intervals.

## All Endpoints - Complete Setup

### 1. Signal (Renewable Traffic Light)

```sql
CREATE FOREIGN TABLE fdw_energy_charts.signal (
  observed_at timestamp with time zone,
  renewable_share_percent numeric,
  signal integer,
  country text,
  postal_code text
)
SERVER energy_charts_server
OPTIONS (object 'signal');
```

### 2. Price (Electricity Prices)

```sql
CREATE FOREIGN TABLE fdw_energy_charts.price (
  observed_at timestamp with time zone,
  price_eur_per_mwh numeric,
  bidding_zone_code text
)
SERVER energy_charts_server
OPTIONS (object 'price');
```

### 3. Renewable Share Forecast

```sql
CREATE FOREIGN TABLE fdw_energy_charts.renewable_share_forecast (
  forecast_at timestamp with time zone,
  renewable_share_percent numeric,
  solar_share_percent numeric,
  wind_onshore_share_percent numeric,
  wind_offshore_share_percent numeric,
  country text
)
SERVER energy_charts_server
OPTIONS (object 'renewable_share_forecast');
```

### 4. Public Power (Actual Production)

```sql
CREATE FOREIGN TABLE fdw_energy_charts.public_power (
  observed_at timestamp with time zone,
  production_type text,
  power_mw numeric,
  country text
)
SERVER energy_charts_server
OPTIONS (object 'public_power');
```

### 5. Installed Power (Historical Capacity)

```sql
CREATE FOREIGN TABLE fdw_energy_charts.installed_power (
  data_year text,
  production_type text,
  capacity_gw numeric,
  country text
)
SERVER energy_charts_server
OPTIONS (object 'installed_power');
```

### 6. Public Power Forecast

```sql
CREATE FOREIGN TABLE fdw_energy_charts.public_power_forecast (
  forecast_at timestamp with time zone,
  production_type text,
  forecast_mw numeric,
  country text
)
SERVER energy_charts_server
OPTIONS (object 'public_power_forecast');
```

### Grant Permissions

After creating all tables:

```sql
GRANT SELECT ON ALL TABLES IN SCHEMA fdw_energy_charts TO postgres;
```

## Next Steps

- **More endpoints:** See [docs/endpoints/README.md](docs/endpoints/README.md)
- **Query examples:** See [docs/reference/SQL_EXAMPLES.md](docs/reference/SQL_EXAMPLES.md)
- **Full deployment:** See [docs/guides/DEPLOYMENT_GUIDE.md](docs/guides/DEPLOYMENT_GUIDE.md)
- **Troubleshooting:** See [docs/guides/TROUBLESHOOTING.md](docs/guides/TROUBLESHOOTING.md)

## Troubleshooting

**NULL values in results?**
- Check WASM binary URL is accessible
- Verify checksum matches release

**Permission denied?**
- Grant permissions: `GRANT USAGE ON SCHEMA fdw_energy_charts TO your_role;`
- Grant table access: `GRANT SELECT ON ALL TABLES IN SCHEMA fdw_energy_charts TO your_role;`

**Slow queries?**
- Always use WHERE clauses for `production_type` in public_power tables
- Use LIMIT for exploration queries
- Consider materialized views for frequently accessed data

## Local Development

For local Supabase testing:

```bash
# Start Supabase
supabase start

# Connect to database
psql postgresql://postgres:postgres@127.0.0.1:54322/postgres

# Run SQL from steps above
```

## Version Info

**Current Version:** v0.6.0 ⚠️ **BREAKING CHANGES**
**Released:** October 29, 2025
**WASM Size:** 114 KB
**Endpoints:** 6
**Supabase Wrappers:** v0.5.3+

See [MIGRATION.md](MIGRATION.md) to upgrade from v0.5.0.

Need help? Check [issues](https://github.com/powabase/supabase-fdw-energy-charts/issues) or see [full documentation](README.md).
