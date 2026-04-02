mod rholang_codegen;
mod shard_client;
mod xlsx_parser;

use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing_subscriber;

/// F1R3Sheet — Spreadsheet-on-Shard CLI
#[derive(Parser)]
#[command(name = "f1r3sheet", version, about)]
struct Cli {
    /// F1R3Node gRPC endpoint
    #[arg(long, default_value = "http://localhost:40401")]
    endpoint: String,

    /// Deployer public key (hex)
    #[arg(long, default_value = "")]
    deployer: String,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Upload an xlsx file to the shard
    Upload {
        /// Path to the .xlsx file
        file: String,
        /// Logical name for the sheet on-chain (defaults to filename stem)
        #[arg(short, long)]
        name: Option<String>,
        /// Which worksheet to upload (0-indexed, default 0)
        #[arg(short, long, default_value_t = 0)]
        worksheet: usize,
    },
    /// Query a single cell
    Cell {
        /// Sheet name on-chain
        sheet: String,
        /// Column letter (A, B, ..., Z, AA, ...)
        col: String,
        /// Row number (1-based, like in Excel)
        row: u32,
    },
    /// Query an entire row
    Row {
        /// Sheet name on-chain
        sheet: String,
        /// Row number (1-based)
        row: u32,
    },
    /// Query an entire column
    Col {
        /// Sheet name on-chain
        sheet: String,
        /// Column letter
        col: String,
    },
    /// Query a rectangular range (e.g. A1:C5)
    Range {
        /// Sheet name on-chain
        sheet: String,
        /// Range in Excel notation, e.g. "A1:C5"
        range: String,
    },
    /// List all sheets stored on the shard
    List,
    /// Get metadata for a sheet
    Meta {
        /// Sheet name on-chain
        sheet: String,
    },
    /// Emit the generated rholang to stdout instead of deploying
    DryRun {
        /// Path to the .xlsx file
        file: String,
        #[arg(short, long)]
        name: Option<String>,
        #[arg(short, long, default_value_t = 0)]
        worksheet: usize,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    match cli.command {
        // ── Upload ──────────────────────────────────────────────────────
        Commands::Upload {
            file,
            name,
            worksheet,
        } => {
            let sheet_name = name.unwrap_or_else(|| {
                std::path::Path::new(&file)
                    .file_stem()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            });
            let parsed = xlsx_parser::parse_xlsx(&file, worksheet)?;
            let rho = rholang_codegen::gen_upload(&sheet_name, &parsed);

            println!("⬆  Uploading '{}' ({} rows × {} cols) to shard...",
                     sheet_name, parsed.meta.row_count, parsed.meta.col_count);

            let mut client = shard_client::ShardClient::connect(&cli.endpoint).await?;
            let deploy_id = client.deploy(&rho, &cli.deployer).await?;
            let block_hash = client.propose().await?;

            println!("✓  Deploy: {}", deploy_id);
            println!("✓  Block:  {}", block_hash);
        }

        // ── Cell Query ──────────────────────────────────────────────────
        Commands::Cell { sheet, col, row } => {
            let col_idx = col_letter_to_index(&col);
            let row_idx = row - 1; // convert to 0-based
            let rho = rholang_codegen::gen_cell_query(&sheet, row_idx, col_idx);

            let mut client = shard_client::ShardClient::connect(&cli.endpoint).await?;
            let result = client.exploratory_deploy(&rho).await?;
            println!("{}", result);
        }

        // ── Row Query ───────────────────────────────────────────────────
        Commands::Row { sheet, row } => {
            let rho = rholang_codegen::gen_row_query(&sheet, row - 1);

            let mut client = shard_client::ShardClient::connect(&cli.endpoint).await?;
            let result = client.exploratory_deploy(&rho).await?;
            println!("{}", result);
        }

        // ── Column Query ────────────────────────────────────────────────
        Commands::Col { sheet, col } => {
            let col_idx = col_letter_to_index(&col);
            let rho = rholang_codegen::gen_col_query(&sheet, col_idx);

            let mut client = shard_client::ShardClient::connect(&cli.endpoint).await?;
            let result = client.exploratory_deploy(&rho).await?;
            println!("{}", result);
        }

        // ── Range Query ─────────────────────────────────────────────────
        Commands::Range { sheet, range } => {
            let (r1, c1, r2, c2) = parse_range(&range)?;
            let rho = rholang_codegen::gen_range_query(&sheet, r1, r2, c1, c2);

            let mut client = shard_client::ShardClient::connect(&cli.endpoint).await?;
            let result = client.exploratory_deploy(&rho).await?;
            println!("{}", result);
        }

        // ── List ────────────────────────────────────────────────────────
        Commands::List => {
            let rho = rholang_codegen::gen_list_query();
            let mut client = shard_client::ShardClient::connect(&cli.endpoint).await?;
            let result = client.exploratory_deploy(&rho).await?;
            println!("Stored sheets: {}", result);
        }

        // ── Meta ────────────────────────────────────────────────────────
        Commands::Meta { sheet } => {
            let rho = rholang_codegen::gen_meta_query(&sheet);
            let mut client = shard_client::ShardClient::connect(&cli.endpoint).await?;
            let result = client.exploratory_deploy(&rho).await?;
            println!("{}", result);
        }

        // ── Dry Run ─────────────────────────────────────────────────────
        Commands::DryRun {
            file,
            name,
            worksheet,
        } => {
            let sheet_name = name.unwrap_or_else(|| {
                std::path::Path::new(&file)
                    .file_stem()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            });
            let parsed = xlsx_parser::parse_xlsx(&file, worksheet)?;
            let rho = rholang_codegen::gen_upload(&sheet_name, &parsed);
            println!("{}", rho);
        }
    }

    Ok(())
}

/// Convert column letter(s) to 0-based index: A→0, B→1, ..., Z→25, AA→26, ...
fn col_letter_to_index(letters: &str) -> u32 {
    let mut idx: u32 = 0;
    for b in letters.to_uppercase().bytes() {
        idx = idx * 26 + (b - b'A') as u32 + 1;
    }
    idx - 1
}

/// Parse an Excel-style range like "A1:C5" into (row_from, col_from, row_to, col_to) 0-based.
fn parse_range(range: &str) -> Result<(u32, u32, u32, u32)> {
    let parts: Vec<&str> = range.split(':').collect();
    anyhow::ensure!(parts.len() == 2, "Range must be in the form A1:C5");

    fn split_cell(s: &str) -> Result<(u32, u32)> {
        let s = s.trim();
        let split_pos = s
            .find(|c: char| c.is_ascii_digit())
            .ok_or_else(|| anyhow::anyhow!("Invalid cell ref: {}", s))?;
        let col_str = &s[..split_pos];
        let row_str = &s[split_pos..];
        let col = {
            let mut idx: u32 = 0;
            for b in col_str.to_uppercase().bytes() {
                idx = idx * 26 + (b - b'A') as u32 + 1;
            }
            idx - 1
        };
        let row: u32 = row_str.parse::<u32>()? - 1;
        Ok((row, col))
    }

    let (r1, c1) = split_cell(parts[0])?;
    let (r2, c2) = split_cell(parts[1])?;
    Ok((r1, c1, r2, c2))
}
