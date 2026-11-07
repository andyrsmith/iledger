use std::error::Error;
use std::fmt;
use std::fs;

/// Minimum width of the account-name column.
const NAME_WIDTH: usize = 12;
/// Indent applied to account names listed under a category heading.
const INDENT: &str = "  ";
/// Suffix marking a line as a manual addition/deduction rather than a balance.
const CONTRIBUTION: &str = "contribution";

#[derive(Debug)]
pub struct Transaction {
    pub date: String,
    #[allow(dead_code)]
    pub description: String,
    /// Kept as the raw text from the file so it prints exactly as written.
    pub amount: String,
    /// Raw text of the `...:contribution` amount, if any. This is money the
    /// user added (positive) or withdrew (negative) independent of the market.
    pub contribution: Option<String>,
}

#[derive(Debug)]
pub struct Investment {
    /// The `category` in `category:account`; `None` for a bare `account`.
    pub category: Option<String>,
    pub account_name: String,
    pub transactions: Vec<Transaction>,
}

impl Investment {
    /// The account as written in the file, e.g. `retirement:trowe`.
    fn key(&self) -> String {
        match &self.category {
            Some(c) => format!("{c}:{}", self.account_name),
            None => self.account_name.clone(),
        }
    }
}

#[derive(Debug)]
pub enum ParseError {
    MissingAmount { line: usize },
    UnknownAccount { line: usize, account: String },
    NoTransactionOnDate { line: usize, account: String, date: String },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::MissingAmount { line } => {
                write!(f, "line {line}: expected an account name and an amount")
            }
            ParseError::UnknownAccount { line, account } => write!(
                f,
                "line {line}: contribution for '{account}' appears before any balance for that account"
            ),
            ParseError::NoTransactionOnDate { line, account, date } => write!(
                f,
                "line {line}: contribution for '{account}' on {date} has no matching balance on that date"
            ),
        }
    }
}

impl Error for ParseError {}

/// Equivalent of the Python regex `^\d{4}-\d{2}-\d{2}$`.
fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, &c)| match i {
            4 | 7 => c == b'-',
            _ => c.is_ascii_digit(),
        })
}

/// Split `category:account` into its parts. A name with no `:` has no category.
fn split_account(name: &str) -> (Option<&str>, &str) {
    match name.split_once(':') {
        Some((category, account)) => (Some(category), account),
        None => (None, name),
    }
}

/// Parse the contents of an `.investments` file.
///
/// Balance lines are `category:account amount` (or a bare `account amount`).
/// A `category:account:contribution amount` line records a manual addition
/// (positive) or deduction (negative) against that account's balance on the
/// same date. Accounts are kept in first-seen order.
pub fn parse(input: &str) -> Result<Vec<Investment>, ParseError> {
    let mut investments: Vec<Investment> = Vec::new();
    let mut date = String::new();
    let mut description = String::new();

    for (idx, line) in input.lines().enumerate() {
        let line_number = idx + 1;
        let first = line.split(' ').next().unwrap_or("");

        if is_date(first) {
            date = first.to_string();
            description = line.splitn(2, ' ').nth(1).unwrap_or("").to_string();
        } else if line.starts_with(' ') {
            let mut parts = line.split_whitespace();
            let (Some(name), Some(value)) = (parts.next(), parts.next()) else {
                // Whitespace-only lines are ignored; anything else is malformed.
                if line.trim().is_empty() {
                    continue;
                }
                return Err(ParseError::MissingAmount { line: line_number });
            };

            match name.rsplit_once(':').filter(|(_, kind)| *kind == CONTRIBUTION) {
                None => {
                    let (category, account) = split_account(name);
                    let pos = investments.iter().position(|i| i.key() == name);
                    let inv = match pos {
                        Some(p) => &mut investments[p],
                        None => {
                            investments.push(Investment {
                                category: category.map(str::to_string),
                                account_name: account.to_string(),
                                transactions: Vec::new(),
                            });
                            investments.last_mut().unwrap()
                        }
                    };
                    inv.transactions.push(Transaction {
                        date: date.clone(),
                        description: description.clone(),
                        amount: value.to_string(),
                        contribution: None,
                    });
                }
                Some((account, _)) => {
                    let inv = investments
                        .iter_mut()
                        .find(|i| i.key() == account)
                        .ok_or_else(|| ParseError::UnknownAccount {
                            line: line_number,
                            account: account.to_string(),
                        })?;
                    let txn = inv
                        .transactions
                        .iter_mut()
                        .find(|t| t.date == date)
                        .ok_or_else(|| ParseError::NoTransactionOnDate {
                            line: line_number,
                            account: account.to_string(),
                            date: date.clone(),
                        })?;
                    txn.contribution = Some(value.to_string());
                }
            }
        }
    }

    Ok(investments)
}

