use crate::misc::{count_rows, print_db_info, print_table_names};
use anyhow::{bail, Context, Result};
use std::{fs::File, io::BufReader};

mod db;
mod misc;

fn main() -> Result<()> {
    // Parse arguments
    let args = std::env::args().collect::<Vec<_>>();
    match args.len() {
        0 | 1 => bail!("Missing <database path> and <command>"),
        2 => bail!("Missing <command>"),
        _ => {}
    }

    // Parse command and act accordingly
    let command = &args[2];
    match command.as_str() {
        ".dbinfo" => {
            let file = File::open(&args[1])?;
            let mut reader = BufReader::new(file);
            print_db_info(&mut reader)?;
        }
        ".tables" => {
            let file = File::open(&args[1])?;
            let mut reader = BufReader::new(file);
            print_table_names(&mut reader)?;
        }
        p if p.to_lowercase().starts_with("select count(*) from") => {
            let file = File::open(&args[1])?;
            let mut reader = BufReader::new(file);
            let lowercase = p.to_lowercase();
            let table_name = lowercase
                .strip_prefix("select count(*) from")
                .context("Failed to strip prefix")?
                .trim();

            count_rows(table_name, &mut reader)?;
        }
        _ => bail!("Missing or invalid command passed: {}", command),
    }

    Ok(())
}
