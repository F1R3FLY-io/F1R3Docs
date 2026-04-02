use crate::xlsx_parser::ParsedSheet;

/// Generate the rholang upload term that stores the entire sheet on-chain.
///
/// Produces a term like:
/// ```rholang
/// @{"f1r3sheet:upload"}!("mysheet", {meta}, {cells}, *ack) |
/// for (@result <- ack) { Nil }
/// ```
pub fn gen_upload(sheet_name: &str, sheet: &ParsedSheet) -> String {
    let meta = gen_meta_map(&sheet);
    let cells = gen_cells_map(&sheet);

    format!(
        r#"new ack in {{
  @{{"f1r3sheet:upload"}}!("{name}", {meta}, {cells}, *ack) |
  for (@result <- ack) {{ Nil }}
}}"#,
        name = escape_rho_string(sheet_name),
        meta = meta,
        cells = cells,
    )
}

/// Generate a cell query term.
pub fn gen_cell_query(sheet_name: &str, row: u32, col: u32) -> String {
    format!(
        r#"new ret in {{
  @{{"f1r3sheet:query:cell"}}!("{name}", {row}, {col}, *ret) |
  for (@result <- ret) {{ @{{"f1r3sheet:result"}}!(result) }}
}}"#,
        name = escape_rho_string(sheet_name),
        row = row,
        col = col,
    )
}

/// Generate a row query term.
pub fn gen_row_query(sheet_name: &str, row: u32) -> String {
    format!(
        r#"new ret in {{
  @{{"f1r3sheet:query:row"}}!("{name}", {row}, *ret) |
  for (@result <- ret) {{ @{{"f1r3sheet:result"}}!(result) }}
}}"#,
        name = escape_rho_string(sheet_name),
        row = row,
    )
}

/// Generate a column query term.
pub fn gen_col_query(sheet_name: &str, col: u32) -> String {
    format!(
        r#"new ret in {{
  @{{"f1r3sheet:query:col"}}!("{name}", {col}, *ret) |
  for (@result <- ret) {{ @{{"f1r3sheet:result"}}!(result) }}
}}"#,
        name = escape_rho_string(sheet_name),
        col = col,
    )
}

/// Generate a range query term.
pub fn gen_range_query(sheet_name: &str, row_from: u32, row_to: u32, col_from: u32, col_to: u32) -> String {
    format!(
        r#"new ret in {{
  @{{"f1r3sheet:query:range"}}!("{name}", {rf}, {rt}, {cf}, {ct}, *ret) |
  for (@result <- ret) {{ @{{"f1r3sheet:result"}}!(result) }}
}}"#,
        name = escape_rho_string(sheet_name),
        rf = row_from,
        rt = row_to,
        cf = col_from,
        ct = col_to,
    )
}

/// Generate a list-all-sheets query term.
pub fn gen_list_query() -> String {
    r#"new ret in {
  @{"f1r3sheet:registry:list"}!(*ret) |
  for (@result <- ret) { @{"f1r3sheet:result"}!(result) }
}"#
    .to_string()
}

/// Generate a metadata query term.
pub fn gen_meta_query(sheet_name: &str) -> String {
    format!(
        r#"new ret in {{
  @{{"f1r3sheet:query:meta"}}!("{name}", *ret) |
  for (@result <- ret) {{ @{{"f1r3sheet:result"}}!(result) }}
}}"#,
        name = escape_rho_string(sheet_name),
    )
}

// ─── Internal Helpers ───────────────────────────────────────────────────────

fn gen_meta_map(sheet: &ParsedSheet) -> String {
    let mut headers_entries: Vec<String> = Vec::new();
    for (col, name) in &sheet.meta.headers {
        headers_entries.push(format!(
            "{}: \"{}\"",
            col,
            escape_rho_string(name)
        ));
    }

    format!(
        r#"{{"rows": {rows}, "cols": {cols}, "worksheet": "{ws}", "headers": {{{headers}}}}}"#,
        rows = sheet.meta.row_count,
        cols = sheet.meta.col_count,
        ws = escape_rho_string(&sheet.meta.worksheet_name),
        headers = headers_entries.join(", "),
    )
}

fn gen_cells_map(sheet: &ParsedSheet) -> String {
    let mut row_entries: Vec<String> = Vec::new();

    for (row_idx, col_map) in &sheet.rows {
        let mut cell_entries: Vec<String> = Vec::new();
        for (col_idx, val) in col_map {
            cell_entries.push(format!("{}: {}", col_idx, val.to_rholang()));
        }
        row_entries.push(format!(
            "{}: {{{}}}",
            row_idx,
            cell_entries.join(", ")
        ));
    }

    format!("{{{}}}", row_entries.join(", "))
}

fn escape_rho_string(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}
