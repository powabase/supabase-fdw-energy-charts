# Supabase Wrappers v2 API - Reference Guide

**Version:** v2 (Supabase Wrappers 0.5.3+)
**Project:** Energy Charts WASM FDW
**Last Updated:** October 23, 2025

This document provides a comprehensive reference for implementing WASM Foreign Data Wrappers using the Supabase Wrappers v2 API. These patterns are based on investigation of official Supabase examples (clerk_fdw, calendly_fdw, orb_fdw, slack_fdw) and our implementation of the Energy Charts FDW.

---

## Import Structure

```rust
use bindings::{
    exports::supabase::wrappers::routines::Guest,
    supabase::wrappers::{
        http,    // Top-level module, not nested!
        stats,   // Top-level module
        utils,   // Top-level module
        types::{
            Cell, Column, Context, FdwError, FdwResult,
            ImportForeignSchemaStmt, OptionsType, Row, TypeOid, Value,
        },
    },
};
```

**Key Points:**
- `http`, `stats`, `utils` are **top-level modules** under `supabase::wrappers`
- Do NOT nest them under `types`
- This is different from older v1 API patterns

---

## WIT World Definition

**File:** `wit/world.wit`

```wit
package powabase:supabase-fdw-energy-charts@0.5.0;

world energy-charts-fdw {
    import supabase:wrappers/http@0.2.0;
    import supabase:wrappers/stats@0.2.0;
    import supabase:wrappers/utils@0.2.0;
    export supabase:wrappers/routines@0.2.0;
}
```

**Key Points:**
- Filename is **always** `world.wit` (standard WIT convention)
- Must explicitly import `http`, `stats`, `utils` modules
- Package name format: `<org>:<project>@<version>`
- Package name makes it unique (not the filename)
- Version in package can differ from Supabase Wrappers version

---

## Options API Pattern

### Server-Level Options

```rust
fn init(ctx: &Context) -> FdwResult {
    // Get server-level options
    let opts = ctx.get_options(&OptionsType::Server);

    // Three methods available:
    let url = opts.require_or("api_url", "https://default-url.com");  // With default
    let key = opts.require("api_key")?;                               // Required
    let optional = opts.get("optional_param");                         // Optional

    Ok(())
}
```

### Table-Level Options

```rust
fn begin_scan(ctx: &Context) -> FdwResult {
    // Get table-level options
    let opts = ctx.get_options(&OptionsType::Table);
    let object = opts.require("object")?;

    Ok(())
}
```

**Method Reference:**
- `require_or(key, default)` - Get option with fallback default
- `require(key)?` - Get option, return error if missing
- `get(key)` - Get option, returns `Option<String>`

---

## WHERE Clause (Quals) Handling

### Extract String Value

```rust
fn begin_scan(ctx: &Context) -> FdwResult {
    let quals = ctx.get_quals();

    // Extract string value from quals
    let country = quals
        .iter()
        .find(|q| q.field() == "country" && q.operator() == "=")
        .and_then(|q| match q.value() {
            Value::Cell(Cell::String(s)) => Some(s),
            _ => None,
        })
        .unwrap_or_else(|| "de".to_string());

    Ok(())
}
```

### Extract Multiple Values (IN Clause)

```rust
// Extract values from IN clause
let production_types: Vec<String> = quals
    .iter()
    .find(|q| q.field() == "production_type")
    .and_then(|q| match q.value() {
        Value::Array(arr) => Some(
            arr.iter()
                .filter_map(|cell| match cell {
                    Cell::String(s) => Some(s.clone()),
                    _ => None,
                })
                .collect()
        ),
        Value::Cell(Cell::String(s)) => Some(vec![s.clone()]),
        _ => None,
    })
    .unwrap_or_else(|| vec!["Solar".to_string()]);
```

**Key Points:**
- Quals are accessed via **methods**, not properties: `field()`, `operator()`, `value()`
- `value()` returns `Value` enum with `Cell` or `Array` variants
- Always provide fallback defaults with `unwrap_or_else()`

**Common Operators:**
- `"="` - Equality
- `">"`, `"<"`, `">="`, `"<="` - Comparisons
- Check operator with `q.operator() == "="`

---

## HTTP Requests

### Basic GET Request

```rust
fn fetch_data(&mut self) -> FdwResult {
    let req = http::Request {
        method: http::Method::Get,
        url: format!("{}/endpoint?param=value", self.base_url),
        headers: self.headers.clone(),
        body: String::default(),
    };

    // Make request
    let resp = http::get(&req)?;

    // Check for errors
    http::error_for_status(&resp)
        .map_err(|err| format!("{}: {}", err, resp.body))?;

    // Track stats
    stats::inc_stats(FDW_NAME, stats::Metric::BytesIn, resp.body.len() as i64);

    Ok(())
}
```

