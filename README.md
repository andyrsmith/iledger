# Investment Tracker (Rust)

A command-line tool to track and display investment portfolio data in a tabular format.

Inspired by hledger: a plain-text file instead of a monthly spreadsheet.

## Build & run

```bash
cargo build --release
./target/release/investment_tracker print-investments   # reads ./.investments
cargo test
```

No external dependencies; only the Rust standard library.

## Data format

```
YYYY-MM-DD Description
    account_name  balance
    account_name:contribution  amount
```

See `.investments.example`. Accounts appear in the order first seen. A
`name:contribution` line attaches a contribution to that account's balance
on the same date and is shown in parentheses.

## Structure

```
src/
├── main.rs                      # CLI entry point
└── commands/
    ├── mod.rs                   # Command handlers
    └── print_investments.rs     # parse() + render() + tests
```
