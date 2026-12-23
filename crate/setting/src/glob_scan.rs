const NAMED_CLASS_END: &str = ":]";
const NAMED_CLASS_START: &str = "[:";
const NEGATION_LIST: [char; 2] = ['!', '^'];
const WILDCARD_LIST: [char; 3] = ['*', '?', '['];

#[derive(Debug, Default)]
pub(crate) struct GlobScan<'glob> {
	pub class_list: Vec<&'glob str>,
	pub sign_list: Vec<(usize, char)>,
}

impl<'glob> GlobScan<'glob> {
	pub(crate) fn holds_wildcard(&self) -> bool {
		self.sign_list
			.iter()
			.any(|&(_, letter)| WILDCARD_LIST.contains(&letter))
	}

	pub(crate) fn matches_any_letter(&self) -> bool {
		self.sign_list.iter().any(|&(_, letter)| letter == '?')
			|| self
				.class_list
				.iter()
				.any(|class| class.starts_with(NEGATION_LIST))
	}

	pub(crate) fn of(glob: &'glob str) -> Self {
		let mut found = Self::default();
		let mut resume = 0;
		for (at, letter) in glob.char_indices() {
			if at < resume {
				continue;
			}
			let after = at.saturating_add(letter.len_utf8());
			let rest = glob.get(after..).unwrap_or_default();
			if letter == '\\' {
				resume = after.saturating_add(rest.chars().next().map_or(0, char::len_utf8));
				continue;
			}
			found.sign_list.push((at, letter));
			if letter == '['
				&& let Some(class) = class(rest)
			{
				found.class_list.push(class);
				resume = after.saturating_add(class.len()).saturating_add(1);
			}
		}
		found
	}

	fn recursive_at(&self) -> Option<usize> {
		self.sign_list
			.iter()
			.zip(self.sign_list.iter().skip(1))
			.find(|&(&(first, one), &(second, other))| {
				one == '*' && other == '*' && first.saturating_add(1) == second
			})
			.map(|(&(first, _), _)| first)
	}
}

pub(crate) fn standing_alone(part: &str) -> String {
	let Some((before, recursive)) = GlobScan::of(part)
		.recursive_at()
		.and_then(|at| part.split_at_checked(at))
	else {
		return part.to_owned();
	};
	let start = if before.is_empty() {
		"**".to_owned()
	} else {
		format!("{before}*/**")
	};
	let after = recursive.trim_start_matches('*');
	if after.is_empty() {
		start
	} else {
		format!(
			"{start}/{name}",
			name = standing_alone(&format!("*{after}"))
		)
	}
}

fn class(text: &str) -> Option<&str> {
	let negation = usize::from(text.starts_with(NEGATION_LIST));
	let first = text.get(negation..)?;
	let mut at = negation.saturating_add(usize::from(first.starts_with(']')));
	loop {
		let rest = text.get(at..)?;
		let close = rest.find(']')?;
		let Some(length) = named_class_length(rest.get(..=close)?) else {
			return text.get(..at.saturating_add(close));
		};
		at = at.saturating_add(length);
	}
}

fn named_class_length(text: &str) -> Option<usize> {
	let (before, rest) = text.split_once(NAMED_CLASS_START)?;
	let (name, _) = rest.split_once(NAMED_CLASS_END)?;
	Some(
		before
			.len()
			.saturating_add(NAMED_CLASS_START.len())
			.saturating_add(name.len())
			.saturating_add(NAMED_CLASS_END.len()),
	)
}
