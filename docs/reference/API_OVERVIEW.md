# Energy Charts API Overview

**Provider:** Energy Charts
**Authority:** Fraunhofer Institute for Solar Energy Systems ISE
**Base URL:** https://api.energy-charts.info
**Authentication:** None required
**Coverage:** European countries
**Update Frequency:** Every 15 minutes
**Documentation:** https://api.energy-charts.info

---

## About Energy Charts

Energy Charts is a research platform by the Fraunhofer Institute for Solar Energy Systems (ISE), providing comprehensive data on electricity generation, capacity, and renewable energy across Europe.

**Key Features:**
- Real-time electricity generation data
- Renewable energy forecasts
- Historical capacity data (1990-present)
- Day-ahead electricity prices
- No authentication required
- Free for research and non-commercial use

---

## API Characteristics

### Rate Limits

- **Limit:** 10,000 requests/day per IP
- **Recommendation:** Cache data locally with materialized views
- **Refresh Rate:** API updates every 15 minutes
- **Best Practice:** Refresh cached data every 15-30 minutes

### Response Format

All endpoints return JSON with consistent structure:

**Time Series Endpoints:**
```json
{
  "unix_seconds": [1761170400, 1761171300, ...],  // 96 timestamps
  "field1": [value1, value2, ...],                // 96 values
  "field2": [value1, value2, ...]                 // 96 values
}
```

**Characteristics:**
- Arrays of 96 elements (24 hours × 4 quarters)
- 15-minute intervals (900 seconds)
- Parallel arrays (same index = same time point)

**Historical Endpoint (installed_power):**
```json
{
  "production_type": [...],
  "1990": [value1, null, ...],  // Sparse arrays
  "1991": [value1, value2, ...],
  // ...
  "2023": [value1, value2, ...]
}
```

**Characteristics:**
- Sparse arrays (NULL for missing data)
- Year-based columns
- Variable row counts (1-1,241 rows)

### Error Handling

**HTTP 404 - Not Found:**
```json
{
  "error": "Country not found"
}
```
**Cause:** Invalid parameter (e.g., unsupported country code)

**HTTP 429 - Too Many Requests:**
```json
{
  "error": "Rate limit exceeded"
}
```
**Cause:** Exceeded 10,000 requests/day limit

**HTTP 503 - Service Unavailable:**
```json
{
  "error": "Temporary service outage"
}
```
**Cause:** API maintenance or downtime

---

## Supported Countries

Energy Charts covers most European countries:

```
de - Germany (primary, most complete data)
fr - France
es - Spain
it - Italy
pl - Poland
nl - Netherlands
be - Belgium
at - Austria
ch - Switzerland
dk - Denmark
se - Sweden
no - Norway
fi - Finland
uk - United Kingdom
ie - Ireland
pt - Portugal
gr - Greece
cz - Czech Republic
hu - Hungary
ro - Romania
bg - Bulgaria
hr - Croatia
si - Slovenia
sk - Slovakia
ee - Estonia
lv - Latvia
lt - Lithuania
```

**Note:** Data completeness varies by country. Germany has the most comprehensive coverage.

---

## Bidding Zones (Electricity Prices)

The `price` endpoint uses bidding zones (BZN) instead of countries:

```
DE-LU - Germany-Luxembourg
FR - France
ES - Spain
IT-North - Italy North
IT-Centre-North - Italy Centre-North
IT-Centre-South - Italy Centre-South
IT-South - Italy South
IT-Sicily - Sicily
IT-Sardinia - Sardinia
PL - Poland
NL - Netherlands
BE - Belgium
AT - Austria
CH - Switzerland
DK1 - Denmark West
DK2 - Denmark East
SE1 - Sweden North
SE2 - Sweden Centre-North
SE3 - Sweden Centre-South
SE4 - Sweden South
NO1 - Norway South
NO2 - Norway Southwest
NO3 - Norway Central
NO4 - Norway North
NO5 - Norway West
FI - Finland
UK - United Kingdom
IE - Ireland
PT - Portugal
GR - Greece
CZ - Czech Republic
HU - Hungary
RO - Romania
BG - Bulgaria
HR - Croatia
SI - Slovenia
SK - Slovakia
EE - Estonia
LV - Latvia
LT - Lithuania
```

---

## Production Types

### public_power Endpoint (17 Types)

**Renewable Sources:**
- Solar
- Wind Offshore
- Wind
- Biomass
- Hydro Run-of-River
- Hydro Water Reservoir
- Geothermal
- Others (other renewable sources)

**Non-Renewable Sources:**
- Nuclear
- Fossil Brown Coal/Lignite
- Fossil Hard Coal
- Fossil Gas
- Fossil Oil
- Waste (non-renewable portion)

**Special Categories:**
- Hydro Pumped Storage (consumption when pumping, generation when releasing)
- Load (total consumption)
- Residual Load (consumption minus renewable generation)

### public_power_forecast Endpoint

**Supported Types:**
- solar
- wind_onshore
- wind_offshore

**Note:** Only renewable sources with reliable forecasting models.

### installed_power Endpoint

Similar to `public_power` but includes additional categories:
- Battery Storage
- Pumped Storage
- Seasonal Storage

