use ui::Label;

const SIGN_LIST: &str = "._:-";

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RefName<'run>(pub Option<&'run str>);

impl RefName<'_> {
	pub(crate) fn label(self, name: &str) -> Label {
		let text = self.0.map_or_else(
			|| name.to_owned(),
			|ref_name| format!("{name}:{short}", short = shortened(ref_name)),
		);
		Label::parse(&text).unwrap_or(ui::label!("check"))
	}

	pub(crate) fn log(self, name: &str) -> String {
		self.0.map_or_else(
			|| format!("{name}.log"),
			|ref_name| format!("{name}.{part}.log", part = replaced(ref_name, '+')),
		)
	}

	pub(crate) fn named(self, text: &str) -> String {
		self.0
			.map_or_else(|| text.to_owned(), |ref_name| format!("{ref_name}: {text}"))
	}

	pub(crate) fn whole(self) -> Option<String> {
		self.0
			.filter(|ref_name| shortened(ref_name) != **ref_name)
			.map(|ref_name| format!("pushed as {ref_name}"))
	}
}

fn replaced(ref_name: &str, sign: char) -> String {
	ref_name
		.chars()
		.map(|letter| {
			if letter.is_ascii_alphanumeric() || SIGN_LIST.contains(letter) {
				letter
			} else {
				sign
			}
		})
		.collect()
}

fn shortened(ref_name: &str) -> String {
	replaced(ref_name, '-').to_ascii_lowercase()
}
