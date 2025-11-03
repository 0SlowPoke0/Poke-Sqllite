use std::io::{Read, Seek};

use anyhow::{bail, Context, Result};
use pest::Parser;
use pest_derive::Parser;

use crate::{
    db::{BTreePageHeader, Cell, CellType, ColumnValue, IndexInfo},
    index_parser::parse_sql_index_info,
    parser::{SchemaEntry, TableInfo},
};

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

pub fn parse_schema_cell<R: Read + Seek>(
    reader: &mut R,
    offset: u64,
    page_header: &BTreePageHeader,
) -> Result<SchemaEntry> {
    let cell = Cell::from_reader(reader, offset, page_header)?;

    match cell.cell_type {
        CellType::LeafCell(data) => {
            // Column 1 is 'type' (e.g., 'table', 'index')
            let Some(ColumnValue::Text(entry_type)) = data.payload.columns.get(1) else {
                return Ok(SchemaEntry::None);
            };

            match entry_type.as_str() {
                "table" => {
                    if let (
                        Some(ColumnValue::Text(name)),
                        Some(ColumnValue::Integer(root_page)),
                        Some(ColumnValue::Text(sql)),
                    ) = (
                        data.payload.columns.get(2),
                        data.payload.columns.get(4),
                        data.payload.columns.get(5),
                    ) {
                        let columns = parse_sql_column_names(sql)?;
                        let mut columns_with_id = vec!["id".to_string()];
                        columns_with_id.extend(columns);

                        let table_info = TableInfo {
                            table_name: name.clone(),
                            root_page: *root_page as u64,
                            columns: columns_with_id,
                        };
                        Ok(SchemaEntry::Table(table_info))
                    } else {
                        Ok(SchemaEntry::None)
                    }
                }
                "index" => {
                    if let (
                        Some(ColumnValue::Text(index_name)),
                        Some(ColumnValue::Text(table_name)),
                        Some(ColumnValue::Integer(root_page)),
                        Some(ColumnValue::Text(sql)),
                    ) = (
                        data.payload.columns.get(2),
                        data.payload.columns.get(3),
                        data.payload.columns.get(4),
                        data.payload.columns.get(5),
                    ) {
                        // Use our new parser!
                        let (_, _, indexed_column) = parse_sql_index_info(sql)?;
                        let index_info = IndexInfo {
                            index_name: index_name.clone(),
                            table_name: table_name.clone(),
                            root_page: *root_page as u64,
                            indexed_column: indexed_column.clone(),
                        };
                        Ok(SchemaEntry::Index(index_info))
                    } else {
                        Ok(SchemaEntry::None)
                    }
                }
                _ => Ok(SchemaEntry::None),
            }
        }
        _ => {
            bail!("Can't parse schema info from Interior cell")
        }
    }
}
