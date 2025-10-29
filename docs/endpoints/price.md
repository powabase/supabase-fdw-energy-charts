# Price Endpoint

**Endpoint:** `price`
**Status:** ✅ Production Ready (v0.6.0)
**API:** https://api.energy-charts.info/price

Day-ahead electricity market prices. Returns 96 time series data points (15-minute intervals over 24 hours).

⚠️ **v0.6.0 Breaking Changes**: Column names changed for standards compliance. See [MIGRATION.md](../../MIGRATION.md).

## Schema

```sql
CREATE FOREIGN TABLE fdw_energy_charts.price (
  observed_at timestamp with time zone,
  price_eur_per_mwh numeric,
  bidding_zone_code text
)
SERVER energy_charts_server
OPTIONS (object 'price');
```

## Columns

| Column | Type | Description | Values |
|--------|------|-------------|--------|
| `observed_at` | timestamptz | Observation timestamp (15-min intervals) | Native PostgreSQL timestamp with timezone |
| `price_eur_per_mwh` | numeric | Electricity price (EUR/MWh) | Can be negative |
| `bidding_zone_code` | text | Bidding zone code | Required, default: 'DE-LU' |

**Note**: v0.6.0 uses native TIMESTAMPTZ, enabling temporal operations like `INTERVAL`, `EXTRACT`, and date arithmetic.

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
| `bidding_zone_code` | text | No | 'DE-LU' | Bidding zone code |

## Basic Usage

```sql
-- Germany-Luxembourg (default)
SELECT * FROM fdw_energy_charts.price WHERE bidding_zone_code = 'DE-LU';

-- Other bidding zone
SELECT * FROM fdw_energy_charts.price WHERE bidding_zone_code = 'FR';

-- Find cheapest hours (native TIMESTAMPTZ!)
SELECT observed_at as time, price_eur_per_mwh
FROM fdw_energy_charts.price
WHERE bidding_zone_code = 'DE-LU'
ORDER BY price_eur_per_mwh ASC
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
