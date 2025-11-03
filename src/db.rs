use std::io::{Cursor, Read, Seek};

use anyhow::{bail, Context, Ok, Result};

use crate::misc::read_varint;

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
#[derive(Debug)]
pub struct BTreePageHeader {
    pub page_type: PageType,
    pub number_of_cells: u16,
}

#[derive(Debug)]
pub enum PageType {
    Leaf,
    LeafIndex,
    Interior(u32),
    InteriorIndex(u32),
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

                let page;
                if page_type == 0x0a {
                    page = PageType::LeafIndex
                } else {
                    page = PageType::Leaf
                }

                Ok(Self {
                    page_type: page,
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

                // Read the right most pointer
                let right_most_pointer = u32::from_be_bytes([buf[7], buf[8], buf[9], buf[10]]);

                let page;
                if page_type == 0x02 {
                    page = PageType::InteriorIndex(right_most_pointer)
                } else {
                    page = PageType::Interior(right_most_pointer)
                }

                Ok(Self {
                    page_type: page,
                    number_of_cells,
                })
            }
            _ => bail!("Unsupported page type: {}", page_type),
        }
    }
}

pub struct CellPointerArray {
    pub offsets: Vec<u16>,
}

impl CellPointerArray {
    /// Reads from a file stream to parse the Cell Pointer Array.
    /// Assumes the file cursor is at the start of the cell pointer array.
    pub fn from_reader<R: Read>(reader: &mut R, cells: usize) -> Result<Self> {
        let mut offsets = Vec::new();
        let mut cell_array_buffer = vec![0; 2 * cells];

        reader
            .read_exact(&mut cell_array_buffer)
            .context("Failed to read cell array pointer")?;

        for i in 0..cells {
            // Multiply the cell index `i` by 2 to get the byte index
            let start = i * 2;

            let offset_bytes = [cell_array_buffer[start], cell_array_buffer[start + 1]];

            let offset = u16::from_be_bytes(offset_bytes);
            offsets.push(offset);
        }

        Ok(CellPointerArray { offsets })
    }
}

#[derive(Debug)]
pub struct Cell {
    pub cell_type: CellType,
}

#[derive(Debug)]

pub enum CellType {
    InteriorCell(InteriorCellData),
    LeafCell(LeafCellData),
    InteriorIndexCell(InteriorIndexCellData), // <-- ADD
    LeafIndexCell(LeafIndexCellData),
}

#[derive(Debug)]
pub struct InteriorIndexCellData {
    pub pointer: u32,
    pub key: Record,
}

#[derive(Debug)]
pub struct LeafIndexCellData {
    pub row_id: u64, // This is the rowid of the entry in the main table
    pub key: Record, // This payload is the KEY
}

#[derive(Debug)]
pub struct LeafCellData {
    pub row_id: u64,
    pub payload: Record,
}

#[derive(Debug)]
pub struct InteriorCellData {
    pub row_id: u64,
    pub pointer: u32,
}

impl Cell {
    pub fn from_reader<R: Read + Seek>(
        reader: &mut R,
        offset: u64,
        page_header: &BTreePageHeader,
    ) -> Result<Self> {
        reader
            .seek(std::io::SeekFrom::Start(offset))
            .context(format!("Failed to seek to cell offset {}", offset))?;

        match page_header.page_type {
            PageType::Leaf => {
                // 2. Read cell headers (using your `read_record_size` helper,
                //    which should be renamed to `read_varint`)
                let payload_size = read_varint(reader)? as usize;
                let row_id = read_varint(reader)?; // (using your `skip_rowid` helper, renamed)

                // 3. Read the entire payload (record) into a buffer
                let mut payload_bytes = vec![0; payload_size];
                reader
                    .read_exact(&mut payload_bytes)
                    .context("Failed to read payload bytes")?;

                // 4. Parse that raw buffer into a structured Record
                let mut payload = Record::from_payload(&payload_bytes)?;
                payload
                    .columns
                    .insert(0, ColumnValue::Integer(row_id as i64));

                let cell = CellType::LeafCell(LeafCellData { row_id, payload });

                return Ok(Cell { cell_type: cell });
            }
            PageType::Interior(..) => {
                let mut payload_bytes = [0; 4];
                reader.read_exact(&mut payload_bytes)?;

                let pointer = u32::from_be_bytes(payload_bytes);
                let row_id = read_varint(reader)?; // (using your `skip_rowid` helper, renamed)

                let cell_type = CellType::InteriorCell(InteriorCellData {
                    row_id: row_id,
                    pointer,
                });
                return Ok(Cell { cell_type });
            }
            PageType::LeafIndex => {
                let payload_size = read_varint(reader)? as usize;

                let mut payload_bytes = vec![0; payload_size];
                reader.read_exact(&mut payload_bytes)?;
                let mut payload = Record::from_payload(&payload_bytes)?;

                let Some(ColumnValue::Integer(row_id_i64)) = payload.columns.pop() else {
                    bail!("Index leaf cell payload had no rowid");
                };

                let cell = CellType::LeafIndexCell(LeafIndexCellData {
                    row_id: row_id_i64 as u64,
                    key: payload, // `payload` is now just the key
                });

                // 4. We DO NOT read another varint here.
                Ok(Cell { cell_type: cell })
            }
            PageType::InteriorIndex(..) => {
                let mut payload_bytes = [0; 4];
                reader.read_exact(&mut payload_bytes)?;
                let pointer = u32::from_be_bytes(payload_bytes);

                let payload_size = read_varint(reader)? as usize;

                let mut payload_bytes = vec![0; payload_size];
                reader.read_exact(&mut payload_bytes)?;
                let mut payload = Record::from_payload(&payload_bytes)?;

                // 2. We don't need the rowid, but we must remove it
                //    so `payload` only contains the key.
                payload
                    .columns
                    .pop()
                    .context("Index interior cell had no rowid")?;

                let cell_type = CellType::InteriorIndexCell(InteriorIndexCellData {
                    pointer,
                    key: payload, // `payload` is now just the key
                });

                // 4. We DO NOT read another varint here.
                Ok(Cell { cell_type })
            }
        }
    }
}
#[derive(Debug)]
pub struct Record {
    pub columns: Vec<ColumnValue>,
}

