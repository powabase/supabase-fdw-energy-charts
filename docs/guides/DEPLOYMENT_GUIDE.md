# Deployment Guide

Complete deployment guide for Energy Charts WASM FDW to Supabase.

## Prerequisites

- Supabase project (local or hosted)
- Supabase CLI ≥ 1.187.10
- Energy Charts FDW release from GitHub

## Overview

**Deployment Steps:**
1. Get FDW release information
2. Create Supabase migration
3. Test locally
4. Deploy to production
5. Verify installation

---

## Step 1: Get FDW Release Info

**Latest Release:** v0.6.0 ⚠️ **BREAKING CHANGES** - See [MIGRATION.md](../../MIGRATION.md)

Copy these values for your migration:
```
URL: https://github.com/powabase/supabase-fdw-energy-charts/releases/download/v0.6.0/energy_charts_fdw.wasm
SHA256: See https://github.com/powabase/supabase-fdw-energy-charts/releases/v0.6.0
Version: 0.6.0
```

Verify the URL is accessible:
```bash
curl -I https://github.com/powabase/supabase-fdw-energy-charts/releases/download/v0.6.0/energy_charts_fdw.wasm
# Should return: HTTP 200
```

---

## Step 2: Create Migration

```bash
supabase migration new add_energy_charts_fdw
```

**Migration Template:**

```sql
-- Enable wrappers extension
CREATE EXTENSION IF NOT EXISTS wrappers WITH SCHEMA extensions;

-- Create WASM FDW wrapper
DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_foreign_data_wrapper WHERE fdwname = 'wasm_wrapper') THEN
    CREATE FOREIGN DATA WRAPPER wasm_wrapper
      HANDLER wasm_fdw_handler VALIDATOR wasm_fdw_validator;
  END IF;
END $$;

-- Create foreign server
CREATE SERVER IF NOT EXISTS energy_charts_server
  FOREIGN DATA WRAPPER wasm_wrapper
  OPTIONS (
    fdw_package_url 'https://github.com/powabase/supabase-fdw-energy-charts/releases/download/v0.6.0/energy_charts_fdw.wasm',
    fdw_package_name 'powabase:supabase-fdw-energy-charts',
    fdw_package_version '0.6.0',
    fdw_package_checksum 'See https://github.com/powabase/supabase-fdw-energy-charts/releases/v0.6.0',
    api_url 'https://api.energy-charts.info'
  );

-- Create schema
CREATE SCHEMA IF NOT EXISTS fdw_energy_charts;
GRANT USAGE ON SCHEMA fdw_energy_charts TO postgres;

-- Create foreign tables (example: signal endpoint)
CREATE FOREIGN TABLE IF NOT EXISTS fdw_energy_charts.signal (
  observed_at timestamptz,
  renewable_share_percent numeric,
  signal integer,
  country text,
  postal_code text
)
SERVER energy_charts_server
OPTIONS (object 'signal');

GRANT SELECT ON fdw_energy_charts.signal TO postgres;

-- Grant on future tables
ALTER DEFAULT PRIVILEGES IN SCHEMA fdw_energy_charts
  GRANT SELECT ON TABLES TO postgres;
```

**Add more endpoints** as needed. See [QUICKSTART.md](../../QUICKSTART.md) for all CREATE TABLE statements.

---

## Step 3: Test Locally

```bash
# Reset database with migration
supabase db reset

# Connect to database
supabase db psql
```

**Verification queries:**

```sql
-- Test foreign table
SELECT * FROM fdw_energy_charts.signal WHERE country = 'de' LIMIT 5;
-- Expected: 5 rows with data

-- Check row count
SELECT COUNT(*) FROM fdw_energy_charts.signal WHERE country = 'de';
-- Expected: 96 rows

-- Verify foreign server
SELECT * FROM pg_foreign_server WHERE srvname = 'energy_charts_server';

-- Verify all foreign tables
SELECT foreign_table_schema, foreign_table_name
FROM information_schema.foreign_tables
WHERE foreign_table_schema = 'fdw_energy_charts';
```

---

## Step 4: Deploy to Production

```bash
# Link to production project
supabase link --project-ref <your-project-ref>

# Push migration
supabase db push
```

**Alternative: SQL Editor**
1. Copy migration SQL
2. Open Supabase Dashboard → SQL Editor
3. Paste and execute
4. Verify no errors

---

## Step 5: Verify Production

**Quick verification:**

```sql
-- Test query
SELECT * FROM fdw_energy_charts.signal WHERE country = 'de' LIMIT 5;

-- Check row count
SELECT COUNT(*) FROM fdw_energy_charts.signal WHERE country = 'de';
-- Expected: 96 rows

-- Performance test
EXPLAIN (ANALYZE)
SELECT * FROM fdw_energy_charts.signal WHERE country = 'de';
-- Expected execution time: 500-1500ms
```

---

## Additional Endpoints

To add more endpoints, create new foreign tables in a migration:

