use anyhow::{Context, Result};
use pest::Parser;
use pest_derive::Parser;

#[derive(Parser)]
#[grammar = "sql.pest"]
pub struct SQLParse;

impl SQLParse {
    pub fn new() -> Self {
        SQLParse
    }
}

// This enum holds the *parsed value* from the "WHERE" clause
#[derive(Debug, PartialEq)]
pub enum FilterValue {
    Null,
    Integer(i64),
    Float(f64),
    Text(String),
}

// Note: No more lifetime <'a> needed
#[derive(Debug)]
pub struct WhereClause {
    pub column: String, // Changed to String for simplicity
    pub value: FilterValue,
}

#[derive(Debug)]
pub struct SelectQuery {
    pub table_name: String,   // Changed to String
    pub columns: Vec<String>, // Changed to String
    pub filter: Option<WhereClause>,
}

/// Parses a "SELECT..." statement and extracts all parts.
pub fn parse_select_statement(sql: &str) -> Result<SelectQuery> {
    let mut pairs = SQLParse::parse(Rule::SelectStatement, sql)
        .context("Parse failed: Not a valid SelectStatement")?;

    let mut table_name = String::new();
    let mut columns = Vec::new();
    let mut filter_col = String::new();
    let mut filter_val: Option<FilterValue> = None;

    if let Some(select_statement) = pairs.next() {
        for pair in select_statement.into_inner() {
            match pair.as_rule() {
                Rule::ColumnList => {
                    for col in pair.into_inner() {
                        if col.as_rule() == Rule::Identifier {
                            columns.push(col.as_str().to_string());
                        }
                    }
                }
                Rule::TableName => {
                    table_name = pair.into_inner().next().unwrap().as_str().to_string();
                }
                Rule::WHERE_CLAUSE => {
                    for inner_pair in pair.into_inner() {
                        match inner_pair.as_rule() {
                            Rule::FilterColumn => {
                                filter_col =
                                    inner_pair.into_inner().next().unwrap().as_str().to_string();
                            }
                            Rule::FilterValue => {
                                if let Some(val_pair) = inner_pair.into_inner().next() {
                                    match val_pair.as_rule() {
                                        // --- HANDLE STRING ---
                                        Rule::StringLiteral => {
                                            let text = val_pair.as_str();
                                            let stripped_text = &text[1..text.len() - 1];
                                            filter_val =
                                                Some(FilterValue::Text(stripped_text.to_string()));
                                        }

                                        // --- HANDLE NULL ---
                                        Rule::KEYWORD_NULL => {
                                            filter_val = Some(FilterValue::Null);
                                        }

                                        // --- HANDLE NUMBER (INT OR FLOAT) ---
                                        Rule::Number => {
                                            let num_str = val_pair.as_str();
                                            if num_str.contains('.') {
                                                // It's a Float
                                                let num = num_str.parse::<f64>().context(
                                                    format!("Failed to parse float: {}", num_str),
                                                )?;
                                                filter_val = Some(FilterValue::Float(num));
                                            } else {
                                                // It's an Integer
                                                let num = num_str.parse::<i64>().context(
                                                    format!("Failed to parse integer: {}", num_str),
                                                )?;
                                                filter_val = Some(FilterValue::Integer(num));
                                            }
                                        }
                                        _ => { /* Unreachable */ }
                                    }
                                }
                            }
                            _ => {} // Ignore EQ, KEYWORD_WHERE
                        }
                    }
                }
                _ => {} // Ignore other keywords
            }
        }
    } else {
        return Err(anyhow::anyhow!(
            "SQLParse::parse succeeded but returned no pairs"
        ));
    }

    let filter = if !filter_col.is_empty() && filter_val.is_some() {
        Some(WhereClause {
            column: filter_col,
            value: filter_val.unwrap(),
        })
    } else {
        None
    };

    Ok(SelectQuery {
        table_name,
        columns,
        filter,
    })
}
