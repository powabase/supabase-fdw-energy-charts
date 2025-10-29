# Release History

This document tracks all releases of the Energy Charts WASM FDW wrapper.

## How to Use This File

- **Version Numbers**: This is the single source of truth for version information
- **Checksums**: See [GitHub Releases](https://github.com/powabase/supabase-fdw-energy-charts/releases) for SHA256 checksums (computed at build time)
- **Breaking Changes**: See [MIGRATION.md](MIGRATION.md) for detailed migration guides
- **Schemas**: See [QUICKSTART.md](QUICKSTART.md) for current schemas

---

## v0.6.0 (October 29, 2025) - BREAKING CHANGES ⚠️

**Status**: Production Ready (Code complete, tested against local Supabase)

### Release Information
- **Binary Size**: 114 KB
- **Build Target**: wasm32-unknown-unknown
- **WASI CLI Imports**: 0 (perfect!)
- **Download**: [GitHub Release v0.6.0](https://github.com/powabase/supabase-fdw-energy-charts/releases/tag/v0.6.0)

### Breaking Changes

This release introduces breaking changes to achieve **100% compliance** with PostgreSQL and Supabase best practices for foreign data wrapper schema design.

**All users must recreate foreign tables and update queries.**

### What Changed

1. **Temporal Types**: All BIGINT unix_seconds → TIMESTAMPTZ
   - 5 endpoints now use native PostgreSQL temporal types
   - Enables native temporal operations (INTERVAL, date arithmetic, timezone support)
   - Enables cross-endpoint JOINs on timestamps

2. **Table Rename**: `ren_share_forecast` → `renewable_share_forecast`

3. **Column Renames**: 22 columns renamed across 6 endpoints
   - Removed abbreviations (`bzn` → `bidding_zone_code`)
   - Added unit suffixes (`share` → `renewable_share_percent`)
   - Specific temporal names (`unix_seconds` → `observed_at`/`forecast_at`)
   - Contextualized generic names (`year` → `data_year`)

### Benefits

- **Native PostgreSQL Operations**: Use INTERVAL, EXTRACT, date arithmetic on temporal columns
- **Cross-Endpoint JOINs**: Join tables on TIMESTAMPTZ fields
- **AI-Friendly**: Consistent naming for LLM query generation
- **Standards Compliant**: Matches 8M+ row MaStR database patterns
- **Type Safety**: NUMERIC for measurements, TIMESTAMPTZ for temporal data

### Migration

**See [MIGRATION.md](MIGRATION.md)** for:
- Complete column mapping table (old → new)
- Step-by-step migration instructions
- 15+ before/after query examples
- Testing checklist
- Rollback plan

**Quick Summary**:
```sql
-- Drop old tables
DROP SCHEMA fdw_energy_charts CASCADE;

-- Update server to v0.6.0
ALTER SERVER energy_charts_server OPTIONS (
  SET fdw_package_version '0.6.0'
);

-- Recreate foreign tables with new schemas
-- See QUICKSTART.md for all 6 schemas
```

### Testing

Comprehensive testing performed:
- ✅ All 6 endpoints tested with local Supabase
- ✅ TIMESTAMPTZ operations verified (INTERVAL, EXTRACT, JOIN)
- ✅ Cross-endpoint temporal JOINs working
- ✅ Sparse data handling preserved
- ✅ Multi-request architecture verified (public_power_forecast)
- ✅ 100% compliance with Powabase standards

---

## v0.5.0 (October 23, 2025)

**Status**: Production Ready

### Release Information
- **Binary Size**: 115 KB
- **Build Target**: wasm32-unknown-unknown
- **Download**: [GitHub Release v0.5.0](https://github.com/powabase/supabase-fdw-energy-charts/releases/tag/v0.5.0)

### Changes

- Added `public_power_forecast` endpoint
- Multi-request architecture with IN clause support
- Tested with Supabase Wrappers 0.5.3
- 6 production-ready endpoints total

### Endpoints
1. `signal` - Renewable energy traffic light system
2. `price` - Day-ahead electricity prices
3. `ren_share_forecast` - Renewable share forecasts
4. `public_power` - Actual power production by source
5. `installed_power` - Historical installed capacity
6. `public_power_forecast` - Production forecasts (NEW)

---

## Version Numbering Scheme

This project follows [Semantic Versioning](https://semver.org/):

- **Major** (1.0.0): Incompatible API changes
- **Minor** (0.X.0): Backward-compatible functionality additions
- **Patch** (0.0.X): Backward-compatible bug fixes

**Pre-1.0**: Breaking changes may occur in minor versions (e.g., v0.5.0 → v0.6.0).

---

## Support

- **Documentation**: See [README.md](README.md) for overview
- **Issues**: [GitHub Issues](https://github.com/powabase/supabase-fdw-energy-charts/issues)
- **Migration Help**: See [MIGRATION.md](MIGRATION.md)
- **API Docs**: See [docs/reference/API_OVERVIEW.md](docs/reference/API_OVERVIEW.md)
