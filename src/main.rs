use crate::{misc::get_table_name, parser::Database, sql_parse::SQLParse};
use anyhow::{bail, Context, Result};
use pest::Parser;
use std::{fs::File, io::BufReader};

mod db;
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

        p if p.to_lowercase().starts_with("select") => {
            let mut table_name = String::new();
            let mut column_list = Vec::new();
            match SQLParse::parse(sql_parse::Rule::SelectStatement, p) {
                Ok(mut pairs) => {
                    if let Some(select_statement) = pairs.next() {
                        for pair in select_statement.into_inner() {
                            match pair.as_rule() {
                                sql_parse::Rule::ColumnList => {
                                    for column_identifier in pair.into_inner() {
                                        if column_identifier.as_rule()
                                            == sql_parse::Rule::Identifier
                                        {
                                            column_list.push(column_identifier.as_str());
                                        }
                                    }
                                }
                                sql_parse::Rule::Identifier => {
                                    table_name = String::from(pair.as_str());
                                }
                                _ => {}
                            }
                        }
                    }
                }
                Err(e) => {
                    println!("Parse failed {}", e);
                }
            }

            db.print_columns_values(&table_name, column_list)?;
        }

        _ => bail!("Missing or invalid command passed: {}", command),
    }

    Ok(())
}
