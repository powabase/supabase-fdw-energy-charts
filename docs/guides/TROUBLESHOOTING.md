# Troubleshooting Guide

Common issues and solutions for Energy Charts WASM FDW.

## Quick Diagnostics

Run these checks first:

```sql
-- 1. Verify foreign server exists
SELECT * FROM pg_foreign_server WHERE srvname = 'energy_charts_server';

-- 2. Verify foreign tables exist
SELECT foreign_table_schema, foreign_table_name
FROM information_schema.foreign_tables
WHERE foreign_table_schema = 'fdw_energy_charts';

-- 3. Test basic query
SELECT * FROM fdw_energy_charts.signal WHERE country = 'de' LIMIT 1;
```

---

## Common Issues

### Issue 1: NULL Values in Results ⚠️

**Symptom:**
```sql
SELECT * FROM fdw_energy_charts.signal LIMIT 1;
-- observed_at | renewable_share_percent | signal | country | postal_code
-- NULL        | NULL                    | NULL   | de      | NULL
```

**Cause:** Wrong WASM binary (built with `wasm32-wasip1` instead of `wasm32-unknown-unknown`)

**Solution:**

1. **Verify WASM URL and checksum:**
```bash
curl -I https://github.com/powabase/supabase-fdw-energy-charts/releases/download/v0.6.0/energy_charts_fdw.wasm
# Should return: HTTP 200

# Download and verify checksum
curl -L https://github.com/powabase/supabase-fdw-energy-charts/releases/download/v0.6.0/energy_charts_fdw.wasm \
  -o /tmp/energy_charts_fdw.wasm
shasum -a 256 /tmp/energy_charts_fdw.wasm
# Compare with checksum at: https://github.com/powabase/supabase-fdw-energy-charts/releases/v0.6.0
```

2. **Update server with correct checksum:**
```sql
-- Get checksum from: https://github.com/powabase/supabase-fdw-energy-charts/releases/v0.6.0
ALTER SERVER energy_charts_server OPTIONS (
  SET fdw_package_checksum '<checksum-from-release>'
);
```

3. **Test query again:**
```sql
SELECT * FROM fdw_energy_charts.signal WHERE country = 'de' LIMIT 1;
```

---

### Issue 2: Permission Denied

**Symptom:**
```
ERROR: permission denied for schema fdw_energy_charts
```

**Solution:**
```sql
-- Grant schema usage
GRANT USAGE ON SCHEMA fdw_energy_charts TO postgres;

-- Grant table access
GRANT SELECT ON ALL TABLES IN SCHEMA fdw_energy_charts TO postgres;

-- Grant on future tables
ALTER DEFAULT PRIVILEGES IN SCHEMA fdw_energy_charts
  GRANT SELECT ON TABLES TO postgres;
```

---

### Issue 3: Foreign Server Not Found

**Symptom:**
```
ERROR: server "energy_charts_server" does not exist
```

**Solution:**
```sql
-- Check if server exists
SELECT * FROM pg_foreign_server WHERE srvname = 'energy_charts_server';

-- If missing, create it (get checksum from release page):
CREATE SERVER energy_charts_server
  FOREIGN DATA WRAPPER wasm_wrapper
  OPTIONS (
    fdw_package_url 'https://github.com/powabase/supabase-fdw-energy-charts/releases/download/v0.6.0/energy_charts_fdw.wasm',
    fdw_package_name 'powabase:supabase-fdw-energy-charts',
    fdw_package_version '0.6.0',
    fdw_package_checksum '<checksum-from-https://github.com/powabase/supabase-fdw-energy-charts/releases/v0.6.0>',
    api_url 'https://api.energy-charts.info'
  );
```

---

### Issue 4: Slow Query Performance

**Symptom:** Queries take > 10 seconds

**Cause:** No WHERE clause on `production_type` in `public_power` or `public_power_forecast` tables

**Solution:**

```sql
-- ❌ Bad: Fetches all 17 types (17 API calls, ~10 seconds)
SELECT * FROM fdw_energy_charts.public_power;

-- ✅ Good: Fetches only 1 type (1 API call, ~1 second)
SELECT * FROM fdw_energy_charts.public_power
WHERE production_type = 'Solar';

-- ✅ Better: Fetch multiple types efficiently
SELECT * FROM fdw_energy_charts.public_power
WHERE production_type IN ('Solar', 'Wind onshore', 'Wind offshore');
```

**Performance tips:**
- Always use `WHERE production_type` for public_power tables
- Use `LIMIT` for exploratory queries
- Consider materialized views for frequently accessed data

---

### Issue 5: WASM Module Load Failed

**Symptom:**
```
ERROR: failed to load WASM module
```

**Causes:**
1. Incorrect URL
2. Checksum mismatch
3. Network connectivity issue
4. WASI import error (wrong build target)

**Solution:**

1. **Verify URL is accessible:**
```bash
curl -I https://github.com/powabase/supabase-fdw-energy-charts/releases/download/v0.6.0/energy_charts_fdw.wasm
# Should return: HTTP 200
```

2. **Check server options:**
```sql
SELECT
  srvname,
  unnest(srvoptions) as option
FROM pg_foreign_server
WHERE srvname = 'energy_charts_server';
```

3. **Verify checksum:**
```bash
curl -L https://github.com/powabase/supabase-fdw-energy-charts/releases/download/v0.6.0/energy_charts_fdw.wasm \
  -o /tmp/energy_charts_fdw.wasm && shasum -a 256 /tmp/energy_charts_fdw.wasm
# Compare with checksum at: https://github.com/powabase/supabase-fdw-energy-charts/releases/v0.6.0
```

