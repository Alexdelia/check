const NOT_FOUND: &str = "cannot find ";
const NOT_FOUND_END: char = ';';
const NOT_STARTED: &str = "cannot start ";
const NOT_STARTED_END: &str = ": ";

pub(crate) fn missing_program(message: &str) -> Option<String> {
	let not_started = || {
		message
			.strip_prefix(NOT_STARTED)?
			.split_once(NOT_STARTED_END)
	};
	let not_found = || {
		message
			.strip_prefix(NOT_FOUND)?
			.split_once(NOT_FOUND_END)
	};
	not_started()
		.or_else(not_found)
		.map(|(program, _)| program.to_owned())
}
