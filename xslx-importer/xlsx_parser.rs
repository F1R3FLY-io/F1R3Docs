use anyhow::{Context, Result};
use calamine::{open_workbook, Data, Reader, Xlsx};
use serde::Serialize;
use std::collections::BTreeMap;

/// A fully-parsed worksheet ready for rholang code generation.
#[derive(Debug, Serialize)]
pub struct ParsedSheet {
    pub meta: SheetMeta,
    /// Rows keyed by 0-based row index, each row is a map of col_index → CellValue.
    pub rows: BTreeMap<u32, BTreeMap<u32, CellValue>>,
}

#[derive(Debug, Serialize)]
pub struct SheetMeta {
    pub row_count: u32,
    pub col_count: u32,
    /// Column headers extracted from the first row (if present).
    pub headers: BTreeMap<u32, String>,
    /// Original worksheet name from the xlsx file.
    pub worksheet_name: String,
}

/// A cell value normalized for rholang representation.
#[derive(Debug, Clone, Serialize)]
pub enum CellValue {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
}

impl CellValue {
    /// Render as a rholang literal.
    pub fn to_rholang(&self) -> String {
        match self {
            CellValue::Nil => "Nil".to_string(),
            CellValue::Bool(b) => if *b { "true" } else { "false" }.to_string(),
            CellValue::Int(i) => i.to_string(),
            CellValue::Float(f) => {
                // Rholang doesn't have native floats — encode as string with marker
                format!("\"__f:{}\"", f)
            }
            CellValue::String(s) => {
                // Escape embedded quotes and backslashes for rholang string literals
                let escaped = s
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"")
                    .replace('\n', "\\n")
                    .replace('\r', "\\r")
                    .replace('\t', "\\t");
                format!("\"{}\"", escaped)
            }
        }
    }
}

/// Parse an xlsx file, extracting the specified worksheet (0-indexed).
pub fn parse_xlsx(path: &str, worksheet_idx: usize) -> Result<ParsedSheet> {
    let mut workbook: Xlsx<_> =
        open_workbook(path).with_context(|| format!("Failed to open '{}'", path))?;

    let sheet_names = workbook.sheet_names().to_vec();
    let ws_name = sheet_names
        .get(worksheet_idx)
        .with_context(|| {
            format!(
                "Worksheet index {} out of range (file has {} sheets)",
                worksheet_idx,
                sheet_names.len()
            )
        })?
        .clone();

    let range = workbook
        .worksheet_range(&ws_name)
        .with_context(|| format!("Failed to read worksheet '{}'", ws_name))?;

    let (row_count, col_count) = range.get_size();
    let mut rows: BTreeMap<u32, BTreeMap<u32, CellValue>> = BTreeMap::new();
    let mut headers: BTreeMap<u32, String> = BTreeMap::new();
    let mut max_col: u32 = 0;

    for (row_idx, row) in range.rows().enumerate() {
        let mut row_map: BTreeMap<u32, CellValue> = BTreeMap::new();
        for (col_idx, cell) in row.iter().enumerate() {
            let val = convert_cell(cell);
            // Extract headers from the first row
            if row_idx == 0 {
                if let CellValue::String(ref s) = val {
                    headers.insert(col_idx as u32, s.clone());
                }
            }
            if !matches!(val, CellValue::Nil) {
                row_map.insert(col_idx as u32, val);
            }
            if col_idx as u32 > max_col {
                max_col = col_idx as u32;
            }
        }
        if !row_map.is_empty() {
            rows.insert(row_idx as u32, row_map);
        }
    }

    Ok(ParsedSheet {
        meta: SheetMeta {
            row_count: row_count as u32,
            col_count: col_count as u32,
            headers,
            worksheet_name: ws_name,
        },
        rows,
    })
}

fn convert_cell(data: &Data) -> CellValue {
    match data {
        Data::Empty => CellValue::Nil,
        Data::String(s) if s.is_empty() => CellValue::Nil,
        Data::String(s) => CellValue::String(s.clone()),
        Data::Float(f) => {
            // If the float is actually an integer, store as Int
            if f.fract() == 0.0 && *f >= i64::MIN as f64 && *f <= i64::MAX as f64 {
                CellValue::Int(*f as i64)
            } else {
                CellValue::Float(*f)
            }
        }
        Data::Int(i) => CellValue::Int(*i),
        Data::Bool(b) => CellValue::Bool(*b),
        Data::Error(_) => CellValue::String("#ERROR".to_string()),
        Data::DateTime(dt) => CellValue::String(format!("{}", dt)),
        Data::DateTimeIso(s) => CellValue::String(s.clone()),
        Data::DurationIso(s) => CellValue::String(s.clone()),
        _ => CellValue::Nil,
    }
}
