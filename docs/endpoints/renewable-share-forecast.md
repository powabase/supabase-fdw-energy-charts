# Renewable Share Forecast Endpoint

**Endpoint:** `renewable_share_forecast` ⚠️ (renamed from `ren_share_forecast`)
**Status:** ✅ Production Ready (v0.6.0)
**API:** https://api.energy-charts.info/ren_share_forecast

Renewable energy generation forecast broken down by source. Returns 96 time series data points (15-minute intervals over 24 hours).

⚠️ **v0.6.0 Breaking Changes**: Table and column names changed for standards compliance. See [MIGRATION.md](../../MIGRATION.md).

## Schema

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

## Columns

| Column | Type | Description | NULL Handling |
|--------|------|-------------|---------------|
| `forecast_at` | timestamptz | Forecast timestamp (15-min intervals) | Never NULL |
| `renewable_share_percent` | numeric | Total renewable share (%) | Never NULL |
| `solar_share_percent` | numeric | Solar generation share (%) | **NULL at night** |
| `wind_onshore_share_percent` | numeric | Onshore wind share (%) | Never NULL |
| `wind_offshore_share_percent` | numeric | Offshore wind share (%) | Never NULL |
| `country` | text | Country code | Required, default: 'de' |

**Note**: v0.6.0 uses native TIMESTAMPTZ, enabling temporal operations like `INTERVAL`, `EXTRACT`, and date arithmetic.

### Important: Solar NULL Handling

Solar generation is physically impossible after sunset, so `solar_share_percent` will be NULL during nighttime hours (typically 22 out of 96 rows).

## WHERE Clause Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| `country` | text | No | 'de' | Country code (de, at, etc.) |

## Basic Usage

```sql
-- Get all forecast data
SELECT * FROM fdw_energy_charts.renewable_share_forecast WHERE country = 'de';

-- Daytime only (exclude NULL solar values)
SELECT * FROM fdw_energy_charts.renewable_share_forecast
WHERE country = 'de'
  AND solar_share_percent IS NOT NULL;

-- Calculate average renewable mix
SELECT
  ROUND(AVG(renewable_share_percent), 1) as avg_total,
  ROUND(AVG(solar_share_percent), 1) as avg_solar,
  ROUND(AVG(wind_onshore_share_percent), 1) as avg_wind_onshore,
  ROUND(AVG(wind_offshore_share_percent), 1) as avg_wind_offshore
FROM fdw_energy_charts.renewable_share_forecast
WHERE country = 'de'
  AND solar_share_percent IS NOT NULL;
```

## Response Characteristics

- **Rows:** Always 96
- **Update Frequency:** 15 minutes
- **Response Size:** ~2.5 KB
- **Query Time:** < 2 seconds
- **Solar NULLs:** ~22 rows (nighttime hours)

## See Also

- **[Endpoints Overview](README.md)** - All endpoints with examples
- **[SQL Examples](../reference/SQL_EXAMPLES.md)** - Advanced query patterns
- **[QUICKSTART](../../QUICKSTART.md)** - 3-minute setup guide
