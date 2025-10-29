# CLAUDE.md

This file provides guidance to Claude Code when working with the Energy Charts WASM FDW wrapper.

## Project Overview

**energy-charts-fdw** is a WebAssembly (WASM) Foreign Data Wrapper for PostgreSQL that enables querying the Energy Charts API (https://api.energy-charts.info) as if it were a native PostgreSQL table.

This wrapper follows the WASM FDW architecture required for hosted Supabase instances and can be used with any Supabase project.

## Project Status

**✅ v0.6.0 - Production Ready & Tested** ⚠️ **BREAKING CHANGES**

- **Current Version:** v0.6.0 (October 29, 2025)
- **WASM Binary:** 114 KB optimized
- **SHA256:** See [GitHub Releases](https://github.com/powabase/supabase-fdw-energy-charts/releases/v0.6.0)
- **Breaking Changes:** All column names changed - see [MIGRATION.md](MIGRATION.md)
- **Endpoints:** 6 production-ready endpoints
- **Columns:** 26 total across all endpoints
- ✅ Supabase v2 API best practices
- ✅ Multi-request architecture with IN clause support
- ✅ Tested with local Supabase (Wrappers 0.5.3)
- ✅ Ready for GitHub release and deployment

## Technology Stack

- **Language:** Rust 1.90.0
- **Target:** wasm32-unknown-unknown (WebAssembly - NO wasip1!)
- **Framework:** Supabase Wrappers v2 API
- **Build Tool:** cargo-component 0.21.1
- **API:** Energy Charts API (Fraunhofer ISE)
- **Deployment:** GitHub releases with WASM binaries

## Available Endpoints

| Endpoint | Rows | Data Type | Use Case | Version |
|----------|------|-----------|----------|---------|
| **signal** | 96 | Time series | 🚦 Traffic light system for optimal energy usage | v0.2.0 |
| **price** | 96 | Time series | 💰 Day-ahead electricity prices (EUR/MWh) | v0.2.0 |
| **renewable_share_forecast** | 96 | Time series | 🌱 Renewable energy share forecast with breakdown | v0.2.0 |
| **public_power** | 96-1,632 | Time series | ⚡ Actual power production by source (17 types) | v0.3.0 |
| **installed_power** | 1-1,241 | Historical | 🏭 Installed capacity data with sparse arrays | v0.3.0 |
| **public_power_forecast** | 96 | Time series | 🔮 Renewable power forecasts (solar/wind) | v0.5.0 |

## Quick Reference

### Build Commands

```bash
# Development build
cargo component build --target wasm32-unknown-unknown

# Production build (optimized for size)
# ⚠️ CRITICAL: Must use wasm32-unknown-unknown (NOT wasm32-wasip1)
cargo component build --release --target wasm32-unknown-unknown

# Verify output
ls -lh target/wasm32-unknown-unknown/release/*.wasm
# Expected: ~115 KB

# Calculate checksum for deployment
shasum -a 256 target/wasm32-unknown-unknown/release/energy_charts_fdw.wasm
```

### Local Testing

```bash
# Start local Supabase (in your Supabase project directory)
supabase start

# Serve WASM via HTTP (recommended for testing)
cd target/wasm32-unknown-unknown/release
python3 -m http.server 8000 &

# Test via SQL (use host.docker.internal for Docker containers)
psql postgresql://postgres:postgres@127.0.0.1:54322/postgres
```

**Important Docker Networking:**
- ❌ `localhost:8000` won't work (container's localhost ≠ host machine)
- ❌ `file:///path/to/file.wasm` gives misleading errors
- ✅ `http://host.docker.internal:8000/energy_charts_fdw.wasm` works on Docker Desktop

## Key Architecture Decisions

### Why WASM FDW?

Hosted Supabase instances **cannot install native PostgreSQL extensions**. WASM FDW is the only way to create custom foreign data wrappers. The WASM binary is:

1. Built locally or in CI/CD
2. Published to GitHub releases
3. Referenced by URL in Supabase SQL
4. Downloaded and cached on first query execution

### Critical Implementation Patterns

#### 1. Build Target (Most Common Error!)

**✅ ALWAYS use wasm32-unknown-unknown:**
```bash
cargo component build --release --target wasm32-unknown-unknown
```

**❌ NEVER use wasm32-wasip1:**
- Adds WASI CLI interfaces (stdin/stdout/env)
- Supabase doesn't provide these interfaces
- Causes: `component imports instance 'wasi:cli/environment@0.2.0'`

**Verify:**
```bash
wasm-tools component wit target/wasm32-unknown-unknown/release/energy_charts_fdw.wasm | grep wasi:cli
# Expected: (no output - zero WASI CLI imports)
```

#### 2. Use .get() Instead of [] (Prevents Panics!)

**✅ Safe:**
```rust
let value = match json_obj.get("field") {
    Some(v) => v,
    None => return Ok(None),
};
```

**❌ Panics if key missing:**
```rust
let value = json_obj["field"];  // Don't do this!
```

#### 3. Multi-Request Architecture

**Pattern:** `WHERE production_type IN ('solar', 'wind')` → 2 API calls, merged results

```rust
// Extract multiple values
let types = extract_from_quals(&ctx.get_quals());

// Make separate API call for each
for production_type in types {
    let resp = http::get(&http::Request { ... })?;
    // Parse and merge results
    all_rows.extend(parse_response(resp)?);
}
```

## Top 3 Pitfalls to Avoid

### 1. Wrong Build Target (wasip1)
- **Symptom:** `component imports instance wasi:cli/environment@0.2.0`
- **Cause:** Built with `wasm32-wasip1` instead of `wasm32-unknown-unknown`
- **Solution:** Always use `wasm32-unknown-unknown` target
- **Prevention:** Verify with `wasm-tools component wit` before releasing

### 2. Using [] Instead of .get()
- **Symptom:** Panic at runtime, wrapper crashes
- **Cause:** Accessing JSON with `[]` when key doesn't exist
- **Solution:** Always use `.get()` for safe access
- **Prevention:** Code review for any `[]` usage on dynamic data

### 3. Local Testing with file:// URLs
- **Symptom:** Misleading "invalid WebAssembly component" error
- **Cause:** Supabase Docker can't access host filesystem
- **Solution:** Use HTTP server with `host.docker.internal`
- **Prevention:** Always test with HTTP URLs locally

## Documentation Map

### Quick Start
- **[README.md](README.md)** - Project overview and quick start
- **This File (CLAUDE.md)** - AI assistant instructions

### Guides
- **[Deployment Guide](docs/guides/DEPLOYMENT_GUIDE.md)** - GitHub releases & Supabase deployment
- **[Troubleshooting Guide](docs/guides/TROUBLESHOOTING.md)** - Common issues and solutions

### Reference
- **[Supabase v2 API Patterns](docs/reference/SUPABASE_V2_API.md)** - Complete v2 API reference
- **[SQL Examples](docs/reference/SQL_EXAMPLES.md)** - Query patterns for all endpoints
- **[API Overview](docs/reference/API_OVERVIEW.md)** - Energy Charts API documentation

### Endpoints
- **[Endpoints Overview](docs/endpoints/README.md)** - Comparison table of all 6 endpoints
- **[Signal](docs/endpoints/signal.md)** - Traffic light system
- **[Price](docs/endpoints/price.md)** - Electricity prices
- **[Renewable Share Forecast](docs/endpoints/ren-share-forecast.md)** - Forecast breakdown
- **[Public Power](docs/endpoints/public-power.md)** - Actual production
- **[Installed Power](docs/endpoints/installed-power.md)** - Historical capacity
- **[Public Power Forecast](docs/endpoints/public-power-forecast.md)** - Production forecasts

### Archive (Historical)
- **[SETUP_COMPLETE.md](docs/archive/SETUP_COMPLETE.md)** - Setup debugging journey
- **[MIGRATION_ANALYSIS.md](docs/archive/MIGRATION_ANALYSIS.md)** - Endpoint migration tracker

## Example SQL Setup

```sql
-- Create server with GitHub release URL
CREATE SERVER energy_charts_server
  FOREIGN DATA WRAPPER wasm_wrapper
  OPTIONS (
    fdw_package_url 'https://github.com/powabase/supabase-fdw-energy-charts/releases/download/v0.6.0/energy_charts_fdw.wasm',
    fdw_package_name 'powabase:supabase-fdw-energy-charts',
    fdw_package_version '0.6.0',
    api_url 'https://api.energy-charts.info'
  );

-- Create schema
CREATE SCHEMA IF NOT EXISTS fdw_energy_charts;

-- Create foreign table (example: signal endpoint)
CREATE FOREIGN TABLE fdw_energy_charts.signal (
  observed_at timestamptz,
  renewable_share_percent numeric,
  signal integer,
  country text,
  postal_code text
)
SERVER energy_charts_server
OPTIONS (object 'signal');

-- Test query (returns 96 time series rows)
SELECT * FROM fdw_energy_charts.signal WHERE country = 'de' LIMIT 5;
```

## Example Test Queries

```sql
-- Get renewable energy traffic signal
SELECT * FROM fdw_energy_charts.signal LIMIT 5;

-- Check electricity prices (native TIMESTAMPTZ!)
SELECT
  observed_at as time,
  price_eur_per_mwh as eur_per_mwh
FROM fdw_energy_charts.price
WHERE bidding_zone_code = 'DE-LU'
LIMIT 10;

-- Get actual power production (IN clause → 2 API calls)
SELECT
  production_type,
  ROUND(AVG(power_mw), 0) as avg_power_mw
FROM fdw_energy_charts.public_power
WHERE country = 'de'
  AND production_type IN ('Solar', 'Wind onshore')
GROUP BY production_type;

-- Compare forecast vs actual (native TIMESTAMPTZ JOIN!)
WITH forecast AS (
  SELECT forecast_at, forecast_mw
  FROM fdw_energy_charts.public_power_forecast
  WHERE country = 'de' AND production_type = 'solar'
),
actual AS (
  SELECT observed_at, power_mw
  FROM fdw_energy_charts.public_power
  WHERE country = 'de' AND production_type = 'Solar'
)
SELECT
  f.forecast_at as time,
  ROUND(f.forecast_mw, 1) as forecast_mw,
  ROUND(a.power_mw, 1) as actual_mw,
  ROUND(a.power_mw - f.forecast_mw, 1) as error_mw
FROM forecast f
LEFT JOIN actual a ON f.forecast_at = a.observed_at  -- Native TIMESTAMPTZ join!
LIMIT 10;
```

**More Examples:** See [docs/reference/SQL_EXAMPLES.md](docs/reference/SQL_EXAMPLES.md)

## Performance Characteristics

- **API Latency:** 200-500ms per request
- **WASM Overhead:** 5-10ms
- **Total Query Time:** < 2 seconds
- **Response Sizes:** 1.8 KB (signal) to 12 KB (public_power)
- **Data Points:** 96 rows (time series) to 1,632 rows (production detail)
- **Multi-Request:** IN clause triggers multiple API calls (merged results)

## Related Projects

- **[Supabase Wrappers](https://github.com/supabase/wrappers)** - WASM FDW framework
- **[Energy Charts API](https://api.energy-charts.info)** - Source of energy data

## When Working on This Project

### Adding New Endpoints

1. Add endpoint case to `begin_scan()` in `src/lib.rs`
2. Implement response parsing (handle arrays!)
3. Test locally with HTTP server
4. Document in `docs/endpoints/[name].md`
5. Update this file's endpoint table
6. Update README.md features

### Debugging Issues

1. **Check build target first** (wasm32-unknown-unknown?)
2. **Verify WASI imports** (should be zero)
3. **Test with HTTP URL** (not file://)
4. **Check JSON parsing** (use .get(), not [])
5. **Review logs** in Supabase dashboard

### Before Releasing

- [ ] Version updated in Cargo.toml, wit/world.wit, CLAUDE.md
- [ ] Built with `--release --target wasm32-unknown-unknown`
- [ ] Verified zero WASI CLI imports
- [ ] Binary size < 150 KB
- [ ] Tested locally with all endpoints
- [ ] Documentation updated (endpoint docs, README, CLAUDE.md)
- [ ] SHA256 checksum calculated
- [ ] GitHub release created with notes

## Support

- **Issues:** GitHub Issues
- **Energy Charts API:** https://api.energy-charts.info
- **Supabase WASM FDW:** https://fdw.dev
- **Documentation:** See docs/ folder