```sql
-- Price endpoint
CREATE FOREIGN TABLE IF NOT EXISTS fdw_energy_charts.price (
  observed_at timestamp with time zone,
  price_eur_per_mwh numeric,
  bidding_zone_code text
)
SERVER energy_charts_server
OPTIONS (object 'price');

-- Renewable share forecast
CREATE FOREIGN TABLE IF NOT EXISTS fdw_energy_charts.renewable_share_forecast (
  forecast_at timestamp with time zone,
  renewable_share_percent numeric,
  solar_share_percent numeric,
  wind_onshore_share_percent numeric,
  wind_offshore_share_percent numeric,
  country text
)
SERVER energy_charts_server
OPTIONS (object 'renewable_share_forecast');

-- Public power
CREATE FOREIGN TABLE IF NOT EXISTS fdw_energy_charts.public_power (
  observed_at timestamp with time zone,
  production_type text,
  power_mw numeric,
  country text
)
SERVER energy_charts_server
OPTIONS (object 'public_power');

-- Installed power
CREATE FOREIGN TABLE IF NOT EXISTS fdw_energy_charts.installed_power (
  data_year text,
  production_type text,
  capacity_gw numeric,
  country text
)
SERVER energy_charts_server
OPTIONS (object 'installed_power');

-- Public power forecast
CREATE FOREIGN TABLE IF NOT EXISTS fdw_energy_charts.public_power_forecast (
  forecast_at timestamp with time zone,
  production_type text,
  forecast_mw numeric,
  country text
)
SERVER energy_charts_server
OPTIONS (object 'public_power_forecast');

-- Grant permissions
GRANT SELECT ON ALL TABLES IN SCHEMA fdw_energy_charts TO postgres;
```

See [endpoints documentation](../endpoints/) for details on each endpoint.

---

## Updating to New Version

When a new version is released:

```sql
-- Update server options
ALTER SERVER energy_charts_server OPTIONS (
  SET fdw_package_version '0.6.0',
  SET fdw_package_checksum '<new-checksum>'
);

-- Test with a query (downloads new WASM)
SELECT * FROM fdw_energy_charts.signal WHERE country = 'de' LIMIT 1;
```

---

## Common Issues

### Issue: NULL values in query results

**Symptom:**
```sql
SELECT * FROM fdw_energy_charts.signal LIMIT 1;
-- Returns: NULL values in data columns
```

**Cause:** Wrong WASM binary (built with wasip1 instead of unknown)

**Solution:**
1. Verify WASM URL is correct
2. Check checksum matches release
3. Ensure version is v0.6.0 or later
4. See [Troubleshooting Guide](./TROUBLESHOOTING.md)

### Issue: Permission denied

**Symptom:** `ERROR: permission denied for schema fdw_energy_charts`

**Solution:**
```sql
GRANT USAGE ON SCHEMA fdw_energy_charts TO postgres;
GRANT SELECT ON ALL TABLES IN SCHEMA fdw_energy_charts TO postgres;
```

### Issue: Foreign server not found

**Symptom:** `ERROR: server "energy_charts_server" does not exist`

**Solution:**
```sql
-- Check if server exists
SELECT * FROM pg_foreign_server WHERE srvname = 'energy_charts_server';

-- Create if missing (use migration SQL from Step 2)
```

### Issue: Slow queries

**Symptom:** Queries take > 10 seconds

**Cause:** Missing WHERE clause on `production_type` in public_power tables

**Solution:**
```sql
-- Bad: Fetches all 17 types (17 API calls)
SELECT * FROM fdw_energy_charts.public_power;

-- Good: Fetches only requested types (1-2 API calls)
SELECT * FROM fdw_energy_charts.public_power
WHERE production_type IN ('Solar', 'Wind');
```

For more issues, see [TROUBLESHOOTING.md](./TROUBLESHOOTING.md).

---

## Rollback Procedure

If deployment fails:

```sql
-- Drop all foreign tables
DROP SCHEMA IF EXISTS fdw_energy_charts CASCADE;

-- Drop foreign server
DROP SERVER IF EXISTS energy_charts_server CASCADE;

-- Optionally drop FDW wrapper
DROP FOREIGN DATA WRAPPER IF EXISTS wasm_wrapper CASCADE;
```

---

## GitHub Actions (Automated Releases)

The project includes automated GitHub Actions for releases:

**Workflow:** `.github/workflows/release.yml`

**Features:**
- ✅ Builds optimized WASM binary
- ✅ Validates zero WASI CLI imports
- ✅ Calculates SHA256 checksum
- ✅ Creates GitHub release with comprehensive notes
- ✅ Uses modern caching (2-5 min faster builds)

**Trigger a release:**
```bash
git tag -a v0.6.0 -m "Release v0.6.0"
git push origin v0.6.0
# Monitor at: https://github.com/powabase/supabase-fdw-energy-charts/actions
```

See `.github/workflows/README.md` for details.

---

## Production Checklist

Before deploying to production:

- [ ] WASM binary built with `wasm32-unknown-unknown` target
- [ ] Zero WASI CLI imports verified
- [ ] Binary size < 150 KB
- [ ] Tested locally - returns expected row counts
- [ ] GitHub release created with WASM asset
- [ ] SHA256 checksum verified
- [ ] Migration tested locally (`supabase db reset`)
- [ ] All foreign tables created
- [ ] Permissions granted
- [ ] Production deployment successful
- [ ] Queries return data (no NULL values)
- [ ] WHERE clause pushdown verified
- [ ] Performance acceptable (< 2 seconds per query)

---

## Next Steps

- **Add more endpoints:** See [endpoints documentation](../endpoints/)
- **Query examples:** See [SQL_EXAMPLES.md](../reference/SQL_EXAMPLES.md)
- **Troubleshooting:** See [TROUBLESHOOTING.md](./TROUBLESHOOTING.md)
- **Development:** See [CLAUDE.md](../../CLAUDE.md)

---

## Related Documentation

- **[QUICKSTART.md](../../QUICKSTART.md)** - 3-minute setup
- **[TROUBLESHOOTING.md](./TROUBLESHOOTING.md)** - Detailed troubleshooting
- **[Endpoints](../endpoints/)** - Complete endpoint reference
- **[CLAUDE.md](../../CLAUDE.md)** - Development guide