/// One amount cell in the table: a balance and an optional contribution,
/// both kept as text so values from the file print exactly as written.
#[derive(Clone)]
struct Cell {
    amount: String,
    contribution: Option<String>,
}

impl Cell {
    fn from_txn(t: &Transaction) -> Self {
        Cell { amount: t.amount.clone(), contribution: t.contribution.clone() }
    }

    /// The contribution to display: hidden when absent, zero, or unparseable.
    fn shown_contribution(&self) -> Option<&str> {
        self.contribution
            .as_deref()
            .filter(|c| c.parse::<f64>().map(|v| v != 0.0).unwrap_or(false))
    }
}

/// Number of digits after the decimal point in `s`.
fn decimals(s: &str) -> usize {
    s.split_once('.').map_or(0, |(_, f)| f.chars().count())
}

/// Sum values written as text, printed with as many decimals as the most
/// precise input. Unparseable values count as 0. `None` if there are none.
fn sum<'a>(values: impl Iterator<Item = &'a str>) -> Option<String> {
    let values: Vec<&str> = values.collect();
    if values.is_empty() {
        return None;
    }
    let total: f64 = values.iter().map(|v| v.parse::<f64>().unwrap_or(0.0)).sum();
    let places = values.iter().map(|v| decimals(v)).max().unwrap_or(0);
    let text = format!("{total:.places$}");
    // Avoid printing "-0" / "-0.00" for sums that cancel out.
    Some(if text.trim_start_matches(['-', '0', '.']).is_empty() { format!("{:.places$}", 0.0) } else { text })
}

/// Total of the given cells: summed balances plus summed contributions.
fn total<'a>(cells: impl Iterator<Item = &'a Cell> + Clone) -> Option<Cell> {
    Some(Cell {
        amount: sum(cells.clone().map(|c| c.amount.as_str()))?,
        contribution: sum(cells.filter_map(|c| c.contribution.as_deref())),
    })
}

/// A line of the table body.
enum Row {
    /// A category name with empty cells.
    Heading(String),
    /// A `----+----` separator.
    Rule,
    /// A name and one optional cell per date column.
    Data(String, Vec<Option<Cell>>),
}

/// Layout of one date column: amounts are right-aligned in `amount` chars and
/// contributions, when any appear in the column, get a `contrib`-wide slot
/// after them so balances line up vertically.
struct Column<'a> {
    date: &'a str,
    amount: usize,
    /// Widest `.fraction` part of any amount, so decimal points line up.
    fraction: usize,
    contrib: usize,
}

/// Length of the `.xx` part of an amount (0 if it has no decimal point).
fn fraction_len(amount: &str) -> usize {
    amount.find('.').map_or(0, |i| amount.chars().count() - amount[..i].chars().count())
}

impl Column<'_> {
    /// Size a column to fit every cell that will appear in it.
    fn fit<'a>(date: &'a str, cells: &[&Cell]) -> Column<'a> {
        let fraction = cells.iter().map(|c| fraction_len(&c.amount)).max().unwrap_or(0);
        Column {
            date,
            amount: cells
                .iter()
                .map(|c| c.amount.chars().count() - fraction_len(&c.amount) + fraction)
                .max()
                .unwrap_or(0),
            fraction,
            contrib: cells
                .iter()
                .filter_map(|c| c.shown_contribution())
                .map(|c| c.chars().count() + 2)
                .max()
                .unwrap_or(0),
        }
    }

    fn content_width(&self) -> usize {
        let body = self.amount + if self.contrib > 0 { 1 + self.contrib } else { 0 };
        body.max(self.date.chars().count())
    }

    /// Characters this column adds to a line: `| ` + content + ` `.
    fn total_width(&self) -> usize {
        self.content_width() + 3
    }

    fn cell(&self, c: Option<&Cell>) -> String {
        let width = self.content_width();
        let Some(c) = c else {
            return " ".repeat(width);
        };
        // Right-align, then pad the right so decimal points share a column.
        let tail = self.fraction - fraction_len(&c.amount);
        let amount = format!("{}{}", c.amount, " ".repeat(tail));
        let mut text = format!("{amount:>w$}", w = self.amount);
        if self.contrib > 0 {
            let shown = c.shown_contribution().map(|c| format!("({c})")).unwrap_or_default();
            text.push_str(&format!(" {shown:<w$}", w = self.contrib));
        }
        format!("{text:>width$}")
    }

    fn header(&self) -> String {
        let width = self.content_width();
        let len = self.date.chars().count();
        let left = (width - len) / 2;
        format!("{}{}{}", " ".repeat(left), self.date, " ".repeat(width - len - left))
    }
}

