use std::collections::BTreeSet;
use std::path::PathBuf;

use app::Exit;
use ui::prose;
use ui::resource::{diagnostic, path, value};
use verdict::{JudgeEnd, Judgment};

use super::declared_input::AuditResult;
use crate::failure::Failure;
use crate::screen::Screen;
use crate::table::Cell;

const SHOWN_LIMIT: usize = 40;

pub(crate) fn nothing_to_trace(cause: &str, screen: &mut Screen<'_>) -> Result<Exit, Failure> {
	let text = format!("nothing to trace, {cause}");
	screen.info(&[diagnostic(None, None, &text)])?;
	Ok(Exit::Ok)
}

pub(crate) fn told(
	name: &str,
	result: &AuditResult,
	screen: &mut Screen<'_>,
) -> Result<Exit, Failure> {
	let row_list = [
		row_list("undeclared", &result.undeclared_set),
		row_list("unread", &result.unread_set),
	]
	.concat();
	screen.table(&row_list)?;
	let count = result.undeclared_set.len();
	if count == 0 {
		if row_list.is_empty() {
			let text = format!("{name} reads what it declares, nothing more");
			screen.info(&[diagnostic(None, None, &text)])?;
		}
		return Ok(Exit::Ok);
	}
	let text = format!("a change in an undeclared file does not run {name} ({count} found)");
	let table = format!("[check.{name}]");
	screen.warning(
		prose!("{}", diagnostic(None, None, &text)),
		Some(prose!(
			"add them to {} of {}",
			value("input"),
			value(&table)
		)),
	)?;
	Ok(Exit::Code(1))
}

pub(crate) fn verify_end(
	name: &str,
	ended: &Judgment,
	screen: &mut Screen<'_>,
) -> Result<(), Failure> {
	match &ended.end {
		JudgeEnd::Broken(breakage) => {
			let exit = if breakage.missing_program.is_some() {
				Exit::Unavailable
			} else {
				Exit::Code(1)
			};
			Err(
				Failure::new(exit, format!("{name}: {cause}", cause = breakage.message))
					.with_plain_help(breakage.help.as_deref()),
			)
		}
		JudgeEnd::Judged if ended.failed_list.is_empty() => Ok(()),
		JudgeEnd::Judged => {
			let text = format!("{name} failed, a failing run may read less than a passing one");
			screen.warning(prose!("{}", diagnostic(None, None, &text)), None)
		}
		JudgeEnd::Stopped | JudgeEnd::TimedOut => {
			Err(Failure::new(Exit::Code(1), format!("{name} did not end")))
		}
	}
}

fn row_list(word: &str, path_set: &BTreeSet<PathBuf>) -> Vec<Vec<Cell>> {
	let rest = path_set.len().saturating_sub(SHOWN_LIMIT);
	let more = format!("+{rest} more");
	path_set
		.iter()
		.take(SHOWN_LIMIT)
		.map(|found| path::file(found))
		.chain((rest > 0).then(|| value(&more)))
		.map(|shown| vec![Cell::new(value(word)), Cell::new(shown)])
		.collect()
}
