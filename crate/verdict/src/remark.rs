#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Remark {
	pub help: Option<String>,
	pub message: String,
}

impl Remark {
	#[must_use]
	pub fn left_out(name: &str, count: usize) -> Self {
		let noun = if count == 1 { "finding" } else { "findings" };
		Self {
			help: None,
			message: format!("{name}: {count} {noun} in files that 'exclude' takes away"),
		}
	}
}
