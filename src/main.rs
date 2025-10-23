use crate::misc::{print_db_info, print_table_names};
use anyhow::{bail, Result};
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
            let _ = print_db_info(&mut reader);
        }
        ".tables" => {
            let file = File::open(&args[1])?;
            let mut reader = BufReader::new(file);
            let _ = print_table_names(&mut reader);
        }
        _ => bail!("Missing or invalid command passed: {}", command),
    }

    Ok(())
}
