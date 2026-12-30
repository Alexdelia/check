const NEEDED_LIST: [(&str, &str); 2] = [("hooks", "id"), ("repos", "hooks")];

#[derive(Clone, Copy, Debug)]
pub(super) struct Holder {
	pub indent: usize,
	pub item_indent: usize,
	pub needed: Option<&'static str>,
}

impl Holder {
	pub(super) const fn of_item(indent: usize) -> Self {
		Self {
			indent,
			item_indent: indent.saturating_add(1),
			needed: None,
		}
	}

	pub(super) fn of_key(name: &str, indent: usize) -> Self {
		Self {
			indent,
			item_indent: indent,
			needed: NEEDED_LIST
				.iter()
				.find(|&&(known, _)| known == name)
				.map(|&(_, needed)| needed),
		}
	}
}
