use anyhow::{bail, Result};
use std::fs::File;
use std::io::prelude::*;

use crate::misc::{read_number_of_cells, read_page_size};

mod misc;
fn main() -> Result<()> {
    // Parse arguments
    let args = std::env::args().collect::<Vec<_>>();
    match args.len() {
        0 | 1 => bail!("Missing <database path> and <command>"),
        2 => bail!("Missing <command>"),
        _ => {}
    }

    // Parse command and act accordingly
    let command = &args[2];
    match command.as_str() {
        ".dbinfo" => {
            let mut file = File::open(&args[1])?;
            let mut header = [0; 100];
            file.read_exact(&mut header)?;

            let mut b_tree_page_header_type = [0; 1];
            file.read_exact(&mut b_tree_page_header_type)?;

            let b_tree_page_type = b_tree_page_header_type[0] as u8;
            let mut page_header_buffer: Vec<u8> = if b_tree_page_type == 2 || b_tree_page_type == 5
            {
                vec![0; 7]
            } else if b_tree_page_type == 10 || b_tree_page_type == 13 {
                vec![0; 11]
            } else {
                panic!("Unexpected b-tree type")
            };

            file.read_exact(&mut page_header_buffer)?;

            // The page size is stored at the 16th byte offset, using 2 bytes in big-endian order
            let page_size = read_page_size(&header);
            // Number of cells in the b-tree header are the number of rows in the database
            let number_of_tables = read_number_of_cells(&page_header_buffer);

            // You can use print statements as follows for debugging, they'll be visible when running tests.
            // eprintln!("Logs from your program will appear here!");

            // Uncomment this block to pass the first stage
            println!("database page size: {}", page_size);
            println!("number of tables: {}", number_of_tables)
        }
        _ => bail!("Missing or invalid command passed: {}", command),
    }

    Ok(())
}
