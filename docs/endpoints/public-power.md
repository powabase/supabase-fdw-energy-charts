# Public Power Endpoint

**Endpoint:** `public_power`
**Status:** ✅ Production Ready (v0.6.0)
**API:** https://api.energy-charts.info/public_power

Real-time power generation by production type. Returns flattened time-series data.

⚠️ **v0.6.0 Breaking Changes**: Column names changed for standards compliance. See [MIGRATION.md](../../MIGRATION.md).

## Schema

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

## Columns

| Column | Type | Description | Values |
|--------|------|-------------|--------|
| `observed_at` | timestamptz | Observation timestamp (15-min intervals) | Native PostgreSQL timestamp with timezone |
| `production_type` | text | Energy source (Solar, Wind, etc.) | Required |
| `power_mw` | numeric | Power output in MW | Can be negative |
| `country` | text | Country code | Required, default: 'de' |

**Note**: v0.6.0 uses native TIMESTAMPTZ, enabling temporal operations like `INTERVAL`, `EXTRACT`, and date arithmetic.

### Production Types (17)

**Renewables:** Solar, Wind onshore, Wind offshore, Hydro Run-of-River, Hydro water reservoir, Biomass, Geothermal, Other renewables

**Conventional:** Nuclear, Brown coal, Hard coal, Oil, Gas, Other fossil

**Storage:** Hydro pumped storage

**Trading:** Import/Export

## WHERE Clause Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| `country` | text | No | 'de' | Country code (de, fr, dk, etc.) |
| `production_type` | text | No | All types | Filter by energy source |

**Supports:** `=` operator and `IN` clause for multiple types

## Basic Usage

```sql
-- Single production type (96 rows)
SELECT * FROM fdw_energy_charts.public_power
WHERE country = 'de'
  AND production_type = 'Solar';

-- Multiple types with IN clause (192 rows = 96 × 2)
SELECT * FROM fdw_energy_charts.public_power
WHERE country = 'de'
  AND production_type IN ('Solar', 'Wind onshore');

-- All production types (up to 1,632 rows = 96 × 17)
SELECT * FROM fdw_energy_charts.public_power
WHERE country = 'de';

-- Aggregate by type
SELECT
  production_type,
  ROUND(AVG(power_mw), 0) as avg_mw,
  ROUND(MAX(power_mw), 0) as peak_mw
FROM fdw_energy_charts.public_power
WHERE production_type IN ('Solar', 'Wind onshore', 'Wind offshore')
GROUP BY production_type;
```

## Response Characteristics

- **Rows:**
  - Single type: 96 rows
  - IN clause: 96 × N rows (N = number of types)
  - No WHERE: 1,632 rows (96 × 17 types)
- **Update Frequency:** 15 minutes
- **Response Size:** 2-12 KB (depends on filter)
- **Query Time:** 1-5 seconds (depends on number of types)

**⚡ Performance Tip:** Always use WHERE clause with `production_type` to limit API calls.

## See Also

- **[Endpoints Overview](README.md)** - All endpoints with examples
- **[SQL Examples](../reference/SQL_EXAMPLES.md)** - Advanced query patterns
- **[QUICKSTART](../../QUICKSTART.md)** - 3-minute setup guide
