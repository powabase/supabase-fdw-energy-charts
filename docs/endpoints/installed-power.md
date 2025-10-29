# Installed Power Endpoint

**Endpoint:** `installed_power`
**Status:** ✅ Production Ready (v0.6.0)
**API:** https://api.energy-charts.info/installed_power

Historical and projected installed capacity data (2002-2030). Returns annual capacity snapshots.

⚠️ **v0.6.0 Breaking Changes**: Column names changed for standards compliance. See [MIGRATION.md](../../MIGRATION.md).

## Schema

```sql
CREATE FOREIGN TABLE fdw_energy_charts.installed_power (
  data_year text,
  production_type text,
  capacity_gw numeric,
  country text
)
SERVER energy_charts_server
OPTIONS (object 'installed_power');
```

## Columns

| Column | Type | Description | Values |
|--------|------|-------------|--------|
| `data_year` | text | Year as string ('2002'-'2030') | Required |
| `production_type` | text | Energy source type | Required |
| `capacity_gw` | numeric | Installed capacity in GW | Always positive |
| `country` | text | Country code | Required, default: 'de' |

### Production Types (17)

**Renewables:** Solar, Wind onshore, Wind offshore, Hydro Run-of-River, Hydro water reservoir, Biomass, Geothermal, Battery storage, Other renewables

**Conventional:** Nuclear, Brown coal, Hard coal, Oil, Gas, Hydro pumped storage, Other fossil

**Note:** Returns sparse data - only years with capacity data (not all 29 years for each type)

## WHERE Clause Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| `country` | text | No | 'de' | Country code (de, at, etc.) |
| `production_type` | text | No | All types | Filter by energy source |
| `data_year` | text | No | All years | Filter by specific year |

**Supports:** `=` operator and `IN` clause

## Basic Usage

```sql
-- All historical data (sparse: ~343 rows)
SELECT * FROM fdw_energy_charts.installed_power WHERE country = 'de';

-- Specific year
SELECT * FROM fdw_energy_charts.installed_power
WHERE data_year = '2023';

-- Specific production type
SELECT * FROM fdw_energy_charts.installed_power
WHERE production_type = 'Solar'
ORDER BY data_year;

-- Track renewable growth
SELECT
  data_year,
  production_type,
  ROUND(capacity_gw / 1000, 1) as capacity_gw
FROM fdw_energy_charts.installed_power
WHERE production_type IN ('Solar', 'Wind onshore', 'Wind offshore')
  AND data_year BETWEEN '2015' AND '2023'
ORDER BY data_year, production_type;
```

## Response Characteristics

- **Rows:** 1-1,241 (depends on filters)
  - All data: ~343 rows (sparse)
  - Single year: ~17 rows
  - Single type: ~20 rows (years with data)
- **Update Frequency:** Annual
- **Response Size:** 3-10 KB
- **Query Time:** 1-3 seconds
- **Data Range:** 2002-2030 (historical + projections)

**Note:** Sparse data structure - many year/type combinations have no data (returns 0 rows for those combinations).

## See Also

- **[Endpoints Overview](README.md)** - All endpoints with examples
- **[SQL Examples](../reference/SQL_EXAMPLES.md)** - Capacity trend analysis
- **[QUICKSTART](../../QUICKSTART.md)** - 3-minute setup guide
