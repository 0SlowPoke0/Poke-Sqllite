use std::io::Read;

use anyhow::{Context, Result};

pub fn read_varint<R: Read>(reader: &mut R) -> Result<u64> {
    let mut result: u64 = 0;
    let mut byte_buf = [0; 1];

    for i in 0..=8 {
        // Use a for loop for safety
        reader
            .read_exact(&mut byte_buf)
            .context("Failed to read varint byte")?;

        let byte = byte_buf[0] as u64;

        if i == 8 {
            // This is the 9th byte, just add it all (it has no stop bit)
            result = (result << 8) | byte;
            break;
        }

        // --- THIS IS THE FIX ---
        // 1. Shift the existing result *up* by 7 bits
        // 2. Add the 7 data bits from the new byte
        result = (result << 7) | (byte & 0x7F);
        // --- END FIX ---

        if (byte & 0x80) == 0 {
            // MSB is 0, this is the last byte
            break;
        }
    }
    Ok(result)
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

pub fn get_table_name(header: &str) -> Result<String> {
    let lowercase = header.to_lowercase();
    let table_name = lowercase
        .strip_prefix("select count(*) from")
        .context("Failed to strip prefix")?
        .trim();

    Ok(table_name.to_string())
}