/// Header of the percentage-change column.
const CHANGE: &str = "Change";

/// Percentage change of a row's balance from its first to its last cell
/// (e.g. `+14.0%`). `None` when the row has fewer than two balances, or the
/// first is zero or either is not a number.
fn change(cells: &[Option<Cell>]) -> Option<String> {
    let mut present = cells.iter().flatten();
    let first = present.next()?.amount.parse::<f64>().ok()?;
    let last = present.last()?.amount.parse::<f64>().ok()?;
    if first == 0.0 {
        return None;
    }
    let pct = (last - first) / first.abs() * 100.0;
    let text = format!("{pct:+.1}%");
    // Avoid "-0.0%" for tiny decreases that round away.
    Some(if text == "-0.0%" { "+0.0%".to_string() } else { text })
}

/// Label of the per-category total row (indented under the category).
const CATEGORY_TOTAL: &str = "Total";
/// Label of the grand-total row at the bottom.
const GRAND_TOTAL: &str = "TOTAL";

/// Render the parsed investments as a text table.
///
/// Columns are every date seen in the file, in first-seen order, so an
/// account missing a balance on some date gets a blank cell rather than
/// shifting its other values. Accounts are grouped under their category,
/// each category ends with a total row, and a grand total of every account
/// closes the table. Totals sum balances and contributions separately.
///
/// When `max_width` is given and the table is wider, the date columns are
/// split across several stacked blocks that each fit within it.
pub fn render(investments: &[Investment], max_width: Option<usize>) -> String {
    let mut dates: Vec<&str> = Vec::new();
    for t in investments.iter().flat_map(|i| &i.transactions) {
        if !dates.contains(&t.date.as_str()) {
            dates.push(&t.date);
        }
    }

    // One optional cell per date for an account.
    let cells_of = |inv: &Investment| -> Vec<Option<Cell>> {
        dates
            .iter()
            .map(|d| inv.transactions.iter().find(|t| t.date == *d).map(Cell::from_txn))
            .collect()
    };
    // Per-date totals over a set of rows' cells.
    let totals = |rows: &[Vec<Option<Cell>>]| -> Vec<Option<Cell>> {
        (0..dates.len())
            .map(|i| total(rows.iter().filter_map(|r| r[i].as_ref())))
            .collect()
    };

    // Categories in first-seen order; uncategorised accounts form their own
    // group, listed without a heading or subtotal.
    let mut groups: Vec<Option<&str>> = Vec::new();
    for inv in investments {
        let c = inv.category.as_deref();
        if !groups.contains(&c) {
            groups.push(c);
        }
    }

    let mut rows: Vec<Row> = Vec::new();
    let mut all: Vec<Vec<Option<Cell>>> = Vec::new();
    for &group in &groups {
        let members: Vec<&Investment> =
            investments.iter().filter(|i| i.category.as_deref() == group).collect();
        let cells: Vec<Vec<Option<Cell>>> = members.iter().map(|i| cells_of(i)).collect();
        let indent = if group.is_some() { INDENT } else { "" };

        if let Some(c) = group {
            rows.push(Row::Heading(c.to_string()));
        }
        for (inv, c) in members.iter().zip(&cells) {
            rows.push(Row::Data(format!("{indent}{}", inv.account_name), c.clone()));
        }
        if group.is_some() {
            rows.push(Row::Data(format!("{INDENT}{CATEGORY_TOTAL}"), totals(&cells)));
        }
        all.extend(cells);
    }
    if !investments.is_empty() {
        rows.push(Row::Rule);
        rows.push(Row::Data(GRAND_TOTAL.to_string(), totals(&all)));
    }

    let columns: Vec<Column> = dates
        .iter()
        .enumerate()
        .map(|(i, &date)| {
            let cells: Vec<&Cell> = rows
                .iter()
                .filter_map(|r| match r {
                    Row::Data(_, cells) => cells[i].as_ref(),
                    _ => None,
                })
                .collect();
            Column::fit(date, &cells)
        })
        .collect();

    let name_width = rows
        .iter()
        .map(|r| match r {
            // +1 keeps a space between the longest name and the column bar.
            Row::Heading(n) | Row::Data(n, _) => n.chars().count() + 1,
            Row::Rule => 0,
        })
        .chain([NAME_WIDTH])
        .max()
        .unwrap();
    // The change column is only meaningful with at least two dates.
    let changes: Vec<Option<String>> = rows
        .iter()
        .map(|r| match r {
            Row::Data(_, cells) if dates.len() >= 2 => change(cells),
            _ => None,
        })
        .collect();
    let change_width = (dates.len() >= 2).then(|| {
        changes.iter().flatten().map(|c| c.chars().count()).chain([CHANGE.len()]).max().unwrap()
    });
    // Characters the change column adds to a line: `| ` + content + ` `.
    let prefix_width = name_width + change_width.map_or(0, |w| w + 3);

    let pad = |s: &str| format!("{s}{}", " ".repeat(name_width.saturating_sub(s.chars().count())));

    // Greedily pack columns into blocks no wider than max_width (each block
    // repeats the name column and ends with a closing `|`). A block always
    // holds at least one column, even if that overflows a very narrow screen.
    let mut blocks: Vec<std::ops::Range<usize>> = Vec::new();
    let mut start = 0;
    while start < columns.len() {
        let mut end = start + 1;
        let mut used = prefix_width + 1 + columns[start].total_width();
        while end < columns.len() {
            let next = used + columns[end].total_width();
            if max_width.is_some_and(|m| next > m) {
                break;
            }
            used = next;
            end += 1;
        }
        blocks.push(start..end);
        start = end;
    }
    if blocks.is_empty() {
        blocks.push(0..0);
    }

    let mut out = String::new();
    for (b, range) in blocks.into_iter().enumerate() {
        if b > 0 {
            out.push('\n');
        }
        let block = &columns[range.clone()];

        let line = |out: &mut String,
                    name: &str,
                    change: Option<&str>,
                    cells: &mut dyn Iterator<Item = String>| {
            out.push_str(&pad(name));
            if let Some(w) = change_width {
                out.push_str(&format!("| {:>w$} ", change.unwrap_or("")));
            }
            for c in cells {
                out.push_str("| ");
                out.push_str(&c);
                out.push(' ');
            }
            out.push_str("|\n");
        };

        // Separator: -------+-------+
        let mut rule = "-".repeat(name_width);
        if let Some(w) = change_width {
            rule.push('+');
            rule.push_str(&"-".repeat(w + 2));
        }
        for col in block {
            rule.push('+');
            rule.push_str(&"-".repeat(col.content_width() + 2));
        }
        rule.push_str("+\n");

        let header = change_width.map(|w| format!("{CHANGE:^w$}"));
        line(&mut out, "", header.as_deref(), &mut block.iter().map(Column::header));
        out.push_str(&rule);

        for (row, change) in rows.iter().zip(&changes) {
            match row {
                Row::Heading(name) => line(
                    &mut out,
                    name,
                    None,
                    &mut block.iter().map(|col| " ".repeat(col.content_width())),
                ),
                Row::Rule => out.push_str(&rule),
                Row::Data(name, cells) => line(
                    &mut out,
                    name,
                    change.as_deref(),
                    &mut block.iter().zip(&cells[range.clone()]).map(|(col, c)| col.cell(c.as_ref())),
                ),
            }
        }
    }

    out
}

