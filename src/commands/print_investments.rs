use std::error::Error;
use std::fmt;
use std::fs;

/// Width of one amount cell in the rendered table.
const CELL_WIDTH: usize = 28;
/// Width of the account-name column.
const NAME_WIDTH: usize = 12;

#[derive(Debug)]
pub struct Transaction {
    pub date: String,
    #[allow(dead_code)]
    pub description: String,
    /// Kept as the raw text from the file so it prints exactly as written.
    pub amount: String,
    /// Raw text of the `account:contribution` line, if any.
    pub contribution: Option<String>,
}

#[derive(Debug)]
pub struct Investment {
    pub account_name: String,
    pub transactions: Vec<Transaction>,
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

/// Parse the contents of an `.investments` file.
///
/// Accounts are kept in first-seen order.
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

            match name.split_once(':') {
                None => {
                    let pos = investments.iter().position(|i| i.account_name == name);
                    let inv = match pos {
                        Some(p) => &mut investments[p],
                        None => {
                            investments.push(Investment {
                                account_name: name.to_string(),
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
                Some((account, _kind)) => {
                    let inv = investments
                        .iter_mut()
                        .find(|i| i.account_name == account)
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

/// Render the parsed investments as a text table.
pub fn render(investments: &[Investment]) -> String {
    let mut out = String::new();

    // Header: dates come from the first account's transactions.
    out.push_str(&format!("{}|      ", " ".repeat(NAME_WIDTH)));
    if let Some(first) = investments.first() {
        for t in &first.transactions {
            out.push_str(&t.date);
            out.push_str(&format!("{}|      ", " ".repeat(13)));
        }
    }
    out.push('\n');

    for inv in investments {
        out.push_str(&inv.account_name);
        out.push_str(&" ".repeat(NAME_WIDTH.saturating_sub(inv.account_name.chars().count())));
        out.push_str("| ");

        for t in &inv.transactions {
            let spaces = CELL_WIDTH as isize - t.amount.chars().count() as isize;
            let left = spaces.div_euclid(2);
            let mut right = spaces - left;

            out.push_str(&" ".repeat(left.max(0) as usize));
            out.push_str(&t.amount);

            if let Some(c) = &t.contribution {
                // Python used float(contribution) > 0; unparseable values count as 0.
                if c.parse::<f64>().map(|v| v > 0.0).unwrap_or(false) {
                    out.push_str(&format!(" ({c})"));
                    right -= c.chars().count() as isize + 3;
                }
            }

            out.push_str(&" ".repeat(right.max(0) as usize));
            out.push_str("| ");
        }
        out.push('\n');
    }

    out
}

/// Read `path`, parse it, and return the rendered table.
pub fn print_investments(path: &str) -> Result<String, Box<dyn Error>> {
    let data = fs::read_to_string(path).map_err(|e| format!("could not read '{path}': {e}"))?;
    let investments = parse(&data)?;
    Ok(render(&investments))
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
    fn matches_python_output() {
        let out = render(&parse(SAMPLE).unwrap());
        let expected = [
            "            |      2025-11-30             |      2025-12-31             |      2026-01-30             |      ",
            "trowe       |            57000            |            63000            |            65000 (400)      | ",
            "vangruad    |            68000            |            73000            |            75000            | ",
            "",
        ]
        .join("\n");
        assert_eq!(out, expected);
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

    #[test]
    fn empty_input_does_not_panic() {
        assert_eq!(render(&parse("").unwrap()), format!("{}|      \n", " ".repeat(12)));
    }
}
