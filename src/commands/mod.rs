pub mod print_investments;

use std::error::Error;

/// Handler for the `print-investments` subcommand: reads `.investments`
/// from the current directory and prints the table.
pub fn handle_print() -> Result<(), Box<dyn Error>> {
    let table = print_investments::print_investments(".investments")?;
    print!("{table}");
    Ok(())
}
