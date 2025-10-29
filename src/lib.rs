// Energy Charts WASM FDW - Multi-Endpoint Wrapper
//
// This wrapper enables querying multiple Energy Charts API endpoints
// as PostgreSQL foreign tables using WASM FDW.
//
// Supported endpoints:
// - signal: Renewable energy traffic light (0=red, 1=yellow, 2=green)
// - price: Day-ahead electricity prices (EUR/MWh)
// - renewable_share_forecast: Renewable energy share forecasts by source
// - public_power: Production power by type (solar, wind, fossil, etc.)
// - installed_power: Historical installed capacity (2002-2030)
// - public_power_forecast: Production forecasts by type (supports IN clause)
//
// API Documentation: https://api.energy-charts.info

#[allow(warnings)]
mod bindings;

use serde_json::Value as JsonValue;

use bindings::{
    exports::supabase::wrappers::routines::Guest,
    supabase::wrappers::{
        http, stats,
        types::{
            Cell, Column, Context, FdwError, FdwResult, ImportForeignSchemaStmt, OptionsType, Row,
            Value,
        },
        utils,
    },
};

/// Supported Energy Charts API endpoints
#[derive(Debug, Clone, Copy, PartialEq)]
enum EndpointType {
    Signal,
    Price,
    RenewableShareForecast,
    PublicPower,
    InstalledPower,
    PublicPowerForecast,
}

impl EndpointType {
    /// Parse endpoint type from OPTIONS object parameter
    fn from_object_name(name: &str) -> Result<Self, FdwError> {
        match name {
            "signal" => Ok(EndpointType::Signal),
            "price" => Ok(EndpointType::Price),
            "renewable_share_forecast" => Ok(EndpointType::RenewableShareForecast),
            "public_power" => Ok(EndpointType::PublicPower),
            "installed_power" => Ok(EndpointType::InstalledPower),
            "public_power_forecast" => Ok(EndpointType::PublicPowerForecast),
            _ => Err(format!("unsupported endpoint object '{}'", name)),
        }
    }

    /// Get API endpoint path
    fn endpoint_path(&self) -> &'static str {
        match self {
            EndpointType::Signal => "/signal",
            EndpointType::Price => "/price",
            EndpointType::RenewableShareForecast => "/ren_share_forecast",
            EndpointType::PublicPower => "/public_power",
            EndpointType::InstalledPower => "/installed_power",
            EndpointType::PublicPowerForecast => "/public_power_forecast",
        }
    }
}

/// Endpoint-specific data storage
#[derive(Debug, Default)]
enum EndpointData {
    #[default]
    None,
    Signal {
        observed_at: Vec<i64>,
        renewable_share_percent: Vec<f64>,
        signal: Vec<i32>,
    },
    Price {
        observed_at: Vec<i64>,
        price_eur_per_mwh: Vec<f64>,
    },
    RenewableShareForecast {
        forecast_at: Vec<i64>,
        renewable_share_percent: Vec<f64>,
        solar_share_percent: Vec<f64>,
        wind_onshore_share_percent: Vec<f64>,
        wind_offshore_share_percent: Vec<f64>,
    },
    PublicPower {
        // Flattened structure: store all rows pre-flattened
        observed_at: Vec<i64>,
        production_type: Vec<String>,
        power_mw: Vec<f64>,
    },
    InstalledPower {
        // Flattened structure: year as string (not unix_seconds!)
        data_year: Vec<String>,
        production_type: Vec<String>,
        capacity_gw: Vec<f64>,
    },
    PublicPowerForecast {
        // Flattened structure: multiple API calls merged into one result
        forecast_at: Vec<i64>,
        production_type: Vec<String>,
        forecast_mw: Vec<f64>,
    },
}

impl EndpointData {
    /// Get the number of rows in this dataset
    fn row_count(&self) -> usize {
        match self {
            EndpointData::None => 0,
            EndpointData::Signal { observed_at, .. } => observed_at.len(),
            EndpointData::Price { observed_at, .. } => observed_at.len(),
            EndpointData::RenewableShareForecast { forecast_at, .. } => forecast_at.len(),
            EndpointData::PublicPower { observed_at, .. } => observed_at.len(),
            EndpointData::InstalledPower { data_year, .. } => data_year.len(),
            EndpointData::PublicPowerForecast { forecast_at, .. } => forecast_at.len(),
        }
    }

    /// Clear all data
    fn clear(&mut self) {
        *self = EndpointData::None;
    }
}

#[derive(Debug, Default)]
struct EnergyChartsFdw {
    /// API base URL
    base_url: String,
    /// HTTP headers for requests
    headers: Vec<(String, String)>,
    /// Current endpoint type
    endpoint_type: Option<EndpointType>,
    /// Endpoint-specific cached data
    data: EndpointData,
    /// Query parameters from WHERE clause
    country: String,
    postal_code: Option<String>,
    bidding_zone_code: String, // Bidding zone for price endpoint
    production_types_filter: Option<Vec<String>>, // For public_power_forecast filtering
    /// Current row index for iteration
    current_row: usize,
    /// Temporary accumulators for multi-request endpoints (public_power_forecast)
    forecast_at_accumulator: Vec<i64>,
    production_type_accumulator: Vec<String>,
    forecast_mw_accumulator: Vec<f64>,
}

