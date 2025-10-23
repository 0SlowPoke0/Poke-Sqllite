use std::io::{Cursor, Read, Seek};

use anyhow::{Context, Result};

use crate::db::{BTreePageHeader, FileHeader};

pub fn print_db_info<R: Read>(file: &mut R) -> Result<()> {
    let file_header = FileHeader::from_reader(file)?;
    let page_size = file_header.page_size;

    // The cursor is already at byte 100, where Page 1's header begins.
    let page1_header = BTreePageHeader::from_reader(file)?;
    let number_of_tables = page1_header.number_of_cells;

    println!("database page size: {}", page_size);
    println!("number of tables: {}", number_of_tables);

    Ok(())
}

pub fn print_table_names<R: Read + Seek>(file: &mut R) -> Result<()> {
    file.seek(std::io::SeekFrom::Start(100))
        .context("Failed to set Cursor")?;

    let page1_header = BTreePageHeader::from_reader(file)?;
    let cells = page1_header.number_of_cells as usize;

    // The cursor is already at end of PageHeader end
    let mut cell_array_buffer = vec![0; cells * 2];
    file.read_exact(&mut cell_array_buffer)
        .context("Failed to read cell pointer array")?;

    for i in 0..cells {
        // Multiply the cell index `i` by 2 to get the byte index
        let start = i * 2;

        let offset_bytes = [cell_array_buffer[start], cell_array_buffer[start + 1]];

        let offset = u16::from_be_bytes(offset_bytes);
        read_cell_record(offset, file)?;
    }
    Ok(())
}

pub fn read_cell_record<R: Read + Seek>(offset: u16, reader: &mut R) -> Result<()> {
    reader.seek(std::io::SeekFrom::Start(offset as u64))?;

    let record_size = read_record_size(reader)? as usize;
    skip_rowid(reader)?;

    let mut record = vec![0; record_size];

    reader.read_exact(&mut record)?;

    // now we have complete by record_payload
    read_table_cell_record(&record)?;

    Ok(())
}

// represent each row of the schema table(docs:https://www.sqlite.org/schematab.html)
pub fn read_table_cell_record(record: &[u8]) -> Result<()> {
    // skip the header size varint

    let mut cursor = Cursor::new(record);
    skip_rowid(&mut cursor)?;

    let col_1_code = read_record_size(&mut cursor)?;
    let col_2_code = read_record_size(&mut cursor)?;
    let col_3_code = read_record_size(&mut cursor)?;
    let _ = read_record_size(&mut cursor)?;
    let _ = read_record_size(&mut cursor)?;

    let col1_data_size = get_data_size(col_1_code);
    let col2_data_size = get_data_size(col_2_code);

    cursor.seek_relative(col1_data_size as i64)?;
    cursor.seek_relative(col2_data_size as i64)?;

    let col_3_size = get_data_size(col_3_code);

    let mut table_name = vec![0; col_3_size as usize];

    cursor.read_exact(&mut table_name)?;

    let table_name = String::from_utf8_lossy(&table_name);

    // Filter out the internal sqlite tables
    if !table_name.starts_with("sqlite_") {
        print!("{} ", table_name);
    }
    Ok(())
}

pub fn read_record_size<R: Read>(reader: &mut R) -> Result<u64> {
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

pub fn skip_rowid<R: Read>(reader: &mut R) -> Result<()> {
    let mut buffer = [0; 1];

    loop {
        reader.read_exact(&mut buffer)?;

        if buffer[0] >> 7 == 0 {
            break;
        }
    }

    Ok(())
}

/// Calculates the actual data size in bytes from a serial type code.
fn get_data_size(code: u64) -> u64 {
    match code {
        0 => 0,       // NULL
        1 => 1,       // 1-byte int
        2 => 2,       // 2-byte int
        3 => 3,       // 3-byte int
        4 => 4,       // 4-byte int
        5 => 6,       // 6-byte int
        6 => 8,       // 8-byte int
        7 => 8,       // 8-byte float
        8 | 9 => 0,   // 0 and 1 (constants)
        10 | 11 => 0, // Reserved
        12 => 0,      // 0-byte BLOB
        // This is the rule for TEXT: (code - 13) / 2
        c if c >= 13 && c % 2 == 1 => (c - 13) / 2,
        // This is the rule for BLOB: (code - 12) / 2
        c if c >= 12 && c % 2 == 0 => (c - 12) / 2,
        _ => 0, // Should not happen
    }
}
