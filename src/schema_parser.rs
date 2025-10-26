use anyhow::{Context, Result};
use pest::Parser;
use pest_derive::Parser;

#[derive(Parser)]
#[grammar = "schema_parser.pest"]
pub struct Schema_parser;

pub fn parse_sql_column_names(sql: &str) -> Result<Vec<String>> {
    let mut column_list = Vec::new();

    let mut pairs = Schema_parser::parse(Rule::CreateTable, sql)
        .context("Failed to parse SQL create schema text")?;

    let create_table = pairs.next().context("Failed to get starting pairs")?;

    // Walk the tree to find the ColumnList
    for pair in create_table.into_inner() {
        if pair.as_rule() == Rule::ColumnList {
            // We found the list! Now get the columns inside it.
            for col_def in pair.into_inner() {
                if col_def.as_rule() == Rule::ColumnDef {
                    // Get the Identifier from inside the ColumnDef
                    let col_name_pair = col_def
                        .into_inner()
                        .next()
                        .context("ColumnDef had no Identifier")?;

                    // Add the name string to our list!
                    column_list.push(col_name_pair.as_str().to_string());
                }
            }
            // Once we've processed the column list, we can stop.
            break;
        }
    }
    Ok(column_list)
}
