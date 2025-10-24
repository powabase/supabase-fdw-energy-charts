# Signal Endpoint

**Endpoint:** `signal`
**Status:** ✅ Production Ready (v0.2.0)
**API:** https://api.energy-charts.info/signal

Traffic light system for optimal electricity usage based on renewable energy availability. Returns 96 time series data points (15-minute intervals over 24 hours).

## Schema

```sql
CREATE FOREIGN TABLE fdw_energy_charts.signal (
  unix_seconds bigint,
  share numeric,
  signal integer,
  country text,
  postal_code text
)
SERVER energy_charts_server
OPTIONS (object 'signal', rowid_column 'unix_seconds');
```

## Columns

| Column | Type | Description | Values |
|--------|------|-------------|--------|
| `unix_seconds` | bigint | Unix timestamp (15-min intervals) | Required |
| `share` | numeric | Renewable energy share (%) | 0-100 |
| `signal` | integer | Traffic light indicator | -1, 0, 1, 2 |
| `country` | text | ISO 3166-1 alpha-2 country code | Required, default: 'de' |
| `postal_code` | text | Location-specific postal code | Optional |

### Signal Values

| Value | Color | Meaning | Action |
|-------|-------|---------|--------|
| **2** | 🟢 Green | High renewable (>60%) | Best time to use energy |
| **1** | 🟡 Yellow | Moderate (40-60%) | Flexible usage OK |
| **0** | 🔴 Red | Low renewable (<40%) | Avoid energy-intensive tasks |
| **-1** | ⚫ Gray | No data | Wait for next update |

## WHERE Clause Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| `country` | text | No | 'de' | Country code (de, fr, dk, at, etc.) |
| `postal_code` | text | No | NULL | Location-specific signal |

## Basic Usage

```sql
-- Germany (default)
SELECT * FROM fdw_energy_charts.signal WHERE country = 'de';

-- Other country
SELECT * FROM fdw_energy_charts.signal WHERE country = 'fr';

-- Location-specific
SELECT * FROM fdw_energy_charts.signal
WHERE country = 'de' AND postal_code = '10115';
```

## Response Characteristics

- **Rows:** Always 96
- **Update Frequency:** 15 minutes
- **Response Size:** ~1.8 KB
- **Query Time:** < 2 seconds

## See Also

- **[Endpoints Overview](README.md)** - All endpoints with examples
- **[SQL Examples](../reference/SQL_EXAMPLES.md)** - Advanced query patterns
- **[QUICKSTART](../../QUICKSTART.md)** - 3-minute setup guide
