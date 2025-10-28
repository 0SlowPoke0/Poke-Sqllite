use std::io::{Read, Seek};

use anyhow::{Context, Ok, Result};
use pest::Parser;

use crate::{
    db::{BTreePageHeader, Cell, CellPointerArray, ColumnValue, FileHeader},
    helper::compare_values,
    schema_parser::{parse_sql_column_names, Rule, Schema_parser},
    sql_parse::SelectQuery,
};

#[derive(Debug)]
pub struct TableInfo {
    pub table_name: String,
    pub root_page: i64, // The page number where this table's data starts
    pub columns: Vec<String>,
}

pub struct Database<R: Read + Seek> {
    pub reader: R,              // The file reader
    pub page_size: u16,         // The page size (read once)
    pub tables: Vec<TableInfo>, // A map of all tables (parsed once)
}

impl<R: Read + Seek> Database<R> {
    pub fn open(mut reader: R) -> Result<Self> {
        let file_header = FileHeader::from_reader(&mut reader)?;
        let page_size = file_header.page_size;

        let page1_header = BTreePageHeader::from_reader(&mut reader)?;
        let cells = page1_header.number_of_cells as usize;

        let cell_pointer_array = CellPointerArray::from_reader(&mut reader, cells)?;

        let mut tables = Vec::new();

        for offset in cell_pointer_array.offsets {
            if let Some(table_info) = parse_table_info_from_cell(&mut reader, offset as u64)? {
                tables.push(table_info);
            }
        }

        Ok(Database {
            reader,
            page_size,
            tables,
        })
    }

    pub fn print_db_info(&self) {
        println!("database page size: {}", self.page_size);
        println!("number of tables: {}", self.tables.len());
    }

    pub fn print_table_names(&self) {
        for table_name in &self.tables {
            print!("{} ", table_name.table_name);
        }
    }

    pub fn count_rows(&mut self, table_name: &str) -> Result<()> {
        // 1. Find the table in HashMap
        let table_info = self
            .tables
            .iter()
            .find(|t| t.table_name == table_name)
            .context(format!("No such table: {}", table_name))?;

        // 2. Calculate the page's offset
        let offset = self.page_size as u64 * (table_info.root_page as u64 - 1);

        // 3. Seek to that page
        self.reader.seek(std::io::SeekFrom::Start(offset))?;

        // 4. Read that page's header
        let page_header = BTreePageHeader::from_reader(&mut self.reader)?;
        let cells = page_header.number_of_cells as usize;

        println!("{}", cells);

        Ok(())
    }

    pub fn print_columns_values(&mut self, select_query: SelectQuery) -> Result<()> {
        let required_table = self
            .tables
            .iter()
            .find(|t| t.table_name == select_query.table_name)
            .context("Table does not exist in the db")?;

        let page_offset = self.page_size as u64 * (required_table.root_page as u64 - 1);

        self.reader.seek(std::io::SeekFrom::Start(page_offset))?;

        let page_header = BTreePageHeader::from_reader(&mut self.reader)?;

        let cells = page_header.number_of_cells as usize;

        let cell_pointer_array = CellPointerArray::from_reader(&mut self.reader, cells)?;

        for offset in cell_pointer_array.offsets {
            let cell = Cell::from_reader(&mut self.reader, (offset as u64 + page_offset))?;

            // if where clause present check whether the table column satisfies the required given clause if not the go to next table and skip printing column data
            if let Some(clause) = &select_query.filter {
                let required_column = &clause.column;
                let required_value = &clause.value;

                let index = required_table
                    .columns
                    .iter()
                    .position(|column| column == required_column)
                    .context("columns does not exist in the table")?;

                let Some(stored_value) = cell.payload.columns.get(index) else {
                    continue;
                };

                if !compare_values(stored_value, required_value) {
                    continue;
                }
            }

            // if where clauses passes check the print the required columns data
            for (i, column_name) in select_query.columns.iter().enumerate() {
                let index = required_table
                    .columns
                    .iter()
                    .position(|column| column == column_name)
                    .context("columns does not exist in the table")?;

                if let Some(ColumnValue::Text(required_text)) = cell.payload.columns.get(index) {
                    if i > 0 {
                        print!("|");
                    }
                    print!("{}", required_text);
                }
            }

            println!("")
        }

        Ok(())
    }
}

fn parse_table_info_from_cell<R: Read + Seek>(
    reader: &mut R,
    offset: u64, // Assuming offset is u64
) -> Result<Option<TableInfo>> {
    let cell = Cell::from_reader(reader, offset)?;

    // This `if let` is much cleaner now.
    if let (
        Some(ColumnValue::Text(name)),
        Some(ColumnValue::Integer(root_page)),
        Some(ColumnValue::Text(sql)),
    ) = (
        cell.payload.columns.get(2),
        cell.payload.columns.get(3),
        cell.payload.columns.get(4),
    ) {
        // Call our other helper!
        let columns = parse_sql_column_names(sql)?;

        let table_info = TableInfo {
            table_name: name.clone(),
            root_page: *root_page,
            columns,
        };

        // It's a table, return Some(info)
        Ok(Some(table_info))
    } else {
        // Not a table (e.g., an index), return None
        Ok(None)
    }
}
