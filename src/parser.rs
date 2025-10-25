use std::io::{Read, Seek};

use anyhow::{Context, Ok, Result};

use crate::db::{BTreePageHeader, Cell, CellPointerArray, ColumnValue, FileHeader};

pub struct TableInfo {
    pub table_name: String,
    pub root_page: i64, // The page number where this table's data starts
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
            let cell = Cell::from_reader(&mut reader, offset)?;

            if let (Some(ColumnValue::Text(name)), Some(ColumnValue::Integer(root_page))) =
                (cell.payload.columns.get(2), cell.payload.columns.get(3))
            {
                tables.push(TableInfo {
                    table_name: name.clone(),
                    root_page: *root_page,
                });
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

        println!("{}", page_header.number_of_cells);
        Ok(())
    }
}
