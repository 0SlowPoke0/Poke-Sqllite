use crate::{
    misc::get_table_name,
    parser::Database,
    sql_parse::{parse_select_statement, SQLParse},
};
use anyhow::{bail, Context, Result};
use pest::Parser;
use std::{fs::File, io::BufReader};

mod db;
mod helper;
mod index_parser;
mod misc;
mod parser;
mod schema_parser;
mod sql_parse;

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
            let table_name = get_table_name(p)?;
            db.count_rows(&table_name)?;
        }

        p if p.to_lowercase().starts_with("select") => match parse_select_statement(p) {
            Ok(select_query) => {
                db.print_columns_values2(select_query)?;
            }
            Err(e) => {
                println!("Parse failed {}", e);
            }
        },

        _ => bail!("Missing or invalid command passed: {}", command),
    }

    Ok(())
}
