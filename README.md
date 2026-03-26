# SQLite Engine Reader in Rust

A custom SQLite file reader and query engine built from scratch in Rust.
This project implements core parts of SQLite’s file format, including B-tree traversal and query execution without using any database libraries.

---

## 🚀 Overview

This project provides a lightweight SQLite engine capable of reading `.db` files, decoding schema information, and executing basic SQL queries. It focuses on understanding how databases store and retrieve data internally.

---

## ⚙️ Features

* **SQLite File Parsing**

  * Parses database header and schema metadata
  * Reads table and index structures directly from disk

* **B-Tree Traversal**

  * Navigates SQLite B-tree pages for table and index access
  * Supports efficient row lookup and traversal

* **Query Execution Engine**

  * Supports `SELECT` queries with column projection
  * Implements full-table scans and row counting

* **Filtering & Retrieval**

  * WHERE clause filtering for selective data access
  * Multi-column data extraction from records

* **Index-Based Lookup**

  * Uses index pages for faster query resolution
  * Falls back to sequential scans when needed

---

## 🧠 Key Concepts Implemented

* SQLite file format parsing
* B-tree data structure traversal
* Query execution planning (scan vs index lookup)
* Binary data decoding and record interpretation
* Efficient data access patterns

---

## 🏗️ Project Architecture

```id="sqlite_arch"
.
├── main.rs        # CLI entry point and query execution
├── parser.rs      # SQLite file parsing logic
├── btree.rs       # B-tree traversal and node handling
├── query.rs       # Query execution and filtering
```

---

## 🔄 Execution Flow

1. Open SQLite database file
2. Parse schema and table metadata
3. Traverse B-tree pages to locate records
4. Execute query:

   * Full table scan OR
   * Index-based lookup
5. Apply filtering and return results

---

## 🧪 Example Usage

```bash id="sqlite_run"
./your_program.sh sample.db "SELECT id, name FROM apples"
```

Output:

```id="sqlite_out"
1|Granny Smith
2|Fuji
3|Honeycrisp
```

---

## 🛠️ Build & Run

```bash id="sqlite_build"
cargo build --release
./your_program.sh <database.db> "<SQL query>"
```

---

## ⚡ Key Learnings

* Understanding SQLite internals and storage format
* Implementing B-tree traversal for structured data
* Designing a simple query execution engine
* Handling binary file formats and structured records
* Balancing full scans vs index-based lookups

---

## 🚀 Future Improvements

* Support for additional SQL operations (`INSERT`, `DELETE`)
* Query optimization and indexing strategies
* Support for joins and multi-table queries
* Caching frequently accessed pages

---

## 📌 Summary

This project demonstrates building a minimal SQLite engine from first principles, showcasing strong understanding of database internals, data structures, and query execution logic.
