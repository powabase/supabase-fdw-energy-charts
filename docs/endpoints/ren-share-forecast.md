# Renewable Share Forecast Endpoint

**Endpoint:** `ren_share_forecast`
**Status:** ✅ Production Ready (v0.2.0)
**API:** https://api.energy-charts.info/ren_share_forecast

Renewable energy generation forecast broken down by source. Returns 96 time series data points (15-minute intervals over 24 hours).

## Schema

```sql
CREATE FOREIGN TABLE fdw_energy_charts.ren_share_forecast (
  unix_seconds bigint,
  ren_share numeric,
  solar_share numeric,
  wind_onshore_share numeric,
  wind_offshore_share numeric,
  other_res_share numeric
)
SERVER energy_charts_server
OPTIONS (object 'ren_share_forecast', rowid_column 'unix_seconds');
```

## Columns

| Column | Type | Description | NULL Handling |
|--------|------|-------------|---------------|
| `unix_seconds` | bigint | Unix timestamp (15-min intervals) | Never NULL |
| `ren_share` | numeric | Total renewable share (%) | Never NULL |
| `solar_share` | numeric | Solar generation share (%) | **NULL at night** |
| `wind_onshore_share` | numeric | Onshore wind share (%) | Never NULL |
| `wind_offshore_share` | numeric | Offshore wind share (%) | Never NULL |
| `other_res_share` | numeric | Other renewables share (%) | Never NULL |

### Important: Solar NULL Handling

Solar generation is physically impossible after sunset, so `solar_share` will be NULL during nighttime hours (typically 22 out of 96 rows).

## WHERE Clause Parameters

No WHERE clause parameters supported. Always returns Germany forecast data.

## Basic Usage

```sql
-- Get all forecast data
SELECT * FROM fdw_energy_charts.ren_share_forecast;

-- Daytime only (exclude NULL solar values)
SELECT * FROM fdw_energy_charts.ren_share_forecast
WHERE solar_share IS NOT NULL;

-- Calculate average renewable mix
SELECT
  ROUND(AVG(ren_share), 1) as avg_total,
  ROUND(AVG(solar_share), 1) as avg_solar,
  ROUND(AVG(wind_onshore_share), 1) as avg_wind_onshore,
  ROUND(AVG(wind_offshore_share), 1) as avg_wind_offshore
FROM fdw_energy_charts.ren_share_forecast
WHERE solar_share IS NOT NULL;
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
