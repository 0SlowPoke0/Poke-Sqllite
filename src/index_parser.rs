use anyhow::{bail, Context, Result};
use pest::iterators::Pair;
use pest::Parser;
use pest_derive::Parser;

#[derive(Parser)]
#[grammar = "index_parser.pest"] // <-- Points to your new file
pub struct IndexParser;

// Helper to get the clean name from `Identifier`
fn get_identifier_name_from_pair(identifier_pair: Pair<Rule>) -> Result<String> {
    // ... (This function is identical to the one above) ...
    // ... (In a real project, you'd share this helper function) ...
    if identifier_pair.as_rule() != Rule::Identifier {
        bail!("Expected Identifier rule");
    }
    let inner_ident = identifier_pair
        .into_inner()
        .next()
        .context("Identifier had no inner pair")?;
    let name = match inner_ident.as_rule() {
        Rule::UnquotedIdentifier => inner_ident.as_str(),
        Rule::QuotedIdentifier => inner_ident
            .into_inner()
            .next()
            .context("QuotedIdentifier was empty")?
            .as_str(),
        _ => bail!("Expected Quoted or Unquoted Identifier"),
    };
    Ok(name.to_string())
}

/// Parses a "CREATE INDEX..." string and returns the
/// (Index Name, Table Name, First Indexed Column).
pub fn parse_sql_index_info(sql: &str) -> Result<(String, String, String)> {
    let mut index_name = String::new();
    let mut table_name = String::new();
    let mut indexed_column = String::new();

    let mut pairs = IndexParser::parse(Rule::CreateIndex, sql)
        .context(format!("Failed to parse CREATE INDEX: {}", sql))?;

    let create_index = pairs.next().context("Failed to get CreateIndex pair")?;

    for pair in create_index.into_inner() {
        match pair.as_rule() {
            Rule::IndexName => {
                let identifier_pair = pair.into_inner().next().context("IndexName was empty")?;
                index_name = get_identifier_name_from_pair(identifier_pair)?;
            }
            Rule::TableName => {
                let identifier_pair = pair.into_inner().next().context("TableName was empty")?;
                table_name = get_identifier_name_from_pair(identifier_pair)?;
            }
            Rule::IndexedColumnList => {
                let identifier_pair = pair
                    .into_inner()
                    .next()
                    .context("IndexedColumnList was empty")?;
                indexed_column = get_identifier_name_from_pair(identifier_pair)?;
            }
            _ => {}
        }
    }

    Ok((index_name, table_name, indexed_column))
}