4. **Update server if needed:**
```sql
-- Get checksum from: https://github.com/powabase/supabase-fdw-energy-charts/releases/v0.6.0
ALTER SERVER energy_charts_server OPTIONS (
  SET fdw_package_url 'https://github.com/powabase/supabase-fdw-energy-charts/releases/download/v0.6.0/energy_charts_fdw.wasm',
  SET fdw_package_checksum '<checksum-from-release>'
);
```

---

### Issue 6: Wrong Row Count

**Symptom:** Getting unexpected number of rows

**Expected row counts:**
- **signal**: 96 rows
- **price**: 96 rows
- **renewable_share_forecast**: 96 rows
- **public_power** (single type): 96 rows
- **public_power** (IN clause with N types): 96 × N rows
- **public_power** (no WHERE): 1,632 rows (96 × 17 types)
- **installed_power**: Variable (sparse data, ~343 rows total)
- **public_power_forecast**: 96 rows per type

**Verification:**
```sql
-- Check signal row count
SELECT COUNT(*) FROM fdw_energy_charts.signal WHERE country = 'de';
-- Expected: 96

-- Check public_power with filter
SELECT COUNT(*) FROM fdw_energy_charts.public_power WHERE production_type = 'Solar';
-- Expected: 96

-- Check public_power with IN clause
SELECT production_type, COUNT(*) as count
FROM fdw_energy_charts.public_power
WHERE production_type IN ('Solar', 'Wind onshore')
GROUP BY production_type;
-- Expected: Solar=96, Wind onshore=96
```

---

### Issue 7: Solar Share is NULL (renewable_share_forecast)

**Symptom:**
```sql
SELECT solar_share_percent FROM fdw_energy_charts.renewable_share_forecast LIMIT 10;
-- Some rows show NULL for solar_share_percent
```

**Cause:** This is **expected behavior** - solar generation is impossible at night

**Explanation:**
- `solar_share_percent` is NULL for nighttime hours (~22 out of 96 rows)
- All other columns (`renewable_share_percent`, `wind_onshore_share_percent`, etc.) are always present

**Solution:** Filter out nighttime rows if needed:
```sql
SELECT *
FROM fdw_energy_charts.renewable_share_forecast
WHERE solar_share_percent IS NOT NULL;
-- Returns only daytime hours (~74 rows)
```

---

## Debugging Workflow

If issues persist, follow this debugging workflow:

### 1. Check Supabase Logs

```bash
supabase logs --db
```

Look for errors related to:
- WASM module loading
- Foreign table access
- API connectivity

### 2. Verify Installation

```sql
-- Check WASM wrapper exists
SELECT * FROM pg_foreign_data_wrapper WHERE fdwname = 'wasm_wrapper';

-- Check foreign server configuration
SELECT * FROM pg_foreign_server WHERE srvname = 'energy_charts_server';

-- Check foreign tables
SELECT foreign_table_schema, foreign_table_name, foreign_server_name
FROM information_schema.foreign_tables
WHERE foreign_table_schema = 'fdw_energy_charts';

-- Check permissions
SELECT grantee, privilege_type
FROM information_schema.schema_privileges
WHERE schema_name = 'fdw_energy_charts';
```

### 3. Test API Connectivity

```bash
# Test Energy Charts API directly
curl "https://api.energy-charts.info/signal?country=de"
# Should return JSON with signal data
```

### 4. Check Query Plan

```sql
-- Analyze query execution
EXPLAIN (ANALYZE, VERBOSE, BUFFERS)
SELECT * FROM fdw_energy_charts.signal WHERE country = 'de';

-- Expected:
-- Planning Time: < 1ms
-- Execution Time: 500-1500ms
-- Rows: 96
```

---

## Rollback Procedure

If all else fails, rollback and reinstall:

```sql
-- 1. Drop foreign tables
DROP SCHEMA IF EXISTS fdw_energy_charts CASCADE;

-- 2. Drop foreign server
DROP SERVER IF EXISTS energy_charts_server CASCADE;

-- 3. Optionally drop FDW wrapper
DROP FOREIGN DATA WRAPPER IF EXISTS wasm_wrapper CASCADE;

-- 4. Reinstall following deployment guide
```

See [DEPLOYMENT_GUIDE.md](./DEPLOYMENT_GUIDE.md) for reinstallation steps.

---

## Getting Help

### Information to Collect

When reporting issues, include:

1. **Query that's failing:**
```sql
SELECT * FROM fdw_energy_charts.signal LIMIT 1;
```

2. **Error message:** Full error text

3. **Server configuration:**
```sql
SELECT unnest(srvoptions) FROM pg_foreign_server WHERE srvname = 'energy_charts_server';
```

4. **Supabase version:**
```bash
supabase --version
```

5. **Logs:** Output from `supabase logs --db`

### Where to Get Help

- **GitHub Issues:** https://github.com/powabase/supabase-fdw-energy-charts/issues
- **Supabase Discord:** https://discord.supabase.com
- **Documentation:** [README.md](../../README.md)

---

## Related Documentation

- **[QUICKSTART.md](../../QUICKSTART.md)** - Quick setup guide
- **[DEPLOYMENT_GUIDE.md](./DEPLOYMENT_GUIDE.md)** - Complete deployment instructions
- **[Endpoints](../endpoints/)** - Endpoint documentation
- **[CLAUDE.md](../../CLAUDE.md)** - Development guide
