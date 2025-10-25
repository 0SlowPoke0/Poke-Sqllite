use std::io::Read;

use anyhow::{Context, Result};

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
