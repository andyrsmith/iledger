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

## `print-investments`

```bash
investment_tracker print-investments
```

Reads `.investments` from the **current directory** and prints a table with
one column per date and one row per account, grouped by category, with
subtotals for each category and a grand total.

A **Change** column to the left of the dates shows each row's percentage
change in balance from its first displayed balance to its last (e.g.
`+14.0%`). It is left blank for rows with fewer than two balances, and the
column is omitted when the file has only one date.

### The `.investments` file

Each entry is a date line followed by indented account lines:

```
YYYY-MM-DD Description
    category:account  balance
    category:account:contribution  amount
```

- **Date line**: starts at the beginning of the line with a date in
  `YYYY-MM-DD` form. Everything after the date is a free-text description
  (e.g. `October Balance`); it is not shown in the table.
- **Balance line**: indented, then `category:account`, whitespace, and the
  account's balance on that date. The `category:` prefix is optional. An
  account without one (e.g. just `trowe  1000`) is listed without a category
  heading.
- **Contribution line**: indented, then `category:account:contribution` and
  an amount. This is money **you** moved, independent of how the market did:
  a positive number for money you added, a negative number (e.g. `-300`) for
  money you withdrew. It must come *after* that account's balance line within
  the same date. Contributions are optional; leave the line out for a month
  where you didn't add or remove anything.
- Blank lines and any other unindented lines are ignored.

Amounts are printed exactly as you wrote them, so `150` and `150.00` both
work. The same account name in two different categories counts as two
separate accounts.

### Example

```
2026-09-30 September Balance
    retirement:401k  57000.00
    retirement:401k:contribution  500
    retirement:ira  68000.00
    brokerage:index-fund  5000.00
    brokerage:index-fund:contribution  200

2026-10-31 October Balance
    retirement:401k  58250.75
    retirement:401k:contribution  500
    retirement:ira  68400.10
    brokerage:index-fund  4900.00
    brokerage:index-fund:contribution  -300
```

prints:

```
             | Change |   2026-09-30    |    2026-10-31    |
-------------+--------+-----------------+------------------+
retirement   |        |                 |                  |
  401k       |  +2.2% |  57000.00 (500) |  58250.75 (500)  |
  ira        |  +0.6% |  68000.00       |  68400.10        |
  Total      |  +1.3% | 125000.00 (500) | 126650.85 (500)  |
brokerage    |        |                 |                  |
  index-fund |  -2.0% |   5000.00 (200) |   4900.00 (-300) |
  Total      |  -2.0% |   5000.00 (200) |   4900.00 (-300) |
-------------+--------+-----------------+------------------+
TOTAL        |  +1.2% | 130000.00 (700) | 131550.85 (200)  |
```

### Reading the table

- **Columns** are every date in the file, in the order they first appear
  (not sorted), so keep entries in date order.
- **Rows** are accounts, listed in the order they first appear, under a
  heading for their category. Categories also appear in first-seen order.
- **Each cell** shows the balance, followed by that date's contribution in
  parentheses when there is one. Zero contributions are hidden. Balances are
  right-aligned and lined up on the decimal point.
- **Blank cells** mean the account had no balance line on that date (for
  example, an account opened later). The other values stay in their correct
  columns.

### Totals

- **`Total`** (indented, at the end of each category) adds up the balances of
  that category's accounts for each date.
- **`TOTAL`** (at the bottom, under a separator) adds up every account,
  including accounts that have no category.
- **Contributions are totalled separately** and shown in parentheses, so a
  total row tells you both what the accounts were worth and how much of the
  change came from you rather than the market. Withdrawals reduce the total.
  In the example above, October's `(200)` is $500 added to the 401k minus
  $300 taken out of the brokerage account.
- An account with no balance on a date is simply left out of that date's
  totals.
- A total uses as many decimal places as the most precise amount in it, so
  `150` + `145.00` shows as `295.00`.

### Fitting the screen

Each column is only as wide as its contents. If all the dates don't fit side
by side in your terminal, the table wraps into stacked blocks, each repeating
the account names and totals. At 50 columns the example above prints:

```
             | Change |   2026-09-30    |
-------------+--------+-----------------+
retirement   |        |                 |
  401k       |  +2.2% |  57000.00 (500) |
  ...
TOTAL        |  +1.2% | 130000.00 (700) |

             | Change |    2026-10-31    |
-------------+--------+------------------+
retirement   |        |                  |
  401k       |  +2.2% |  58250.75 (500)  |
  ...
TOTAL        |  +1.2% | 131550.85 (200)  |
```

The width comes from the `COLUMNS` environment variable if it's set,
otherwise from the terminal. Piping through `less` still uses the screen
width. The width is checked once when the command runs, so after resizing
the window just run it again. To force a width, for example when saving to a
file:

```bash
COLUMNS=200 investment_tracker print-investments > report.txt
```

When there's no terminal and `COLUMNS` is unset, the table is printed on one
block without wrapping.

### Errors

The command stops and reports the line number if the file has a problem:

| Message | Cause |
| --- | --- |
| `line N: expected an account name and an amount` | An indented line has only one word. |
| `line N: contribution for 'X' appears before any balance for that account` | A contribution line for an account that has no balance line yet. Check the spelling and category, and put the balance line first. |
| `line N: contribution for 'X' on DATE has no matching balance on that date` | The account exists, but has no balance line under this date. |
| `could not read '.investments': ...` | No `.investments` file in the current directory. |

## Structure

```
src/
├── main.rs                      # CLI entry point
└── commands/
    ├── mod.rs                   # Command handlers
    └── print_investments.rs     # parse() + render() + tests
```