### POST Request with Body

```rust
let req = http::Request {
    method: http::Method::Post,
    url: format!("{}/endpoint", self.base_url),
    headers: vec![
        ("Content-Type".to_string(), "application/json".to_string()),
    ],
    body: serde_json::to_string(&json_payload)?,
};

let resp = http::post(&req)?;
```

**Available Methods:**
- `http::get(&req)` - GET request
- `http::post(&req)` - POST request
- `http::error_for_status(&resp)` - Check HTTP status code

**Stats Tracking:**
- `stats::inc_stats(fdw_name, metric, value)` - Increment counter
- Available metrics: `BytesIn`, `BytesOut`, `RowsIn`, `RowsOut`

---

## Column Type Mapping

### Basic Type Mapping

```rust
fn src_to_cell(&self, src_row: &JsonValue, tgt_col: &Column) -> Result<Option<Cell>, FdwError> {
    let tgt_col_name = tgt_col.name();

    // Use .get() for safe access (prevents panic on missing keys)
    let src = match src_row.get(&tgt_col_name) {
        Some(val) => val,
        None => return Ok(None),  // Column not in source data
    };

    // Map based on PostgreSQL type
    let cell = match tgt_col.type_oid() {
        TypeOid::Bool => src.as_bool().map(Cell::Bool),
        TypeOid::I32 => src.as_i64().map(|v| Cell::I32(v as i32)),
        TypeOid::I64 => src.as_i64().map(Cell::I64),
        TypeOid::F64 => src.as_f64().map(Cell::F64),
        TypeOid::Numeric => src.as_f64().map(Cell::Numeric),
        TypeOid::String => src.as_str().map(|v| Cell::String(v.to_owned())),
        TypeOid::Json => Some(Cell::Json(src.to_string())),
        _ => return Err(format!("type {:?} not supported", tgt_col.type_oid())),
    };

    Ok(cell)
}
```

**Available TypeOid Variants:**
- `TypeOid::Bool` - PostgreSQL BOOLEAN
- `TypeOid::I32` - PostgreSQL INTEGER
- `TypeOid::I64` - PostgreSQL BIGINT
- `TypeOid::F64` - PostgreSQL DOUBLE PRECISION
- `TypeOid::Numeric` - PostgreSQL NUMERIC
- `TypeOid::String` - PostgreSQL TEXT/VARCHAR
- `TypeOid::Json` - PostgreSQL JSON/JSONB
- `TypeOid::Timestamp` - PostgreSQL TIMESTAMP

**Critical Pattern:**
- Always use `.get()` instead of indexing (`[]`) for JSON access
- Using `[]` causes panic if key doesn't exist
- `.get()` returns `Option<&Value>`, handle gracefully

---

## Row Population

### Basic Row Iteration

```rust
fn iter_scan(ctx: &Context, row: &Row) -> Result<Option<u32>, FdwError> {
    let this = ctx.get_state::<Self>()?;

    // Check if we have more rows
    if this.current_index >= this.rows.len() {
        return Ok(None);  // Stop iteration
    }

    let src_row = &this.rows[this.current_index];

    // Iterate through all requested columns
    for tgt_col in ctx.get_columns() {
        let cell = this.src_to_cell(src_row, &tgt_col)?;
        row.push(cell.as_ref());  // Push Some(&Cell) or None
    }

    this.current_index += 1;

    Ok(Some(0))  // Continue iteration
}
```

**Return Values:**
- `Ok(Some(0))` - Continue iteration (more rows available)
- `Ok(None)` - Stop iteration (no more rows)
- `Err(...)` - Error occurred

**Row.push() Parameter:**
- Takes `Option<&Cell>` (reference!)
- Use `cell.as_ref()` to convert `Option<Cell>` → `Option<&Cell>`
- `None` becomes NULL in PostgreSQL

---

## State Management

### Define State Struct

```rust
#[derive(Default)]
struct EnergyChartsFdw {
    base_url: String,
    headers: Vec<(String, String)>,
    rows: Vec<serde_json::Value>,
    current_index: usize,
}
```

### Store State in Context

```rust
fn begin_scan(ctx: &Context) -> FdwResult {
    let mut fdw = Self::default();

    // Initialize state
    fdw.base_url = "https://api.energy-charts.info".to_string();
    fdw.fetch_data()?;

    // Store in context
    ctx.set_state(fdw);

    Ok(())
}
```

### Retrieve State from Context