impl Record {
    pub fn from_payload(payload: &[u8]) -> Result<Self> {
        // Use a Cursor to read from the in-memory `payload` vec
        let mut cursor = Cursor::new(payload);

        // 1. Read the total header size
        let header_size = read_varint(&mut cursor).context("Failed to read record header size")?;

        // 2. Find out how many bytes that varint took to read
        let varint_len = cursor.position(); // e.g., 1 byte, 2 bytes, etc.

        // 3. Calculate the size of *just* the type codes
        let type_codes_size = header_size - varint_len;

        // 4. Read that exact amount into a separate buffer
        let mut type_codes_buffer = vec![0; type_codes_size as usize];
        cursor
            .read_exact(&mut type_codes_buffer)
            .context("Failed to read type codes section")?;

        // The main `cursor` is now perfectly positioned at the start of the data body.

        // 5. Create a *new*, temporary cursor to read the type codes buffer
        let mut type_codes_cursor = Cursor::new(&type_codes_buffer[..]);
        let mut type_codes = Vec::new();

        // Loop until the type_codes_buffer is empty
        while type_codes_cursor.position() < type_codes_size {
            let code = read_varint(&mut type_codes_cursor)?;
            type_codes.push(code);
        }

        // The cursor is now at the start of the data body.

        // 3. Loop through the codes and parse the data for each one
        let mut columns = Vec::new();
        for (_, code) in type_codes.iter().enumerate() {
            let value = Self::parse_column(&mut cursor, *code)?;
            columns.push(value);
        }

        Ok(Record { columns })
    }

    fn parse_column<R: Read>(cursor: &mut R, code: u64) -> Result<ColumnValue> {
        match code {
            0 => Ok(ColumnValue::Null),
            1 => {
                let mut buf = [0; 1];
                cursor.read_exact(&mut buf)?;
                Ok(ColumnValue::Integer(i8::from_be_bytes(buf) as i64))
            }
            2 => {
                let mut buf = [0; 2];
                cursor.read_exact(&mut buf)?;
                Ok(ColumnValue::Integer(i16::from_be_bytes(buf) as i64))
            }
            3 => {
                let mut buf = [0; 3];
                cursor.read_exact(&mut buf)?;
                Ok(ColumnValue::Integer(
                    i32::from_be_bytes([0, buf[0], buf[1], buf[2]]) as i64,
                ))
            }
            4 => {
                let mut buf = [0; 4];
                cursor.read_exact(&mut buf)?;
                Ok(ColumnValue::Integer(i32::from_be_bytes(buf) as i64))
            }
            5 => {
                let mut buf = [0; 6];
                cursor.read_exact(&mut buf)?;
                Ok(ColumnValue::Integer(i64::from_be_bytes([
                    0, 0, buf[0], buf[1], buf[2], buf[3], buf[4], buf[5],
                ])))
            }
            6 => {
                let mut buf = [0; 8];
                cursor.read_exact(&mut buf)?;
                Ok(ColumnValue::Integer(i64::from_be_bytes(buf)))
            }
            7 => {
                let mut buf = [0; 8];
                cursor.read_exact(&mut buf)?;
                Ok(ColumnValue::Float(f64::from_be_bytes(buf)))
            }
            8 => Ok(ColumnValue::IntegerZero),
            9 => Ok(ColumnValue::IntegerOne),
            10 | 11 => Ok(ColumnValue::Null), // Reserved types

            // This is the rule for TEXT: (code - 13) / 2
            c if c >= 13 && c % 2 == 1 => {
                let size = ((c - 13) / 2) as usize;
                let mut buf = vec![0; size];
                cursor.read_exact(&mut buf)?;
                let text = String::from_utf8(buf).context("Invalid UTF-8 data")?;
                Ok(ColumnValue::Text(text))
            }
            // This is the rule for BLOB: (code - 12) / 2
            c if c >= 12 && c % 2 == 0 => {
                let size = ((c - 12) / 2) as usize;
                let mut buf = vec![0; size];
                cursor.read_exact(&mut buf)?;
                Ok(ColumnValue::Blob(buf))
            }
            _ => Err(anyhow::anyhow!("Unknown serial type code: {}", code)),
        }
    }
}
#[derive(Debug)] // So we can print it
pub enum ColumnValue {
    Null,
    Integer(i64),
    Float(f64),
    Text(String),
    Blob(Vec<u8>),
    // SQLite also has 0 and 1 as types
    IntegerZero,
    IntegerOne,
}

#[derive(Debug, Clone)]
pub struct IndexInfo {
    pub index_name: String,
    pub table_name: String,
    pub root_page: u64,
    pub indexed_column: String,
}
