# Price Endpoint

**Endpoint:** `price`
**Status:** ✅ Production Ready (v0.2.0)
**API:** https://api.energy-charts.info/price

Day-ahead electricity market prices. Returns 96 time series data points (15-minute intervals over 24 hours).

## Schema

```sql
CREATE FOREIGN TABLE fdw_energy_charts.price (
  unix_seconds bigint,
  price numeric,
  bzn text
)
SERVER energy_charts_server
OPTIONS (object 'price', rowid_column 'unix_seconds');
```

## Columns

| Column | Type | Description | Values |
|--------|------|-------------|--------|
| `unix_seconds` | bigint | Unix timestamp (15-min intervals) | Required |
| `price` | numeric | Electricity price (EUR/MWh) | Can be negative |
| `bzn` | text | Bidding zone code | Required, default: 'DE-LU' |

### Bidding Zones

Common bidding zones:
- `DE-LU` - Germany-Luxembourg (most common)
- `AT` - Austria
- `FR` - France
- `DK1` - Denmark West
- `DK2` - Denmark East
- `NL` - Netherlands

## WHERE Clause Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| `bzn` | text | No | 'DE-LU' | Bidding zone code |

## Basic Usage

```sql
-- Germany-Luxembourg (default)
SELECT * FROM fdw_energy_charts.price WHERE bzn = 'DE-LU';

-- Other bidding zone
SELECT * FROM fdw_energy_charts.price WHERE bzn = 'FR';

-- Find cheapest hours
SELECT TO_TIMESTAMP(unix_seconds) as time, price
FROM fdw_energy_charts.price
WHERE bzn = 'DE-LU'
ORDER BY price ASC
LIMIT 5;
```

## Response Characteristics

- **Rows:** Always 96
- **Update Frequency:** 15 minutes
- **Response Size:** ~1.9 KB
- **Query Time:** < 2 seconds
- **Price Range:** Can be negative (surplus) or very high (scarcity)

## See Also

- **[Endpoints Overview](README.md)** - All endpoints with examples
- **[SQL Examples](../reference/SQL_EXAMPLES.md)** - Advanced query patterns
- **[QUICKSTART](../../QUICKSTART.md)** - 3-minute setup guide
