# Energy Charts WASM FDW

WebAssembly Foreign Data Wrapper for PostgreSQL enabling SQL queries against the Energy Charts API.

⚠️ **v0.6.0 Breaking Changes**: All column names changed for standards compliance. See [MIGRATION.md](MIGRATION.md) for upgrade guide.

## Overview

This wrapper allows you to query renewable energy data from [Energy Charts](https://api.energy-charts.info) using standard SQL:

```sql
SELECT * FROM fdw_energy_charts.signal WHERE country = 'de';
```

A standalone WASM FDW that can be used with any Supabase project.

**🚀 Want to get started immediately?** See [QUICKSTART.md](QUICKSTART.md) for a 3-minute setup guide.

## Features

- ✅ **6 Production Endpoints** - signal, price, renewable_share_forecast, public_power, installed_power, public_power_forecast
- ✅ **26 Columns** across all endpoints
- ✅ **Native TIMESTAMPTZ** - Temporal types instead of BIGINT (NEW in v0.6.0)
- ✅ **114 KB Optimized Binary** - Fast download and execution
- ✅ **WHERE Clause Pushdown** - Efficient API parameter translation
- ✅ **Time Series Data** - 96-1,632 rows per query
- ✅ **WASM-Based** - Works on hosted Supabase (no native extensions needed)
- ✅ **Multi-Request Architecture** - IN clause support with merged results
- ✅ **Sub-2-Second Response** - Fast query execution
- ✅ **100% Standards Compliant** - Matches Powabase database schema design standards

## Available Endpoints

| Endpoint | Rows | Use Case |
|----------|------|----------|
| **signal** | 96 | 🚦 Traffic light system for optimal energy usage |
| **price** | 96 | 💰 Day-ahead electricity prices (EUR/MWh) |
| **renewable_share_forecast** | 96 | 🌱 Renewable energy share forecast |
| **public_power** | 96-1,632 | ⚡ Actual power production by source |
| **installed_power** | 1-1,241 | 🏭 Historical installed capacity data |
| **public_power_forecast** | 96 | 🔮 Renewable power forecasts (solar/wind) |

See [RELEASES.md](RELEASES.md) for version history and release notes.

## Quick Start

**For Users:** Just want to use the FDW? See **[QUICKSTART.md](QUICKSTART.md)** for a 3-minute setup guide.

**For Developers:** Building from source? See below.

### Building from Source

**Prerequisites:**
- Rust (stable)
- cargo-component 0.21.1
- Supabase CLI ≥ 1.187.10

**Build:**
```bash
git clone https://github.com/powabase/supabase-fdw-energy-charts.git
cd supabase-fdw-energy-charts
cargo component build --release --target wasm32-unknown-unknown
# Output: target/wasm32-unknown-unknown/release/energy_charts_fdw.wasm
```

**Deploy:** See [Deployment Guide](docs/guides/DEPLOYMENT_GUIDE.md) for complete instructions.

```sql
CREATE SERVER energy_charts_server
  FOREIGN DATA WRAPPER wasm_wrapper
  OPTIONS (
    fdw_package_url 'https://github.com/powabase/supabase-fdw-energy-charts/releases/latest/download/energy_charts_fdw.wasm',
    fdw_package_name 'powabase:supabase-fdw-energy-charts',
    fdw_package_version '0.6.0',
    api_url 'https://api.energy-charts.info'
  );
-- Get checksum from: https://github.com/powabase/supabase-fdw-energy-charts/releases/latest

CREATE SCHEMA fdw_energy_charts;

CREATE FOREIGN TABLE fdw_energy_charts.signal (
  observed_at TIMESTAMPTZ,
  renewable_share_percent NUMERIC,
  signal INTEGER,
  country TEXT,
  postal_code TEXT
)
SERVER energy_charts_server
OPTIONS (object 'signal');
```

**Note**: See [QUICKSTART.md](QUICKSTART.md) for complete schemas for all 6 endpoints.

## Usage Examples

```sql
-- Get renewable energy traffic signal
SELECT * FROM fdw_energy_charts.signal
WHERE country = 'de'
LIMIT 5;

-- Check electricity prices (native TIMESTAMPTZ!)
SELECT
  observed_at as time,
  price_eur_per_mwh
FROM fdw_energy_charts.price
WHERE bidding_zone_code = 'DE-LU'
  AND observed_at > NOW() - INTERVAL '4 hours'  -- Native temporal operations!
LIMIT 10;

-- Compare forecast vs actual renewable share (native TIMESTAMPTZ JOIN!)
SELECT
  s.observed_at as time,
  ROUND(s.renewable_share_percent, 1) as actual_pct,
  ROUND(f.renewable_share_percent, 1) as forecast_pct
FROM fdw_energy_charts.signal s
JOIN fdw_energy_charts.renewable_share_forecast f
  ON s.observed_at = f.forecast_at  -- Native TIMESTAMPTZ join!
WHERE s.country = 'de' AND f.country = 'de'
LIMIT 10;
```

**See [docs/reference/SQL_EXAMPLES.md](docs/reference/SQL_EXAMPLES.md) for 30+ more query examples.**

## Architecture

```
┌─────────────────────────────────────────────────────────┐
│                    SQL Query                             │
│  SELECT * FROM fdw_energy_charts.signal WHERE country='de' │
└──────────────────────┬──────────────────────────────────┘
                       │
                       ▼
┌─────────────────────────────────────────────────────────┐
│              PostgreSQL / Supabase                       │
│         (Identifies foreign table)                       │
└──────────────────────┬──────────────────────────────────┘
                       │
                       ▼
┌─────────────────────────────────────────────────────────┐
│            WASM FDW Wrapper (This Project)               │
│  1. Extracts WHERE clause: country = 'de'               │
│  2. Builds API request                                  │
│  3. Executes HTTP GET                                   │
│  4. Parses JSON response                                │
│  5. Converts to PostgreSQL rows                         │
└──────────────────────┬──────────────────────────────────┘
                       │
                       ▼
┌─────────────────────────────────────────────────────────┐
│           Energy Charts API                              │
│  GET /signal?country=de                                  │
│  Returns: {signal: 2, share: 67.5, ...}                │
└─────────────────────────────────────────────────────────┘
```

## Why WASM?

Hosted Supabase instances cannot install native PostgreSQL extensions. WASM FDW enables custom foreign data wrappers through:

1. Dynamic loading from URL (GitHub releases)
2. Sandboxed execution (security)
3. No database restart required
4. Near-native performance

## Documentation

**Getting Started:**
- **[QUICKSTART.md](QUICKSTART.md)** - 3-minute setup guide ⭐
- **[Deployment Guide](docs/guides/DEPLOYMENT_GUIDE.md)** - Complete deployment instructions
- **[Troubleshooting](docs/guides/TROUBLESHOOTING.md)** - Common issues and solutions

**Reference:**
- **[Endpoints](docs/endpoints/)** - All 6 endpoints with schemas and examples
- **[SQL Examples](docs/reference/SQL_EXAMPLES.md)** - Query patterns and best practices
- **[API Overview](docs/reference/API_OVERVIEW.md)** - Energy Charts API documentation

**Development:**
- **[CLAUDE.md](CLAUDE.md)** - AI assistant development guide
- **[Supabase v2 API](docs/developers/SUPABASE_V2_API.md)** - FDW implementation patterns

### Project Structure

```
supabase-fdw-energy-charts/
├── src/
│   └── lib.rs                    # Main FDW implementation
├── wit/
│   └── world.wit                 # WASM interface definitions
├── .github/
│   └── workflows/
│       └── release.yml           # Automated build & release
├── Cargo.toml                    # Rust configuration
├── README.md                     # This file
└── docs/                         # Documentation
```

### Key Implementation Files

- **src/lib.rs** - Core FDW logic (init, begin_scan, iter_scan)
- **wit/world.wit** - WebAssembly Interface Type (WIT) definitions
- **Cargo.toml** - Dependencies and build configuration

## Quick Reference

### Key Architecture Decisions

- **Multi-Endpoint Binary** - Single WASM serves all 6 endpoints
- **Multi-Request Support** - IN clause triggers multiple API calls with merged results
- **Array Parsing** - Energy Charts returns time series arrays (96-1,241 elements)
- **Clean Schemas** - Removed API metadata for AI-friendly context (26 columns total)

## Performance

- **API Latency:** 200-500ms per request
- **WASM Overhead:** 5-10ms
- **Total Query Time:** < 2 seconds
- **Response Sizes:** 1.8 KB (signal) to 12 KB (public_power)
- **Data Points:** 96 rows (time series) to 1,632 rows (production detail)
- **Multi-Request:** IN clause may trigger 2-17 API calls (merged results)

## Contributing

Contributions are welcome! Please:

1. Read [CLAUDE.md](CLAUDE.md) for development guidelines
2. Test locally with Supabase CLI before creating PR
3. Update endpoint documentation for schema changes
4. Ensure WASM binary size stays < 150 KB
5. Verify zero WASI CLI imports (`wasm-tools component wit` should show none)
6. Follow Supabase v2 API patterns (see [docs/reference/SUPABASE_V2_API.md](docs/reference/SUPABASE_V2_API.md))

## License

Apache 2.0 (matches Supabase Wrappers framework)

## Related Projects

- [Supabase Wrappers](https://github.com/supabase/wrappers) - WASM FDW framework
- [Energy Charts API](https://api.energy-charts.info) - Source of energy data

## Support

- **Documentation:** See `docs/` folder
- **Issues:** GitHub Issues
- **Energy Charts API:** https://api.energy-charts.info
- **Supabase WASM FDW:** https://supabase.com/blog/postgres-foreign-data-wrappers-with-wasm
