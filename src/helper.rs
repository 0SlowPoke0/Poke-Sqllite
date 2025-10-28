use crate::{db::ColumnValue, sql_parse::FilterValue};

pub fn compare_values(db_val: &ColumnValue, filter_val: &FilterValue) -> bool {
    match db_val {
        // Compare Null
        ColumnValue::Null => {
            matches!(filter_val, FilterValue::Null)
        }

        // Compare Integer
        ColumnValue::Integer(db_int) => {
            if let FilterValue::Integer(filter_int) = filter_val {
                db_int == filter_int
            } else {
                false // Type mismatch
            }
        }

        // Compare Float
        ColumnValue::Float(db_float) => {
            if let FilterValue::Float(filter_float) = filter_val {
                db_float == filter_float
            } else {
                false // Type mismatch
            }
        }

        // Compare Text
        ColumnValue::Text(db_text) => {
            if let FilterValue::Text(filter_text) = filter_val {
                db_text == filter_text
            } else {
                false // Type mismatch
            }
        }

        // Compare IntegerZero
        ColumnValue::IntegerZero => {
            if let FilterValue::Integer(filter_int) = filter_val {
                *filter_int == 0
            } else {
                false // Type mismatch
            }
        }

        // Compare IntegerOne
        ColumnValue::IntegerOne => {
            if let FilterValue::Integer(filter_int) = filter_val {
                *filter_int == 1
            } else {
                false // Type mismatch
            }
        }

        // BLOBs can't be compared to query literals in this simple parser
        ColumnValue::Blob(_) => false,
    }
}