/// Width of the terminal, if one can be found: `$COLUMNS` wins, then the
/// window size of stdout, stderr or stdin (so `| less` still fits the screen).
pub fn terminal_width() -> Option<usize> {
    if let Some(n) = std::env::var("COLUMNS").ok().and_then(|v| v.parse::<usize>().ok()) {
        if n > 0 {
            return Some(n);
        }
    }
    [1, 2, 0].into_iter().find_map(tty_width)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn tty_width(fd: i32) -> Option<usize> {
    #[repr(C)]
    struct WinSize {
        row: u16,
        col: u16,
        xpixel: u16,
        ypixel: u16,
    }
    extern "C" {
        fn ioctl(fd: i32, request: std::ffi::c_ulong, ...) -> i32;
    }
    #[cfg(target_os = "linux")]
    const TIOCGWINSZ: std::ffi::c_ulong = 0x5413;
    #[cfg(target_os = "macos")]
    const TIOCGWINSZ: std::ffi::c_ulong = 0x4008_7468;

    let mut ws = WinSize { row: 0, col: 0, xpixel: 0, ypixel: 0 };
    // SAFETY: TIOCGWINSZ writes exactly one `struct winsize` into `ws`.
    let ok = unsafe { ioctl(fd, TIOCGWINSZ, &mut ws as *mut WinSize) } == 0;
    (ok && ws.col > 0).then_some(ws.col as usize)
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn tty_width(_fd: i32) -> Option<usize> {
    None
}

/// Read `path`, parse it, and return the rendered table.
pub fn print_investments(path: &str) -> Result<String, Box<dyn Error>> {
    let data = fs::read_to_string(path).map_err(|e| format!("could not read '{path}': {e}"))?;
    let investments = parse(&data)?;
    Ok(render(&investments, terminal_width()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
2025-11-30 November Balance
    trowe  57000
    vangruad  68000

2025-12-31 December Balance
    trowe  63000
    vangruad  73000

2026-01-30 January Balance
    trowe  65000
    trowe:contribution  400
    vangruad  75000
";

    #[test]
    fn renders_sample_table() {
        let out = render(&parse(SAMPLE).unwrap(), None);
        let expected = [
            "            | Change | 2025-11-30 | 2025-12-31 |  2026-01-30  |",
            "------------+--------+------------+------------+--------------+",
            "trowe       | +14.0% |      57000 |      63000 |  65000 (400) |",
            "vangruad    | +10.3% |      68000 |      73000 |  75000       |",
            "------------+--------+------------+------------+--------------+",
            "TOTAL       | +12.0% |     125000 |     136000 | 140000 (400) |",
            "",
        ]
        .join("\n");
        assert_eq!(out, expected);
    }

    #[test]
    fn wraps_columns_to_fit_width() {
        let out = render(&parse(SAMPLE).unwrap(), Some(49));
        assert!(out.lines().all(|l| l.chars().count() <= 49), "{out}");
        // Two blocks, each with a header, rule and two account rows.
        let blocks: Vec<&str> = out.split("\n\n").collect();
        assert_eq!(blocks.len(), 2, "{out}");
        assert!(blocks[0].contains("2025-11-30") && blocks[0].contains("2025-12-31"));
        assert!(blocks[1].contains("2026-01-30") && blocks[1].contains("65000 (400)"));
        assert!(blocks[1].lines().nth(2).unwrap().starts_with("trowe "));
        // The change column is repeated in every block.
        assert!(blocks.iter().all(|b| b.contains("| Change |") && b.contains("+14.0%")));
    }

    #[test]
    fn change_is_first_to_last_balance() {
        let cell = |a: &str| Some(Cell { amount: a.to_string(), contribution: None });
        assert_eq!(change(&[cell("200"), None, cell("150")]).as_deref(), Some("-25.0%"));
        assert_eq!(change(&[None, cell("100"), cell("100.00")]).as_deref(), Some("+0.0%"));
        assert_eq!(change(&[cell("100"), None]), None);
        assert_eq!(change(&[cell("0"), cell("100")]), None);
    }

    #[test]
    fn single_date_has_no_change_column() {
        let out = render(&parse("2026-01-01 x\n    a  10\n").unwrap(), None);
        assert!(!out.contains("Change"), "{out}");
    }

    #[test]
    fn narrow_width_still_shows_one_column_per_block() {
        let out = render(&parse(SAMPLE).unwrap(), Some(5));
        assert_eq!(out.split("\n\n").count(), 3);
    }

    #[test]
    fn amounts_align_on_decimal_point() {
        let input = "2026-01-01 x\n    a  10860\n    b  11412.61\n    c  5.5\n";
        let out = render(&parse(input).unwrap(), None);
        let cells: Vec<&str> = out.lines().skip(2).take(3).map(|l| l.split('|').nth(1).unwrap()).collect();
        assert_eq!(cells, ["   10860    ", "   11412.61 ", "       5.5  "], "{out}");
    }

    #[test]
    fn sums_use_the_most_precise_input() {
        assert_eq!(sum(["150", "145.00"].into_iter()).as_deref(), Some("295.00"));
        assert_eq!(sum(["5", "-5"].into_iter()).as_deref(), Some("0"));
        assert_eq!(sum(["0.10", "-0.10"].into_iter()).as_deref(), Some("0.00"));
        assert_eq!(sum(std::iter::empty()), None);
    }

    #[test]
    fn date_detection() {
        assert!(is_date("2025-11-30"));
        assert!(!is_date("2025-1-30"));
        assert!(!is_date("2025-11-30x"));
    }

    #[test]
    fn orphan_contribution_is_an_error() {
        let bad = "2025-01-01 x\n    trowe:contribution 5\n";
        assert!(matches!(parse(bad), Err(ParseError::UnknownAccount { .. })));
    }

    const CATEGORISED: &str = "\
2026-09-30 September Balance
    retirement:trowe  57000
    retirement:trowe:contribution  500
    investments:shareworks  5000
    investments:shareworks:contribution  -200
    retirement:vangruad  68000

2026-10-31 October Balance
    retirement:trowe  63000
    investments:shareworks  5500
";

    #[test]
    fn parses_category_account_and_contribution() {
        let invs = parse(CATEGORISED).unwrap();
        assert_eq!(invs.len(), 3);
        assert_eq!(invs[0].category.as_deref(), Some("retirement"));
        assert_eq!(invs[0].account_name, "trowe");
        assert_eq!(invs[0].transactions[0].contribution.as_deref(), Some("500"));
        assert_eq!(invs[1].transactions[0].contribution.as_deref(), Some("-200"));
        assert_eq!(invs[2].transactions.len(), 1);
    }

    #[test]
    fn renders_grouped_with_deductions_and_gaps() {
        let out = render(&parse(CATEGORISED).unwrap(), None);
        let lines: Vec<&str> = out.lines().collect();
        assert!(lines[2].starts_with("retirement  "));
        assert!(lines[3].starts_with("  trowe "));
        assert!(lines[3].contains("57000 (500) "));
        assert!(lines[4].starts_with("  vangruad "));
        assert!(lines[5].starts_with("  Total "));
        assert!(lines[5].contains("125000 (500) "), "{out}");
        assert!(lines[6].starts_with("investments "));
        assert!(lines[7].contains(" 5000 (-200)"));
        assert!(lines[8].starts_with("  Total "));
        assert!(lines[9].starts_with("------"));
        // Grand total: balances and contributions summed across categories.
        assert!(lines[10].starts_with("TOTAL "));
        assert!(lines[10].contains("130000 (300)"), "{out}");
        assert!(lines[10].contains(" 68500 "), "{out}");
        assert_eq!(lines.len(), 11);
        assert!(lines[3].contains("| +10.5% |"), "{out}");
        assert!(lines[7].contains("| +10.0% |"), "{out}");
        // vangruad has only one balance, so no change is shown.
        assert!(lines[4].contains(&format!("| {} |", " ".repeat(6))), "{out}");
        // vangruad has no October balance: its row ends in a blank cell.
        assert!(lines[4].ends_with(&format!("| {}|", " ".repeat(11))), "{out}");
        // Every row has the same width.
        assert!(lines.iter().all(|l| l.len() == lines[0].len()), "{out}");
    }

    #[test]
    fn category_contribution_without_balance_is_an_error() {
        let bad = "2025-01-01 x\n    retirement:trowe:contribution 5\n";
        assert!(matches!(parse(bad), Err(ParseError::UnknownAccount { .. })));
    }

    #[test]
    fn empty_input_does_not_panic() {
        let out = render(&parse("").unwrap(), None);
        assert_eq!(out, format!("{}|\n{}+\n", " ".repeat(12), "-".repeat(12)));
    }
}