static mut INSTANCE: *mut EnergyChartsFdw = std::ptr::null_mut::<EnergyChartsFdw>();
static FDW_NAME: &str = "EnergyChartsFdw";

impl EnergyChartsFdw {
    fn init() {
        let instance = Self::default();
        unsafe {
            INSTANCE = Box::leak(Box::new(instance));
        }
    }

    fn this_mut() -> &'static mut Self {
        unsafe { &mut (*INSTANCE) }
    }

    /// Convert Energy Charts data at current row index to PostgreSQL cell
    fn get_cell_value(&self, tgt_col: &Column) -> Result<Option<Cell>, FdwError> {
        let tgt_col_name = tgt_col.name();
        let row_idx = self.current_row;

        // Check if we have data at current index
        if row_idx >= self.data.row_count() {
            return Err("row index out of bounds".to_owned());
        }

        // Map column name to data based on endpoint type and column name
        let cell = match &self.data {
            EndpointData::Signal {
                observed_at,
                renewable_share_percent,
                signal,
            } => {
                match tgt_col_name.as_str() {
                    // Convert unix seconds to PostgreSQL microseconds for TIMESTAMPTZ
                    "observed_at" => observed_at
                        .get(row_idx)
                        .map(|&seconds| Cell::Timestamptz(seconds * 1_000_000)),
                    "renewable_share_percent" => renewable_share_percent
                        .get(row_idx)
                        .map(|&v| Cell::Numeric(v)),
                    "signal" => signal.get(row_idx).map(|&v| Cell::I32(v)),
                    "country" => Some(Cell::String(self.country.clone())),
                    "postal_code" => self.postal_code.as_ref().map(|pc| Cell::String(pc.clone())),
                    _ => {
                        return Err(format!(
                            "unknown column '{}' for signal endpoint",
                            tgt_col_name
                        ))
                    }
                }
            }
            EndpointData::Price {
                observed_at,
                price_eur_per_mwh,
            } => {
                match tgt_col_name.as_str() {
                    // Convert unix seconds to PostgreSQL microseconds for TIMESTAMPTZ
                    "observed_at" => observed_at
                        .get(row_idx)
                        .map(|&seconds| Cell::Timestamptz(seconds * 1_000_000)),
                    "price_eur_per_mwh" => {
                        price_eur_per_mwh.get(row_idx).map(|&v| Cell::Numeric(v))
                    }
                    "bidding_zone_code" => Some(Cell::String(self.bidding_zone_code.clone())),
                    _ => {
                        return Err(format!(
                            "unknown column '{}' for price endpoint",
                            tgt_col_name
                        ))
                    }
                }
            }
            EndpointData::RenewableShareForecast {
                forecast_at,
                renewable_share_percent,
                solar_share_percent,
                wind_onshore_share_percent,
                wind_offshore_share_percent,
            } => {
                match tgt_col_name.as_str() {
                    // Convert unix seconds to PostgreSQL microseconds for TIMESTAMPTZ
                    "forecast_at" => forecast_at
                        .get(row_idx)
                        .map(|&seconds| Cell::Timestamptz(seconds * 1_000_000)),
                    "renewable_share_percent" => renewable_share_percent
                        .get(row_idx)
                        .map(|&v| Cell::Numeric(v)),
                    "solar_share_percent" => {
                        solar_share_percent.get(row_idx).map(|&v| Cell::Numeric(v))
                    }
                    "wind_onshore_share_percent" => wind_onshore_share_percent
                        .get(row_idx)
                        .map(|&v| Cell::Numeric(v)),
                    "wind_offshore_share_percent" => wind_offshore_share_percent
                        .get(row_idx)
                        .map(|&v| Cell::Numeric(v)),
                    "country" => Some(Cell::String(self.country.clone())),
                    _ => {
                        return Err(format!(
                            "unknown column '{}' for renewable_share_forecast endpoint",
                            tgt_col_name
                        ))
                    }
                }
            }
            EndpointData::PublicPower {
                observed_at,
                production_type,
                power_mw,
            } => {
                match tgt_col_name.as_str() {
                    // Convert unix seconds to PostgreSQL microseconds for TIMESTAMPTZ
                    "observed_at" => observed_at
                        .get(row_idx)
                        .map(|&seconds| Cell::Timestamptz(seconds * 1_000_000)),
                    "production_type" => production_type
                        .get(row_idx)
                        .map(|v| Cell::String(v.clone())),
                    "power_mw" => power_mw.get(row_idx).map(|&v| Cell::Numeric(v)),
                    "country" => Some(Cell::String(self.country.clone())),
                    _ => {
                        return Err(format!(
                            "unknown column '{}' for public_power endpoint",
                            tgt_col_name
                        ))
                    }
                }
            }
            EndpointData::InstalledPower {
                data_year,
                production_type,
                capacity_gw,
            } => {
                match tgt_col_name.as_str() {
                    // Use .get() for safe bounds checking
                    "data_year" => data_year.get(row_idx).map(|v| Cell::String(v.clone())),
                    "production_type" => production_type
                        .get(row_idx)
                        .map(|v| Cell::String(v.clone())),
                    "capacity_gw" => capacity_gw.get(row_idx).map(|&v| Cell::Numeric(v)),
                    "country" => Some(Cell::String(self.country.clone())),
                    _ => {
                        return Err(format!(
                            "unknown column '{}' for installed_power endpoint",
                            tgt_col_name
                        ))
                    }
                }
            }
            EndpointData::PublicPowerForecast {
                forecast_at,
                production_type,
                forecast_mw,
            } => {
                match tgt_col_name.as_str() {
                    // Convert unix seconds to PostgreSQL microseconds for TIMESTAMPTZ
                    "forecast_at" => forecast_at
                        .get(row_idx)
                        .map(|&seconds| Cell::Timestamptz(seconds * 1_000_000)),
                    "production_type" => production_type
                        .get(row_idx)
                        .map(|v| Cell::String(v.clone())),
                    "forecast_mw" => forecast_mw.get(row_idx).map(|&v| Cell::Numeric(v)),
                    "country" => Some(Cell::String(self.country.clone())),
                    _ => {
                        return Err(format!(
                            "unknown column '{}' for public_power_forecast endpoint",
                            tgt_col_name
                        ))
                    }
                }
            }
            EndpointData::None => {
                return Err("no data loaded - fetch_source_data not called".to_owned());
            }
        };

        Ok(cell)
    }

    /// Create HTTP request for Energy Charts API based on endpoint type
    fn create_request(&self) -> Result<http::Request, FdwError> {
        let endpoint_type = self
            .endpoint_type
            .ok_or("endpoint type not set - call begin_scan first")?;

        let endpoint_path = endpoint_type.endpoint_path();

        // Build URL with appropriate query parameters for each endpoint
        let url = match endpoint_type {
            EndpointType::Signal => {
                let mut url = format!(
                    "{}{}?country={}",
                    self.base_url, endpoint_path, self.country
                );
                if let Some(pc) = &self.postal_code {
                    url.push_str(&format!("&postal_code={}", pc));
                }
                url
            }
            EndpointType::Price => {
                format!(
                    "{}{}?bzn={}",
                    self.base_url, endpoint_path, self.bidding_zone_code
                )
            }
            EndpointType::RenewableShareForecast => {
                format!(
                    "{}{}?country={}",
                    self.base_url, endpoint_path, self.country
                )
            }
            EndpointType::PublicPower => {
                format!(
                    "{}{}?country={}",
                    self.base_url, endpoint_path, self.country
                )
            }
            EndpointType::InstalledPower => {
                format!(
                    "{}{}?country={}",
                    self.base_url, endpoint_path, self.country
                )
            }
            EndpointType::PublicPowerForecast => {
                // Note: This case is not used - PublicPowerForecast builds URLs directly
                // in fetch_source_data for multi-request handling
                format!(
                    "{}{}?country={}",
                    self.base_url, endpoint_path, self.country
                )
            }
        };

        Ok(http::Request {
            method: http::Method::Get,
            url,
            headers: self.headers.clone(),
            body: String::default(),
        })
    }

    /// Fetch data from Energy Charts API based on endpoint type
    fn fetch_source_data(&mut self) -> FdwResult {
        let endpoint_type = self
            .endpoint_type
            .ok_or("endpoint type not set - call begin_scan first")?;

        // Log request details
        let log_msg = match endpoint_type {
            EndpointType::Signal => format!(
                "Fetching Energy Charts signal: country={}, postal_code={:?}",
                self.country, self.postal_code
            ),
            EndpointType::Price => format!(
                "Fetching Energy Charts price: bidding_zone_code={}",
                self.bidding_zone_code
            ),
            EndpointType::RenewableShareForecast => format!(
                "Fetching Energy Charts renewable_share_forecast: country={}",
                self.country
            ),
            EndpointType::PublicPower => format!(
                "Fetching Energy Charts public_power: country={}",
                self.country
            ),
            EndpointType::InstalledPower => format!(
                "Fetching Energy Charts installed_power: country={}",
                self.country
            ),
            EndpointType::PublicPowerForecast => {
                let types_count = self
                    .production_types_filter
                    .as_ref()
                    .map(|v| v.len())
                    .unwrap_or(3); // default set has 3 types (solar, wind_onshore, wind_offshore)
                format!(
                    "Fetching Energy Charts public_power_forecast: country={}, {} production types",
                    self.country, types_count
                )
            }
        };
        utils::report_info(&log_msg);

        // Special handling for multi-request endpoints
        if endpoint_type == EndpointType::PublicPowerForecast {
            // Clear accumulators
            self.forecast_at_accumulator.clear();
            self.production_type_accumulator.clear();
            self.forecast_mw_accumulator.clear();

            // Determine which production types to fetch
            let types_to_fetch = self.production_types_filter.clone().unwrap_or_else(|| {
                // Default set: main renewable types with forecast support
                // Note: Only solar, wind_onshore, wind_offshore have forecast data
                vec![
                    "solar".to_string(),
                    "wind_onshore".to_string(),
                    "wind_offshore".to_string(),
                ]
            });

            let mut total_bytes = 0i64;

            // Make multiple API requests - one per production type
            for prod_type in &types_to_fetch {
                utils::report_info(&format!(
                    "Fetching forecast for production_type={}",
                    prod_type
                ));

                let url = format!(
                    "{}/public_power_forecast?country={}&production_type={}",
                    self.base_url, self.country, prod_type
                );

                let req = http::Request {
                    method: http::Method::Get,
                    url,
                    headers: self.headers.clone(),
                    body: String::default(),
                };

                let resp = http::get(&req)?;
                http::error_for_status(&resp).map_err(|err| format!("{}: {}", err, resp.body))?;

                total_bytes += resp.body.len() as i64;

                let resp_json: JsonValue = serde_json::from_str(&resp.body)
                    .map_err(|e| format!("JSON parse error for {}: {}", prod_type, e))?;

                // Accumulate this response
                self.parse_public_power_forecast_response(&resp_json, prod_type)?;
            }

            // Finalize accumulated data
            let total_rows = self.forecast_at_accumulator.len();
            self.data = EndpointData::PublicPowerForecast {
                forecast_at: self.forecast_at_accumulator.drain(..).collect(),
                production_type: self.production_type_accumulator.drain(..).collect(),
                forecast_mw: self.forecast_mw_accumulator.drain(..).collect(),
            };

            stats::inc_stats(FDW_NAME, stats::Metric::BytesIn, total_bytes);
            stats::inc_stats(FDW_NAME, stats::Metric::RowsIn, total_rows as i64);

            utils::report_info(&format!(
                "Fetched {} production types, {} total forecast data points",
                types_to_fetch.len(),
                total_rows
            ));
        } else {
            // Standard single-request endpoints
            let req = self.create_request()?;

            // Make HTTP request
            let resp = http::get(&req)?;

            // Check for HTTP errors
            http::error_for_status(&resp).map_err(|err| format!("{}: {}", err, resp.body))?;

            utils::report_info(&format!(
                "API Response: {} bytes, status {}",
                resp.body.len(),
                resp.status_code
            ));

            // Parse JSON response
            let resp_json: JsonValue =
                serde_json::from_str(&resp.body).map_err(|e| format!("JSON parse error: {}", e))?;

            // Parse response based on endpoint type
            match endpoint_type {
                EndpointType::Signal => {
                    self.parse_signal_response(&resp_json)?;
                }
                EndpointType::Price => {
                    self.parse_price_response(&resp_json)?;
                }
                EndpointType::RenewableShareForecast => {
                    self.parse_renewable_share_forecast_response(&resp_json)?;
                }
                EndpointType::PublicPower => {
                    self.parse_public_power_response(&resp_json)?;
                }
                EndpointType::InstalledPower => {
                    self.parse_installed_power_response(&resp_json)?;
                }
                EndpointType::PublicPowerForecast => {
                    unreachable!("PublicPowerForecast handled above")
                }
            }

            // Track stats
            let row_count = self.data.row_count();
            stats::inc_stats(FDW_NAME, stats::Metric::BytesIn, resp.body.len() as i64);
            stats::inc_stats(FDW_NAME, stats::Metric::RowsIn, row_count as i64);

            utils::report_info(&format!("Parsed {} time series data points", row_count));
        }

        // Reset row iterator
        self.current_row = 0;

        Ok(())
    }

    /// Parse signal endpoint response
    fn parse_signal_response(&mut self, resp_json: &JsonValue) -> FdwResult {
        let unix_seconds_arr = resp_json
            .get("unix_seconds")
            .and_then(|v| v.as_array())
            .ok_or("missing or invalid 'unix_seconds' array")?;

        let share_arr = resp_json
            .get("share")
            .and_then(|v| v.as_array())
            .ok_or("missing or invalid 'share' array")?;

        let signal_arr = resp_json
            .get("signal")
            .and_then(|v| v.as_array())
            .ok_or("missing or invalid 'signal' array")?;

        // Convert arrays to Rust vectors with new field names
        let observed_at = unix_seconds_arr.iter().filter_map(|v| v.as_i64()).collect();

        let renewable_share_percent = share_arr.iter().filter_map(|v| v.as_f64()).collect();

        let signal = signal_arr
            .iter()
            .filter_map(|v| v.as_i64().map(|i| i as i32))
            .collect();

        self.data = EndpointData::Signal {
            observed_at,
            renewable_share_percent,
            signal,
        };

        Ok(())
    }

    /// Parse price endpoint response
    fn parse_price_response(&mut self, resp_json: &JsonValue) -> FdwResult {
        let unix_seconds_arr = resp_json
            .get("unix_seconds")
            .and_then(|v| v.as_array())
            .ok_or("missing or invalid 'unix_seconds' array")?;

        let price_arr = resp_json
            .get("price")
            .and_then(|v| v.as_array())
            .ok_or("missing or invalid 'price' array")?;

        // Convert arrays to Rust vectors with new field names
        let observed_at = unix_seconds_arr.iter().filter_map(|v| v.as_i64()).collect();

        let price_eur_per_mwh = price_arr.iter().filter_map(|v| v.as_f64()).collect();

        self.data = EndpointData::Price {
            observed_at,
            price_eur_per_mwh,
        };

        Ok(())
    }

    /// Parse renewable_share_forecast endpoint response
    /// Note: solar_share array is shorter (74 elements) than others (96) because no solar after sunset
    /// We return all 96 rows with NULL for missing solar values
    fn parse_renewable_share_forecast_response(&mut self, resp_json: &JsonValue) -> FdwResult {
        let unix_seconds_arr = resp_json
            .get("unix_seconds")
            .and_then(|v| v.as_array())
            .ok_or("missing or invalid 'unix_seconds' array")?;

        let ren_share_arr = resp_json
            .get("ren_share")
            .and_then(|v| v.as_array())
            .ok_or("missing or invalid 'ren_share' array")?;

        let solar_share_arr = resp_json
            .get("solar_share")
            .and_then(|v| v.as_array())
            .ok_or("missing or invalid 'solar_share' array")?;

        let wind_onshore_arr = resp_json
            .get("wind_onshore_share")
            .and_then(|v| v.as_array())
            .ok_or("missing or invalid 'wind_onshore_share' array")?;

        let wind_offshore_arr = resp_json
            .get("wind_offshore_share")
            .and_then(|v| v.as_array())
            .ok_or("missing or invalid 'wind_offshore_share' array")?;

        // Convert arrays to Rust vectors with new field names - keep original lengths
        let forecast_at: Vec<i64> = unix_seconds_arr.iter().filter_map(|v| v.as_i64()).collect();

        let renewable_share_percent: Vec<f64> =
            ren_share_arr.iter().filter_map(|v| v.as_f64()).collect();

        let solar_share_percent: Vec<f64> =
            solar_share_arr.iter().filter_map(|v| v.as_f64()).collect();

        let wind_onshore_share_percent: Vec<f64> =
            wind_onshore_arr.iter().filter_map(|v| v.as_f64()).collect();

        let wind_offshore_share_percent: Vec<f64> = wind_offshore_arr
            .iter()
            .filter_map(|v| v.as_f64())
            .collect();

        // Log if solar_share is shorter (expected: ~74 vs 96 after sunset)
        if solar_share_percent.len() < forecast_at.len() {
            utils::report_info(&format!(
                "Solar data available for {} of {} forecast hours (no sunlight after index {})",
                solar_share_percent.len(),
                forecast_at.len(),
                solar_share_percent.len() - 1
            ));
        }

        // Store all arrays at their original lengths
        // solar_share will be shorter - we'll return NULL for missing indices in get_cell_value()
        self.data = EndpointData::RenewableShareForecast {
            forecast_at,
            renewable_share_percent,
            solar_share_percent,
            wind_onshore_share_percent,
            wind_offshore_share_percent,
        };

        Ok(())
    }

    /// Parse public_power endpoint response
    /// This endpoint returns nested arrays that need to be flattened into rows.
    /// Each production type has its own data array, and we create one row per (timestamp, production_type) pair.
    fn parse_public_power_response(&mut self, resp_json: &JsonValue) -> FdwResult {
        // 1. Extract unix_seconds array
        let unix_seconds_arr = resp_json
            .get("unix_seconds")
            .and_then(|v| v.as_array())
            .ok_or("missing or invalid 'unix_seconds' array")?;

        // 2. Extract production_types array
        let production_types_arr = resp_json
            .get("production_types")
            .and_then(|v| v.as_array())
            .ok_or("missing or invalid 'production_types' array")?;

        // 3. Define aggregate types to exclude (AI can calculate these from raw data)
        let excluded_types = [
            "Load",
            "Residual load",
            "Renewable share of load",
            "Renewable share of generation",
        ];

        // 4. Pre-allocate vectors with estimated size
        let estimated_rows = unix_seconds_arr.len() * production_types_arr.len();
        let mut observed_at_flat = Vec::with_capacity(estimated_rows);
        let mut production_type_flat = Vec::with_capacity(estimated_rows);
        let mut power_mw_flat = Vec::with_capacity(estimated_rows);

        // 5. Flatten nested structure: iterate through production types and timestamps
        let mut included_types = 0;
        let mut skipped_nulls = 0;

        for prod_type_obj in production_types_arr {
            // Extract production type name
            let name = prod_type_obj
                .get("name")
                .and_then(|v| v.as_str())
                .ok_or("missing production type name")?;

            // Skip aggregate types to reduce data size and complexity
            if excluded_types.contains(&name) {
                continue;
            }

            included_types += 1;

            // Extract data array for this production type
            let data_arr = prod_type_obj
                .get("data")
                .and_then(|v| v.as_array())
                .ok_or_else(|| format!("missing data array for '{}'", name))?;

            // Iterate through timestamps and values together
            for (idx, timestamp) in unix_seconds_arr.iter().enumerate() {
                let ts = timestamp
                    .as_i64()
                    .ok_or_else(|| format!("invalid timestamp at index {}", idx))?;

                // Use .get() for safe bounds checking (critical for NULL handling!)
                // If index is out of bounds or value is NULL, .get() returns None
                let power = data_arr.get(idx).and_then(|v| v.as_f64());

                // Only add row if power value exists (skip NULL values)
                if let Some(power_value) = power {
                    observed_at_flat.push(ts);
                    production_type_flat.push(name.to_string());
                    power_mw_flat.push(power_value);
                } else {
                    skipped_nulls += 1;
                }
            }
        }

        // 6. Capture metrics before moving data
        let total_rows = observed_at_flat.len();

        // 7. Store flattened data
        self.data = EndpointData::PublicPower {
            observed_at: observed_at_flat,
            production_type: production_type_flat,
            power_mw: power_mw_flat,
        };

        // 8. Log summary for debugging
        utils::report_info(&format!(
            "Flattened {} production types × {} timestamps = {} rows (skipped {} NULL values)",
            included_types,
            unix_seconds_arr.len(),
            total_rows,
            skipped_nulls
        ));

        Ok(())
    }

    /// Parse installed_power endpoint response
    /// This endpoint returns nested arrays with yearly capacity data (2002-2030).
    /// Time field is 'time' (year strings) not 'unix_seconds' (integers)!
    /// Data is sparse - many production types have NULL values for future years.
    fn parse_installed_power_response(&mut self, resp_json: &JsonValue) -> FdwResult {
        // 1. Extract time array (CRITICAL: 'time' not 'unix_seconds', strings not i64!)
        let time_arr = resp_json
            .get("time")
            .and_then(|v| v.as_array())
            .ok_or("missing or invalid 'time' array")?;

        // 2. Extract production_types array
        let production_types_arr = resp_json
            .get("production_types")
            .and_then(|v| v.as_array())
            .ok_or("missing or invalid 'production_types' array")?;

        // 3. Pre-allocate vectors with estimated size
        let estimated_rows = time_arr.len() * production_types_arr.len();
        let mut data_year_flat = Vec::with_capacity(estimated_rows);
        let mut production_type_flat = Vec::with_capacity(estimated_rows);
        let mut capacity_gw_flat = Vec::with_capacity(estimated_rows);

        // 4. Flatten nested structure: iterate through production types and years
        let mut included_types = 0;
        let mut skipped_nulls = 0;

        for prod_type_obj in production_types_arr {
            // Extract production type name
            let name = prod_type_obj
                .get("name")
                .and_then(|v| v.as_str())
                .ok_or("missing production type name")?;

            included_types += 1;

            // Extract data array for this production type
            let data_arr = prod_type_obj
                .get("data")
                .and_then(|v| v.as_array())
                .ok_or_else(|| format!("missing data array for '{}'", name))?;

            // Iterate through years and capacity values together
            for (idx, year_val) in time_arr.iter().enumerate() {
                let year = year_val
                    .as_str()
                    .ok_or_else(|| format!("invalid year at index {}", idx))?;

                // CRITICAL: Use .get() for sparse data handling
                // If index is out of bounds or value is NULL, .get() returns None
                let capacity = data_arr.get(idx).and_then(|v| v.as_f64());

                // Only add row if capacity value exists (skip NULL values)
                if let Some(capacity_value) = capacity {
                    data_year_flat.push(year.to_string());
                    production_type_flat.push(name.to_string());
                    capacity_gw_flat.push(capacity_value);
                } else {
                    skipped_nulls += 1;
                }
            }
        }

        // 5. Capture metrics before moving data
        let total_rows = data_year_flat.len();

        // 6. Store flattened data
        self.data = EndpointData::InstalledPower {
            data_year: data_year_flat,
            production_type: production_type_flat,
            capacity_gw: capacity_gw_flat,
        };

        // 7. Log summary for debugging
        utils::report_info(&format!(
            "Flattened {} production types × {} years = {} rows (skipped {} NULL values)",
            included_types,
            time_arr.len(),
            total_rows,
            skipped_nulls
        ));

        Ok(())
    }

    /// Parse public_power_forecast endpoint response (single production_type per call)
    /// This endpoint requires MULTIPLE API calls - one per production_type.
    /// Each call returns 96 forecast values for that specific type.
    /// Data is accumulated into temporary vectors and finalized after all calls complete.
    fn parse_public_power_forecast_response(
        &mut self,
        resp_json: &JsonValue,
        production_type: &str,
    ) -> FdwResult {
        // 1. Extract unix_seconds array
        let unix_seconds_arr = resp_json
            .get("unix_seconds")
            .and_then(|v| v.as_array())
            .ok_or("missing or invalid 'unix_seconds' array")?;

        // 2. Extract forecast_values array
        let forecast_values_arr = resp_json
            .get("forecast_values")
            .and_then(|v| v.as_array())
            .ok_or("missing or invalid 'forecast_values' array")?;

        // 3. Verify production_type in response matches request
        let response_type = resp_json
            .get("production_type")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");

        if response_type != production_type {
            utils::report_info(&format!(
                "Warning: requested '{}' but got '{}' in response",
                production_type, response_type
            ));
        }

        // 4. Accumulate data into temporary vectors (for multi-request merging)
        for (idx, ts_val) in unix_seconds_arr.iter().enumerate() {
            let ts = ts_val
                .as_i64()
                .ok_or_else(|| format!("invalid timestamp at index {}", idx))?;

            // Use .get() for safe bounds checking
            if let Some(forecast_value) = forecast_values_arr.get(idx).and_then(|v| v.as_f64()) {
                self.forecast_at_accumulator.push(ts);
                self.production_type_accumulator
                    .push(production_type.to_string());
                self.forecast_mw_accumulator.push(forecast_value);
            }
        }

        Ok(())
    }

    /// Extract query parameter value from quals
    fn extract_qual_string(
        quals: &[bindings::supabase::wrappers::types::Qual],
        field: &str,
    ) -> Option<String> {
        quals
            .iter()
            .find(|q| q.field() == field && q.operator() == "=")
            .and_then(|q| match q.value() {
                Value::Cell(Cell::String(s)) => Some(s),
                _ => None,
            })
    }

    /// Extract multiple string values from quals (handles both = and IN operators)
    /// Examples:
    ///   WHERE field = 'value'           → Some(vec!["value"])
    ///   WHERE field IN ('a', 'b', 'c')  → Some(vec!["a", "b", "c"])
    ///   No filter                       → None
    fn extract_qual_strings(
        quals: &[bindings::supabase::wrappers::types::Qual],
        field: &str,
    ) -> Option<Vec<String>> {
        for qual in quals {
            if qual.field() == field && qual.operator() == "=" {
                match qual.value() {
                    // Single value: WHERE field = 'value'
                    Value::Cell(Cell::String(s)) => {
                        return Some(vec![s]);
                    }
                    // Multiple values: WHERE field IN ('a', 'b', 'c')
                    Value::Array(arr) => {
                        let strings: Vec<String> = arr
                            .iter()
                            .filter_map(|cell| match cell {
                                Cell::String(s) => Some(s.clone()),
                                _ => None,
                            })
                            .collect();

                        if !strings.is_empty() {
                            return Some(strings);
                        }
                    }
                    _ => {}
                }
            }
        }
        None
    }
}

