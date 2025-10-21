pub fn read_page_size(header: &[u8]) -> u16 {
    let page_size = u16::from_be_bytes([header[16], header[17]]);
    page_size
}

// Reads number of cells which are basically no of tables in the db
pub fn read_number_of_cells(b_tree_page_header: &[u8]) -> u16 {
    let page_size = u16::from_be_bytes([b_tree_page_header[2], b_tree_page_header[3]]);
    page_size
}
