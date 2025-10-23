use std::io::Read;

use anyhow::{bail, Context, Result};

/// Represents the 100-byte file header
pub struct FileHeader {
    // Page size for all pages in the entire file
    pub page_size: u16,
}

impl FileHeader {
    /// Parses the 100-byte header buffer
    pub fn from_reader<R: Read>(reader: &mut R) -> Result<Self> {
        let mut header = [0; 100];
        reader
            .read_exact(&mut header)
            .context("Failed to read initial 100 bytes of header")?;

        let page_size = u16::from_be_bytes([header[16], header[17]]);
        Ok(FileHeader { page_size })
    }
}

/// Represents the 8 or 12-byte B-tree page header
pub struct BTreePageHeader {
    pub page_type: u8,
    pub number_of_cells: u16,
}

impl BTreePageHeader {
    /// Reads from a file stream to parse the B-tree page header.
    /// Assumes the file cursor is at the start of the page header.
    pub fn from_reader<R: Read>(reader: &mut R) -> Result<Self> {
        let mut type_buf = [0; 1];
        reader.read_exact(&mut type_buf)?;
        let page_type = type_buf[0];

        match page_type {
            // Leaf Pages (8 bytes total)
            0x0a | 0x0d => {
                // Read the remaining 7 bytes
                let mut buf = [0; 7];
                reader.read_exact(&mut buf)?;

                // Number of cells is at offset 3 (relative to start of header)
                // In our `buf` (which starts at offset 1), this is at index 2
                let number_of_cells = u16::from_be_bytes([buf[2], buf[3]]);

                Ok(Self {
                    page_type,
                    number_of_cells,
                })
            }
            // Interior Pages (12 bytes total)
            0x02 | 0x05 => {
                // Read the remaining 11 bytes
                let mut buf = [0; 11];
                reader.read_exact(&mut buf)?;

                // Number of cells is at offset 3, so index 2 in our `buf`
                let number_of_cells = u16::from_be_bytes([buf[2], buf[3]]);

                Ok(Self {
                    page_type,
                    number_of_cells,
                })
            }
            _ => bail!("Unsupported page type: {}", page_type),
        }
    }

    pub fn header_len(&self) -> Result<u8> {
        match self.page_type {
            // Leaf Pages (8 bytes total)
            0x0a | 0x0d => Ok(8),
            // Interior Pages (12 bytes total)
            0x02 | 0x05 => Ok(12),
            _ => bail!("Unsupported page type: {}", self.page_type),
        }
    }
}