impl Guest for EnergyChartsFdw {
    fn host_version_requirement() -> String {
        "^0.1.0".to_string()
    }

    fn init(ctx: &Context) -> FdwResult {
        Self::init();
        let this = Self::this_mut();

        // Get server options
        let opts = ctx.get_options(&OptionsType::Server);
        this.base_url = opts.require_or("api_url", "https://api.energy-charts.info");

        // Set up HTTP headers
        this.headers.push((
            "user-agent".to_owned(),
            "Supabase Wrappers Energy Charts FDW".to_string(),
        ));
        this.headers
            .push(("accept".to_owned(), "application/json".to_string()));

        utils::report_info(&format!(
            "Energy Charts FDW initialized with URL: {}",
            this.base_url
        ));
        stats::inc_stats(FDW_NAME, stats::Metric::CreateTimes, 1);

        Ok(())
    }

    fn begin_scan(ctx: &Context) -> FdwResult {
        let this = Self::this_mut();

        // Get the 'object' option to determine endpoint type
        let opts = ctx.get_options(&OptionsType::Table);
        let object = opts.require("object")?;
        let endpoint_type = EndpointType::from_object_name(&object)?;
        this.endpoint_type = Some(endpoint_type);

        // Extract WHERE clause parameters based on endpoint type
        let quals = ctx.get_quals();

        match endpoint_type {
            EndpointType::Signal => {
                this.country = Self::extract_qual_string(&quals, "country")
                    .unwrap_or_else(|| "de".to_string());
                this.postal_code = Self::extract_qual_string(&quals, "postal_code");
            }
            EndpointType::Price => {
                this.bidding_zone_code = Self::extract_qual_string(&quals, "bidding_zone_code")
                    .unwrap_or_else(|| "DE-LU".to_string());
            }
            EndpointType::RenewableShareForecast => {
                this.country = Self::extract_qual_string(&quals, "country")
                    .unwrap_or_else(|| "de".to_string());
            }
            EndpointType::PublicPower => {
                this.country = Self::extract_qual_string(&quals, "country")
                    .unwrap_or_else(|| "de".to_string());
            }
            EndpointType::InstalledPower => {
                this.country = Self::extract_qual_string(&quals, "country")
                    .unwrap_or_else(|| "de".to_string());
            }
            EndpointType::PublicPowerForecast => {
                this.country = Self::extract_qual_string(&quals, "country")
                    .unwrap_or_else(|| "de".to_string());

                // Extract production_type filter (handles both = and IN operators)
                // Examples:
                //   WHERE production_type = 'solar' → Some(vec!["solar"])
                //   WHERE production_type IN ('solar', 'wind_onshore') → Some(vec!["solar", "wind_onshore"])
                //   No filter → None (will use default set: solar, wind_onshore, wind_offshore)
                this.production_types_filter =
                    Self::extract_qual_strings(&quals, "production_type");
            }
        }

        // Fetch data from API
        this.fetch_source_data()
    }

