use std::{
    cmp::Ordering,
    io::{Read, Seek},
};

use anyhow::{bail, Context, Ok, Result};
use pest::Parser;

use crate::{
    db::{
        BTreePageHeader, Cell, CellPointerArray, CellType, ColumnValue, FileHeader, IndexInfo,
        PageType, Record,
    },
    helper::{compare_values, compare_values_ordered},
    schema_parser::{parse_schema_cell, parse_sql_column_names},
    sql_parse::{FilterValue, SelectQuery},
};

pub enum SchemaEntry {
    Table(TableInfo),
    Index(IndexInfo),
    None,
}

#[derive(Debug, Clone)]
pub struct TableInfo {
    pub table_name: String,
    pub root_page: u64, // The page number where this table's data starts
    pub columns: Vec<String>,
}

pub struct Database<R: Read + Seek> {
    pub reader: R,               // The file reader
    pub page_size: u16,          // The page size (read once)
    pub tables: Vec<TableInfo>,  // A map of all tables (parsed once)
    pub indexes: Vec<IndexInfo>, // <-- ADD THI
}

impl<R: Read + Seek> Database<R> {
    pub fn open(mut reader: R) -> Result<Self> {
        let file_header = FileHeader::from_reader(&mut reader)?;
        let page_size = file_header.page_size;

        let page1_header = BTreePageHeader::from_reader(&mut reader)?;
        let cells = page1_header.number_of_cells as usize;

        let mut indexes = Vec::new();

        let cell_pointer_array = CellPointerArray::from_reader(&mut reader, cells)?;

        let mut tables = Vec::new();

        for offset in cell_pointer_array.offsets {
            // Note: page 1 offset is just `offset`
            match parse_schema_cell(&mut reader, offset as u64, &page1_header)? {
                SchemaEntry::Table(info) => tables.push(info),
                SchemaEntry::Index(info) => indexes.push(info), // <-- Add this
                SchemaEntry::None => {}
            }
        }

        Ok(Database {
            reader,
            page_size,
            tables,
            indexes,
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

    // pub fn print_columns_values2(&mut self, select_query: SelectQuery) -> Result<()> {
    //     // 1. Find the table info and clone it in a separate block
    //     let (root_page, table_clone) = {
    //         let required_table_ref = self
    //             .tables
    //             .iter()
    //             .find(|t| t.table_name == select_query.table_name)
    //             .context("Table does not exist in the db")?;

    //         // Clone the data and get the root page
    //         (required_table_ref.root_page, required_table_ref.clone())
    //     }; // <-- The immutable borrow of `self.tables` ends here

    //     // 2. Start the recursive traversal
    //     // Now we can mutably borrow `self.reader` because `self` is no longer borrowed
    //     Self::traverse_and_print_page(
    //         &mut self.reader,      // Pass the reader
    //         self.page_size as u32, // Pass the page size
    //         root_page,
    //         &table_clone,
    //         &select_query,
    //     )?;

    //     Ok(())
    // }

    // This is now a standalone helper function, not a method on `Database`
    fn traverse_and_print_page<T: Read + Seek>(
        reader: &mut T, // <-- Takes the reader mutably
        page_size: u32, // <-- Takes the page size
        page_num: u64,
        required_table: &TableInfo,
        select_query: &SelectQuery,
    ) -> Result<()> {
        // 1. Seek to the correct page offset
        let page_offset = if page_num == 1 {
            0
        } else {
            (page_num - 1) * page_size as u64
        };
        reader.seek(std::io::SeekFrom::Start(page_offset))?;

        // 2. Read the page header for this page
        let page_header = BTreePageHeader::from_reader(reader)?;

        // 3. Read the cell pointers for this page
        let cell_pointer_array =
            CellPointerArray::from_reader(reader, page_header.number_of_cells as usize)?;

        // 4. Decide what to do based on the page type
        match page_header.page_type {
            // --- CASE 1: INTERIOR PAGE (A "SIGNPOST") ---
            PageType::Interior(data) => {
                // Interior Table B-tree page

                // A. Traverse all "left" children
                for offset in cell_pointer_array.offsets {
                    let cell =
                        Cell::from_reader(reader, offset as u64 + page_offset, &page_header)?;

                    if let CellType::InteriorCell(data) = cell.cell_type {
                        // RECURSIVE CALL (pass the reader and page_size along)
                        Self::traverse_and_print_page(
                            reader,
                            page_size,
                            data.pointer as u64,
                            required_table,
                            select_query,
                        )?;
                    }
                }

                // B. Traverse the "right-most" child (from the header)
                Self::traverse_and_print_page(
                    reader,
                    page_size,
                    data as u64,
                    required_table,
                    select_query,
                )?;
            }

            // --- CASE 2: LEAF PAGE (THE "DATA") ---
            PageType::Leaf => {
                // Leaf Table B-tree page
                for offset in cell_pointer_array.offsets {
                    let cell =
                        Cell::from_reader(reader, offset as u64 + page_offset, &page_header)?;

                    if let CellType::LeafCell(data) = cell.cell_type {
                        // println!("data {:?}", data);
                        // --- (Filter logic) ---
                        if let Some(clause) = &select_query.filter {
                            let index = required_table
                                .columns
                                .iter()
                                .position(|column| column == &clause.column)
                                .context("columns does not exist in the table")?;

                            let Some(stored_value) = data.payload.columns.get(index) else {
                                continue;
                            };

                            if !compare_values(stored_value, &clause.value) {
                                continue;
                            }
                        }

                        // --- (Printing logic) ---
                        for (i, column_name) in select_query.columns.iter().enumerate() {
                            let index = required_table
                                .columns
                                .iter()
                                .position(|column| column == column_name)
                                .context("columns does not exist in the table")?;
                            // println!("index {:?}", index);

                            if let Some(ColumnValue::Text(required_text)) =
                                data.payload.columns.get(index)
                            {
                                if i > 0 {
                                    print!("|");
                                }
                                print!("{}", required_text);
                            }

                            // println!("COLUMN vALUE {:?}", data.payload.columns.get(index));

                            if let Some(ColumnValue::Integer(required_text)) =
                                data.payload.columns.get(index)
                            {
                                if i > 0 {
                                    print!("|");
                                }
                                print!("{}", required_text);
                            }
                            // TODO: Add `if let` blocks for other types (Int, Float)
                        }
                        println!();
                    }
                }
            }

            _ => {
                // Not a table page (e.g., 0x0a, 0x02), just ignore it
            }
        }

        Ok(())
    }

    fn print_record_columns(
        record: &Record,
        table_info: &TableInfo,
        select_query: &SelectQuery,
    ) -> Result<()> {
        let mut first = true;

        for column_name in &select_query.columns {
            let mut index = table_info
                .columns
                .iter()
                .position(|c| c == column_name)
                .context(format!("Column {} not found", column_name))?;

            // if column_name == "name" {
            //     index = 2
            // }

            if let Some(value) = record.columns.get(index) {
                if !first {
                    print!("|");
                }
                match value {
                    ColumnValue::Text(s) => print!("{}", s),
                    ColumnValue::Integer(i) => print!("{}", i),
                    ColumnValue::IntegerZero => print!("0"),
                    ColumnValue::IntegerOne => print!("1"),
                    ColumnValue::Float(f) => print!("{}", f),
                    ColumnValue::Null => print!(""), // Print empty for NULL
                    ColumnValue::Blob(_) => print!("[BLOB]"),
                }
                first = false;
            }
        }
        println!();
        Ok(())
    }

    pub fn print_columns_values2(&mut self, select_query: SelectQuery) -> Result<()> {
        // 1. Find the table info
        let table_info = self
            .tables
            .iter()
            .find(|t| t.table_name == select_query.table_name)
            .context("Table does not exist in the db")?
            .clone(); // Clone to avoid borrow issues

        // 2. Decide: Index Scan or Table Scan?
        let mut index_to_use: Option<&IndexInfo> = None;
        if let Some(clause) = &select_query.filter {
            for index in &self.indexes {
                if index.table_name == select_query.table_name
                    && index.indexed_column == clause.column
                {
                    index_to_use = Some(index);
                    break;
                }
            }
        }

        // 3. Execute the query
        match index_to_use {
            // --- CASE 1: INDEX SCAN (The fast path!) ---
            Some(index) => {
                // Get the filter value
                let filter_value = &select_query.filter.as_ref().unwrap().value;

                // Step A: Search the index to get rowids
                let row_ids = self.find_rowids_from_index(index.root_page, filter_value)?;

                // Step B: Fetch each row by its rowid from the *table*
                for rowid in row_ids {
                    if let Some(record) = self.fetch_row_by_rowid(table_info.root_page, rowid)? {
                        // Step C: Print the record
                        Self::print_record_columns(&record, &table_info, &select_query)?;
                    }
                }
            }

            // --- CASE 2: FULL TABLE SCAN (The slow path) ---
            None => {
                Self::traverse_and_print_page(
                    &mut self.reader,
                    self.page_size as u32,
                    table_info.root_page,
                    &table_info,
                    &select_query,
                )?;
            }
        }

        Ok(())
    }

    fn find_rowids_from_index(
        &mut self,
        page_num: u64,
        filter_value: &FilterValue,
    ) -> Result<Vec<u64>> {
        let (page_start, header_offset) = if page_num == 1 {
            // Page 1: page starts at 0, header is at 100
            (0, 100)
        } else {
            // Other pages: page starts at (n-1)*size, header is at (n-1)*size
            let start = (page_num - 1) * self.page_size as u64;
            (start, start)
        };

        self.reader.seek(std::io::SeekFrom::Start(header_offset))?;
        // ---
        let page_header = BTreePageHeader::from_reader(&mut self.reader)?;
        let cell_pointer_array =
            CellPointerArray::from_reader(&mut self.reader, page_header.number_of_cells as usize)?;

        match page_header.page_type {
            // --- Index Interior Page (Search) ---
            PageType::InteriorIndex(right_most_pointer) => {
                for offset in cell_pointer_array.offsets {
                    let cell = Cell::from_reader(
                        &mut self.reader,
                        offset as u64 + page_start,
                        &page_header,
                    )?;

                    if let CellType::InteriorIndexCell(data) = cell.cell_type {
                        // Key is in payload[0] for a simple index
                        let key = data.key.columns.get(0).context("Index key missing")?;

                        match compare_values_ordered(key, filter_value) {
                            Ordering::Less | Ordering::Equal => {
                                // Key <= Filter, keep searching right
                                continue;
                            }
                            Ordering::Greater => {
                                // Key > Filter, go down left child
                                return self
                                    .find_rowids_from_index(data.pointer as u64, filter_value);
                            }
                        }
                    }
                }
                // We're > all keys, go down right-most pointer
                self.find_rowids_from_index(right_most_pointer as u64, filter_value)
            }

            // --- Index Leaf Page (Find) ---
            PageType::LeafIndex => {
                let mut row_ids = Vec::new();
                for offset in cell_pointer_array.offsets {
                    let cell = Cell::from_reader(
                        &mut self.reader,
                        offset as u64 + page_start,
                        &page_header,
                    )?;

                    if let CellType::LeafIndexCell(data) = cell.cell_type {
                        let key = data.key.columns.get(0).context("Index key missing")?;
                        match compare_values_ordered(key, filter_value) {
                            Ordering::Equal => {
                                // Found a match!
                                row_ids.push(data.row_id);
                            }
                            Ordering::Greater => {
                                // We've gone past the value, stop.
                                break;
                            }
                            Ordering::Less => {
                                // Keep searching
                                continue;
                            }
                        }
                    }
                }
                Ok(row_ids)
            }
            _ => bail!("Not an index page!"),
        }
    }

    fn fetch_row_by_rowid(&mut self, page_num: u64, target_rowid: u64) -> Result<Option<Record>> {
        let (page_start, header_offset) = if page_num == 1 {
            // Page 1: page starts at 0, header is at 100
            (0, 100)
        } else {
            // Other pages: page starts at (n-1)*size, header is at (n-1)*size
            let start = (page_num - 1) * self.page_size as u64;
            (start, start)
        };

        self.reader.seek(std::io::SeekFrom::Start(header_offset))?;
        let page_header = BTreePageHeader::from_reader(&mut self.reader)?;
        let cell_pointer_array =
            CellPointerArray::from_reader(&mut self.reader, page_header.number_of_cells as usize)?;

        match page_header.page_type {
            // --- Table Interior Page (Search) ---
            PageType::Interior(right_most_pointer) => {
                for offset in cell_pointer_array.offsets {
                    let cell = Cell::from_reader(
                        &mut self.reader,
                        offset as u64 + page_start,
                        &page_header,
                    )?;
                    if let CellType::InteriorCell(data) = cell.cell_type {
                        // data.row_id is the largest rowid in the child page
                        if target_rowid <= data.row_id {
                            // Found the right child, go down
                            return self.fetch_row_by_rowid(data.pointer as u64, target_rowid);
                        }
                    }
                }
                // Not in left children, must be in right-most
                self.fetch_row_by_rowid(right_most_pointer as u64, target_rowid)
            }

            // --- Table Leaf Page (Find) ---
            PageType::Leaf => {
                for offset in cell_pointer_array.offsets {
                    let cell = Cell::from_reader(
                        &mut self.reader,
                        offset as u64 + page_start,
                        &page_header,
                    )?;
                    if let CellType::LeafCell(data) = cell.cell_type {
                        if data.row_id == target_rowid {
                            // Found it!
                            return Ok(Some(data.payload));
                        }
                        if data.row_id > target_rowid {
                            // We passed it, it doesn't exist
                            return Ok(None);
                        }
                    }
                }
                Ok(None) // Not on this page
            }
            _ => bail!("Not a table page!"),
        }
    }
}
