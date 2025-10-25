use crate::parser::Database;
use anyhow::{bail, Context, Result};
use std::{fs::File, io::BufReader};

mod db;
mod misc;
mod parser;

fn main() -> Result<()> {
    // Parse arguments
    let args = std::env::args().collect::<Vec<_>>();
    match args.len() {
        0 | 1 => bail!("Missing <database path> and <command>"),
        2 => bail!("Missing <command>"),
        _ => {}
    }

    let file = File::open(&args[1])?;
    let reader = BufReader::new(file);
    let mut db = Database::open(reader)?;

    // Parse command and act accordingly
    let command = &args[2];
    match command.as_str() {
        ".dbinfo" => {
            db.print_db_info();
        }
        ".tables" => {
            db.print_table_names();
        }
        p if p.to_lowercase().starts_with("select count(*) from") => {
            let lowercase = p.to_lowercase();
            let table_name = lowercase
                .strip_prefix("select count(*) from")
                .context("Failed to strip prefix")?
                .trim();

            db.count_rows(table_name)?;
        }
        _ => bail!("Missing or invalid command passed: {}", command),
    }

    Ok(())
}