    fn iter_scan(ctx: &Context, row: &Row) -> Result<Option<u32>, FdwError> {
        let this = Self::this_mut();

        // Check if we've exhausted all rows
        if this.current_row >= this.data.row_count() {
            stats::inc_stats(FDW_NAME, stats::Metric::RowsOut, this.current_row as i64);
            return Ok(None);
        }

        // Populate row with values from current index
        for tgt_col in ctx.get_columns() {
            let cell = this.get_cell_value(&tgt_col)?;
            row.push(cell.as_ref());
        }

        // Move to next row
        this.current_row += 1;
        Ok(Some(0))
    }

    fn re_scan(_ctx: &Context) -> FdwResult {
        let this = Self::this_mut();
        this.current_row = 0;
        Ok(())
    }

    fn end_scan(_ctx: &Context) -> FdwResult {
        let this = Self::this_mut();
        this.data.clear();
        this.current_row = 0;
        Ok(())
    }

    fn begin_modify(_ctx: &Context) -> FdwResult {
        Err("modify operations on foreign table are not supported".to_owned())
    }

    fn insert(_ctx: &Context, _row: &Row) -> FdwResult {
        Ok(())
    }

    fn update(_ctx: &Context, _rowid: Cell, _row: &Row) -> FdwResult {
        Ok(())
    }