---

## Data Quality & Accuracy

### Data Sources

- **Real-time generation:** European Network of Transmission System Operators (ENTSO-E)
- **Installed capacity:** National energy agencies and ENTSO-E
- **Forecasts:** Weather models + historical generation patterns
- **Prices:** Day-ahead market data from power exchanges

### Update Latency

- **Real-time data:** 15-30 minutes delay
- **Forecasts:** Updated every 15 minutes
- **Historical capacity:** Updated annually
- **Prices:** Day-ahead (available 12-36 hours in advance)

### Known Limitations

1. **Sparse Data:** Some countries/years have incomplete installed capacity data
2. **Forecast Accuracy:** Weather-dependent, typically 80-95% accurate
3. **Production Type Naming:** Inconsistent capitalization between endpoints
   - `public_power`: "Solar" (capitalized)
   - `public_power_forecast`: "solar" (lowercase)
4. **Time Zones:** All timestamps in UTC

---

## API Versioning & Changes

### Current Status

- **API Version:** Stable (no version number in URL)
- **Breaking Changes:** Rare, usually announced via website
- **Deprecation:** No endpoints currently deprecated
- **Monitoring:** Check `deprecated` field in responses (when available)

### Change History

- **2023:** Added renewable share forecast endpoint
- **2022:** Expanded production types (added battery storage)
- **2021:** Added postal code support for signal endpoint
- **2020:** Initial public API release

---

## Best Practices

### Caching Strategy

**Materialized Views (Recommended):**
```sql
-- Cache signal data (refresh every 15 min)
CREATE MATERIALIZED VIEW mv_signal_cache AS
SELECT * FROM fdw_energy_charts.signal WHERE country = 'de';

-- Refresh with pg_cron
SELECT cron.schedule('refresh-signal', '*/15 * * * *',
  'REFRESH MATERIALIZED VIEW mv_signal_cache');
```

**Benefits:**
- Sub-millisecond query response
- Reduces API calls (stays under rate limits)
- Matches API update frequency

### Rate Limit Management

```sql
-- Track API calls
CREATE TABLE IF NOT EXISTS api_call_log (
  id SERIAL PRIMARY KEY,
  called_at TIMESTAMPTZ DEFAULT NOW(),
  endpoint TEXT,
  country TEXT
);

-- Monitor daily usage
SELECT
  endpoint,
  COUNT(*) as calls_today
FROM api_call_log
WHERE called_at >= CURRENT_DATE
GROUP BY endpoint;
```

### Error Handling

```sql
-- Graceful error handling in PL/pgSQL
DO $$
DECLARE
  result RECORD;
BEGIN
  BEGIN
    SELECT * INTO result
    FROM fdw_energy_charts.signal
    WHERE country = 'de';

    IF NOT FOUND THEN
      RAISE NOTICE 'No data available';
    END IF;

  EXCEPTION
    WHEN OTHERS THEN
      RAISE NOTICE 'API error: %', SQLERRM;
      -- Fallback to cached data
      SELECT * INTO result FROM mv_signal_cache;
  END;
END $$;
```

---

## Use Cases

### Smart Home Automation

Use `signal` endpoint to schedule appliances during high renewable periods:
- Dishwasher: Schedule for green signal (signal=2)
- Washing machine: Avoid red signal (signal=0)
- EV charging: Optimize for green + low price

### Energy Trading

Combine `price` + `ren_share_forecast` for trading decisions:
- Buy when renewable forecast high + price low
- Sell when renewable forecast low + price high

### Grid Balancing

Use `public_power` + `public_power_forecast` for supply/demand matching:
- Compare forecast vs actual generation
- Identify forecast errors
- Adjust grid operations in real-time

### Capacity Planning

Use `installed_power` for long-term planning:
- Track renewable capacity growth
- Model future grid scenarios
- Plan new installations

### Research & Analysis

Access to comprehensive European energy data:
- Academic research
- Policy analysis
- Market studies
- Renewable energy transition tracking

---

## Support & Resources

- **API Documentation:** https://api.energy-charts.info
- **Energy Charts Website:** https://energy-charts.info (interactive visualizations)
- **Fraunhofer ISE:** https://www.ise.fraunhofer.de
- **Contact:** Via Energy Charts website
- **Updates:** Check website for announcements

---

## License & Terms

- **Usage:** Free for research and non-commercial use
- **Attribution:** Credit Fraunhofer ISE and Energy Charts
- **Commercial Use:** Contact Fraunhofer ISE for licensing
- **Data Rights:** Fraunhofer ISE retains all rights
- **Redistribution:** Not permitted without permission

**Recommended Attribution:**
```
Data source: Energy Charts by Fraunhofer Institute for Solar Energy Systems ISE
URL: https://energy-charts.info
```

---

## See Also

- **[Endpoints Overview](../endpoints/README.md)** - Comparison of all 6 FDW endpoints
- **[SQL Examples](SQL_EXAMPLES.md)** - Query patterns and examples
- **[Troubleshooting Guide](../guides/TROUBLESHOOTING.md)** - Common API issues
- **[CLAUDE.md](../../CLAUDE.md)** - Project quick reference
