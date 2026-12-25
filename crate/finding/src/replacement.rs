use crate::Finding;
use crate::byte_text;

pub(crate) struct Replacement<'tool> {
	pub end: (u32, u32),
	pub path: Option<&'tool str>,
	pub start: (u32, u32),
	pub text: &'tool str,
}

impl Replacement<'_> {
	fn block(&self) -> String {
		let text = self.text.trim_matches(['\n', '\r']);
		if text.is_empty() {
			match self.text.lines().count() {
				1 => " a newline".to_owned(),
				count => format!(" {count} newlines"),
			}
		} else if text.contains('\n') {
			format!(":\n{text}\n")
		} else {
			format!(" `{text}`")
		}
	}

	fn describe(&self, finding: &Finding) -> String {
		let place = self.place(finding);
		let block = self.block();
		if self.text.is_empty() {
			format!("delete {place}")
		} else if self.start == self.end {
			format!("at {place} insert{block}")
		} else {
			format!("replace {place} with{block}")
		}
	}

	fn place(&self, finding: &Finding) -> String {
		let (line, column) = self.start;
		let (end_line, end_column) = self.end;
		let other_file = self
			.path
			.map(byte_text::path)
			.filter(|path| finding.path.as_ref() != Some(path))
			.map_or_else(String::new, |path| {
				format!("{path}:", path = path.display())
			});
		if self.start == self.end {
			format!("{other_file}{line}:{column}")
		} else {
			format!("{other_file}{line}:{column}-{end_line}:{end_column}")
		}
	}
}

pub(crate) fn describe(
	action: &str,
	replacement_list: &[Replacement<'_>],
	finding: &Finding,
) -> String {
	let change = replacement_list
		.iter()
		.map(|replacement| replacement.describe(finding))
		.collect::<Vec<_>>()
		.join(", ");
	match (action.is_empty(), change.is_empty()) {
		(true, _) => change,
		(false, true) => action.to_owned(),
		(false, false) => format!("{action}: {change}"),
	}
}