    fn delete(_ctx: &Context, _rowid: Cell) -> FdwResult {
        Ok(())
    }

    fn end_modify(_ctx: &Context) -> FdwResult {
        Ok(())
    }

    fn import_foreign_schema(
        _ctx: &Context,
        stmt: ImportForeignSchemaStmt,
    ) -> Result<Vec<String>, FdwError> {
        // Generate schemas for all supported endpoints
        let ret = vec![
            // Signal endpoint (v0.6.0 - standards compliant)
            format!(
                r#"create foreign table if not exists signal (
                observed_at timestamp with time zone,
                renewable_share_percent numeric,
                signal integer,
                country text,
                postal_code text
            )
            server {} options (
                object 'signal'
            )"#,
                stmt.server_name,
            ),
            // Price endpoint (v0.6.0 - standards compliant)
            format!(
                r#"create foreign table if not exists price (
                observed_at timestamp with time zone,
                price_eur_per_mwh numeric,
                bidding_zone_code text
            )
            server {} options (
                object 'price'
            )"#,
                stmt.server_name,
            ),
            // Renewable share forecast endpoint (v0.6.0 - TABLE RENAMED + standards compliant)
            format!(
                r#"create foreign table if not exists renewable_share_forecast (
                forecast_at timestamp with time zone,
                renewable_share_percent numeric,
                solar_share_percent numeric,
                wind_onshore_share_percent numeric,
                wind_offshore_share_percent numeric,
                country text
            )
            server {} options (
                object 'renewable_share_forecast'
            )"#,
                stmt.server_name,
            ),
            // Public power endpoint (v0.6.0 - standards compliant)
            format!(
                r#"create foreign table if not exists public_power (
                observed_at timestamp with time zone,
                production_type text,
                power_mw numeric,
                country text
            )
            server {} options (
                object 'public_power'
            )"#,
                stmt.server_name,
            ),
            // Installed power endpoint (v0.6.0 - standards compliant)
            format!(
                r#"create foreign table if not exists installed_power (
                data_year text,
                production_type text,
                capacity_gw numeric,
                country text
            )
            server {} options (
                object 'installed_power'
            )"#,
                stmt.server_name,
            ),
            // Public power forecast endpoint (v0.6.0 - standards compliant)
            format!(
                r#"create foreign table if not exists public_power_forecast (
                forecast_at timestamp with time zone,
                production_type text,
                forecast_mw numeric,
                country text
            )
            server {} options (
                object 'public_power_forecast'
            )"#,
                stmt.server_name,
            ),
        ];
        Ok(ret)
    }
}

bindings::export!(EnergyChartsFdw with_types_in bindings);
