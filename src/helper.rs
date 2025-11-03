use std::cmp::Ordering;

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

pub fn compare_values_ordered(db_val: &ColumnValue, filter_val: &FilterValue) -> Ordering {
    match (db_val, filter_val) {
        // --- Compare Text ---
        (ColumnValue::Text(db_text), FilterValue::Text(filter_text)) => db_text.cmp(filter_text),

        // --- Compare Integer ---
        (ColumnValue::Integer(db_int), FilterValue::Integer(filter_int)) => db_int.cmp(filter_int),
        (ColumnValue::IntegerZero, FilterValue::Integer(filter_int)) => 0i64.cmp(filter_int),
        (ColumnValue::IntegerOne, FilterValue::Integer(filter_int)) => 1i64.cmp(filter_int),

        // --- Compare Float ---
        (ColumnValue::Float(db_float), FilterValue::Float(filter_float)) => db_float
            .partial_cmp(filter_float)
            .unwrap_or(Ordering::Equal),

        // --- Compare Null ---
        (ColumnValue::Null, FilterValue::Null) => Ordering::Equal,

        // --- Type Mismatches ---
        // In a real DB, this is complex. For now, we'll just say they aren't equal.
        // We can arbitrarily decide Text > Number > Null
        (ColumnValue::Null, _) => Ordering::Less,
        (_, FilterValue::Null) => Ordering::Greater,
        (ColumnValue::Text(_), _) => Ordering::Greater, // Text is > Int/Float
        (_, FilterValue::Text(_)) => Ordering::Less,    // Int/Float is < Text

        // All other combos
        _ => Ordering::Equal, // Fallback, not ideal but will work
    }
}
