use crate::expression::compiled;
use crate::line::line_list;
use crate::locator::{Location, column_after};
use crate::policy::ProhibitedPattern;
use crate::violation::Violation;

pub(crate) fn judge(content: &[u8], prohibited: &ProhibitedPattern) -> Vec<Violation> {
	let compiled = compiled(&prohibited.pattern);
	let expression = match compiled.as_ref().as_ref() {
		Ok(expression) => expression,
		Err(reason) => return vec![Violation::on_line(1, reason.as_str())],
	};
	if !expression.may_match_a_line_of(content) {
		return Vec::new();
	}
	line_list(content)
		.filter_map(|line| {
			let found = expression.on_line().find(line.body)?;
			let location = Location {
				column: column_after(line.body.get(..found.start()).unwrap_or_default()),
				line: line.number,
			};
			Some(Violation::at(location, message(prohibited)))
		})
		.collect()
}

fn message(prohibited: &ProhibitedPattern) -> String {
	prohibited.message.clone().unwrap_or_else(|| {
		let pattern = &prohibited.pattern;
		format!("prohibited pattern `{pattern}`")
	})
}
