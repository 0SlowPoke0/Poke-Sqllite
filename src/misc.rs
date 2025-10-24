use std::io::{Read, Seek};

use anyhow::{bail, Context, Result};

use crate::db::{BTreePageHeader, Cell, CellPointerArray, ColumnValue, FileHeader};

pub fn print_db_info<R: Read>(file: &mut R) -> Result<()> {
    let page_size = get_page_size(file)?;
    let number_of_tables = get_number_of_tables(file)?;

    println!("database page size: {}", page_size);
    println!("number of tables: {}", number_of_tables);

    Ok(())
}

pub fn get_page_size<R: Read>(file: &mut R) -> Result<u16> {
    let file_header = FileHeader::from_reader(file)?;
    let page_size = file_header.page_size;

    Ok(page_size)
}

// Assumes cursor is already at byte 100, where Page 1's header begins.
pub fn get_number_of_tables<R: Read>(file: &mut R) -> Result<u16> {
    let page1_header = BTreePageHeader::from_reader(file)?;
    let number_of_tables = page1_header.number_of_cells;

    Ok(number_of_tables)
}

//  Read the count of rows from a table
pub fn count_rows<R: Read + Seek>(table_name: &str, reader: &mut R) -> Result<()> {
    // not started reading yet cursor at start

    // get page_size
    let page_size = get_page_size(reader)?;

    // read the first 100 bytes
    // read the page header to get the number of cells
    let page_header = BTreePageHeader::from_reader(reader)?;
    let cells = page_header.number_of_cells as usize;

    let cell_pointer_array = CellPointerArray::from_reader(reader, cells)?;

    // find the table matching with the given string and its cell record (get the root page of it)

    for offset in cell_pointer_array.offsets {
        let cell = Cell::from_reader(reader, offset)?;

        if let Some(ColumnValue::Text(object_type)) = cell.payload.columns.get(0) {
            if object_type != "table" {
                continue;
            }
        }

        if let Some(ColumnValue::Text(name)) = cell.payload.columns.get(2) {
            if name != table_name {
                continue;
            }
        }

        let Some(ColumnValue::Integer(root_page)) = cell.payload.columns.get(3) else {
            bail!("Failed to get root page")
        };

        reader.seek(std::io::SeekFrom::Start(
            page_size as u64 * (*root_page as u64 - 1),
        ))?;

        // let _ = get_page_size(reader)?;

        // the Sqliete speacial 100 bytes does not exist on this page directly read the page header
        // read the page header to get the number of cells
        let page_header = BTreePageHeader::from_reader(reader)?;
        let cells = page_header.number_of_cells as usize;

        println!("{}", cells);
    }

    Ok(())
}

pub fn print_table_names<R: Read + Seek>(file: &mut R) -> Result<()> {
    file.seek(std::io::SeekFrom::Start(100))
        .context("Failed to set Cursor")?;

    let page1_header = BTreePageHeader::from_reader(file)?;
    let cells = page1_header.number_of_cells as usize;

    let cell_pointer_array = CellPointerArray::from_reader(file, cells)?;

    for offset in cell_pointer_array.offsets {
        let cell_result = Cell::from_reader(file, offset);

        match cell_result {
            Ok(cell) => {
                // This is your old logic, which runs on success
                if let Some(ColumnValue::Text(table_name)) = cell.payload.columns.get(2) {
                    print!("{} ", table_name);
                }
            }
            Err(e) => {
                // This will print the error message to your terminal
                eprintln!("\nError parsing cell at offset {}: {:?}", offset, e);
                // We'll stop the loop on the first error
                break;
            }
        }
    }

    // println!();

    Ok(())
}

pub fn read_varint<R: Read>(reader: &mut R) -> Result<u64> {
    let mut record_size: u64 = 0;
    let mut byte_buf = [0; 1];
    let mut shift = 0;

    loop {
        reader
            .read_exact(&mut byte_buf)
            .context("Failed to read byte")?;

        let byte = byte_buf[0]; // Get the byte for easier use

        // 1. Isolate the 7 data bits (the fix)
        //    (byte & 0x7F) strips off the 'continue' bit
        let data_bits = (byte & 0x7F) as u64;

        // 2. Shift those 7 bits into the correct position and add to the result
        //    (e.g., bits << 0, then bits << 7, then bits << 14)
        record_size |= data_bits << shift;

        // 3. Check the stop bit (using your method)
        if (byte >> 7) == 0 {
            break; // We're done
        }

        // 4. If we didn't stop, prepare for the next 7 bits
        shift += 7;

        // 5. Safety check to prevent infinite loops on malformed data
        if shift > 63 {
            // This varint is larger than 9 bytes, which is invalid
            return Err(anyhow::anyhow!("Varint too large"));
        }
    }

    Ok(record_size)
}

pub fn skip_varint<R: Read>(reader: &mut R) -> Result<()> {
    let mut buffer = [0; 1];

    loop {
        reader.read_exact(&mut buffer)?;

        if buffer[0] >> 7 == 0 {
            break;
        }
    }

    Ok(())
}