```rust
fn iter_scan(ctx: &Context, row: &Row) -> Result<Option<u32>, FdwError> {
    let this = ctx.get_state::<Self>()?;

    // Use state
    let src_row = &this.rows[this.current_index];

    Ok(Some(0))
}
```

---

## Multi-Request Architecture (IN Clause)

### Pattern for Multiple API Calls

```rust
fn begin_scan(ctx: &Context) -> FdwResult {
    let mut fdw = Self::default();

    // Extract multiple values from IN clause
    let types = extract_production_types(&ctx.get_quals());

    let mut all_rows = Vec::new();

    // Make separate API call for each value
    for production_type in types {
        let url = format!("{}?type={}", fdw.base_url, production_type);
        let resp = http::get(&http::Request {
            method: http::Method::Get,
            url,
            headers: vec![],
            body: String::default(),
        })?;

        // Parse response and add production_type to each row
        let mut rows: Vec<serde_json::Value> = serde_json::from_str(&resp.body)?;
        for row in &mut rows {
            row["production_type"] = serde_json::Value::String(production_type.clone());
        }

        all_rows.extend(rows);
    }

    fdw.rows = all_rows;
    ctx.set_state(fdw);

    Ok(())
}
```

**Use Cases:**
- `WHERE production_type IN ('solar', 'wind')` → 2 API calls
- `WHERE country IN ('de', 'fr', 'nl')` → 3 API calls
- Results are merged before returning to PostgreSQL

---

## Error Handling Best Practices

### Map API Errors to FDW Errors

```rust
// Convert serde_json error to FdwError (String)
let data: MyStruct = serde_json::from_str(&resp.body)
    .map_err(|e| format!("JSON parse error: {}", e))?;

// Add context to HTTP errors
http::error_for_status(&resp)
    .map_err(|err| format!("API error: {} - Response: {}", err, resp.body))?;
```

### Handle Missing Data Gracefully

```rust
// Use .get() instead of [] to prevent panics
let value = match json_obj.get("field") {
    Some(v) => v,
    None => return Ok(None),  // Return NULL for this column
};
```

---

## Common Pitfalls & Solutions

### 1. Using [] Instead of .get()

❌ **Wrong:**
```rust
let src = src_row[&tgt_col_name];  // Panics if key doesn't exist
```

✅ **Correct:**
```rust
let src = match src_row.get(&tgt_col_name) {
    Some(val) => val,
    None => return Ok(None),
};
```

### 2. Wrong Target (wasip1 vs unknown)

❌ **Wrong:**
```bash
cargo component build --target wasm32-wasip1  # Adds WASI CLI imports
```

✅ **Correct:**
```bash
cargo component build --target wasm32-unknown-unknown  # Bare WASM
```

### 3. Nested Module Imports

❌ **Wrong:**
```rust
use supabase::wrappers::types::{http, stats, utils};  // Nested under types
```

✅ **Correct:**
```rust
use supabase::wrappers::{http, stats, utils};  // Top-level modules
```

---

## Testing & Validation

### Local Testing with HTTP Server

```bash
# Serve WASM via HTTP (required for Docker)
cd target/wasm32-unknown-unknown/release
python3 -m http.server 8000 &

# Use host.docker.internal in CREATE SERVER
fdw_package_url 'http://host.docker.internal:8000/energy_charts_fdw.wasm'
```

### Verify WASM Imports

```bash
# Check for WASI CLI imports (should be ZERO)
wasm-tools component wit target/wasm32-unknown-unknown/release/your_fdw.wasm | grep wasi:cli

# Expected output: (nothing - no matches)
# If you see wasi:cli imports, rebuild with wasm32-unknown-unknown target
```

### Query Testing Checklist

- [ ] Query returns expected number of rows
- [ ] All columns populated (no unexpected NULLs)
- [ ] WHERE clause parameters correctly pushed down
- [ ] Aggregations work (GROUP BY, COUNT, AVG)
- [ ] JOINs with other tables work
- [ ] Performance acceptable (< 2 seconds)

---

## Reference Links

- **Supabase Wrappers GitHub:** https://github.com/supabase/wrappers
- **WIT Specification:** https://component-model.bytecodealliance.org/design/wit.html
- **Official FDW Examples:** https://github.com/supabase/wrappers/tree/main/wrappers
- **Energy Charts FDW Source:** ../../../src/lib.rs

---

## Version History

- **v2 API (0.5.3+):** Current, uses top-level module imports
- **v1 API (0.4.x):** Deprecated, used nested imports under types

**Migration from v1 to v2:**
- Change: `types::http` → `http` (top-level)
- Change: `types::stats` → `stats` (top-level)
- Change: `types::utils` → `utils` (top-level)
- Update WIT imports to `@0.2.0` versions
