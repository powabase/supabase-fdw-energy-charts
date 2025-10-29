# Public Power Forecast Endpoint

**Endpoint:** `public_power_forecast`
**Status:** ✅ Production Ready (v0.6.0)
**API:** https://api.energy-charts.info/public_power_forecast

Renewable energy production forecasts. Returns time-series forecast data for solar and wind.

⚠️ **v0.6.0 Breaking Changes**: Column names changed for standards compliance. See [MIGRATION.md](../../MIGRATION.md).

## Schema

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

## Columns

| Column | Type | Description | Values |
|--------|------|-------------|--------|
| `forecast_at` | timestamptz | Forecast timestamp (15-min intervals) | Native PostgreSQL timestamp with timezone |
| `production_type` | text | Energy source (solar, wind_onshore, wind_offshore) | Required |
| `forecast_mw` | numeric | Forecasted power in MW | Always positive |
| `country` | text | Country code | Required, default: 'de' |

**Note**: v0.6.0 uses native TIMESTAMPTZ, enabling temporal operations like `INTERVAL`, `EXTRACT`, and date arithmetic.

### Production Types (3)

**Available:** `solar`, `wind_onshore`, `wind_offshore`

**Note:** Uses lowercase with underscores (different from `public_power` endpoint)

## WHERE Clause Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| `country` | text | No | 'de' | Country code (de, at, etc.) |
| `production_type` | text | No | All types | Filter by energy source |

**Supports:** `=` operator and `IN` clause for multiple types

## Basic Usage

```sql
-- Single type (96 rows)
SELECT * FROM fdw_energy_charts.public_power_forecast
WHERE country = 'de'
  AND production_type = 'solar';

-- Multiple types with IN clause (192 rows = 96 × 2)
SELECT * FROM fdw_energy_charts.public_power_forecast
WHERE production_type IN ('solar', 'wind_onshore');

-- Compare forecast vs actual
SELECT
  f.forecast_at,
  f.forecast_mw,
  a.power_mw as actual_mw,
  (a.power_mw - f.forecast_mw) as error_mw
FROM fdw_energy_charts.public_power_forecast f
LEFT JOIN fdw_energy_charts.public_power a
  ON f.forecast_at = a.observed_at
  AND a.production_type = 'Solar'  -- Note: capitalized in public_power
WHERE f.production_type = 'solar'
LIMIT 10;
```

## Response Characteristics

- **Rows:**
  - Single type: 96 rows
  - IN clause: 96 × N rows (N = number of types)
  - All types: 296 rows (96 + 96 + 104)
- **Update Frequency:** 15 minutes
- **Response Size:** ~2.1 KB per type
- **Query Time:** 1-3 seconds (depends on number of types)

**⚡ Performance Tip:** Use WHERE clause to limit API calls.

## See Also

- **[Endpoints Overview](README.md)** - All endpoints with examples
- **[SQL Examples](../reference/SQL_EXAMPLES.md)** - Forecast vs actual patterns
- **[QUICKSTART](../../QUICKSTART.md)** - 3-minute setup guide
