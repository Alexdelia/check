const KEY: &str = "\"extends\"";

pub(super) fn extended_name_list(text: &str) -> Vec<String> {
	text.split(KEY)
		.skip(1)
		.filter_map(|rest| rest.trim_start().strip_prefix(':'))
		.flat_map(|value| quoted_list(value.trim_start()))
		.collect()
}

fn quoted_list(value: &str) -> Vec<String> {
	let Some(list) = value.strip_prefix('[') else {
		return Vec::new();
	};
	list.split(']')
		.next()
		.unwrap_or_default()
		.split('"')
		.skip(1)
		.step_by(2)
		.map(str::to_owned)
		.collect()
}
