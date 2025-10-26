use pest_derive::Parser;

#[derive(Parser)]
#[grammar = "sql.pest"]
pub struct SQLParse;

impl SQLParse {
    pub fn new() -> Self {
        SQLParse
    }
}
