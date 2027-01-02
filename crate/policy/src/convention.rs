const DEFAULT_TYPE_LIST: [&str; 11] = [
	"build", "chore", "ci", "docs", "feat", "fix", "perf", "refactor", "revert", "style", "test",
];
const FORM: &str = "the first line is not `type(scope): text`";
const SCOPE_END: char = ')';
const SCOPE_SEPARATOR_LIST: [char; 2] = [',', '/'];

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Convention {
	pub scope_list: Vec<String>,
	pub type_list: Vec<String>,
}

#[derive(Debug, Eq, PartialEq)]
struct Head<'text> {
	kind: &'text str,
	scope: Option<&'text str>,
}

impl Convention {
	pub(crate) fn fault(&self, subject: &str) -> Option<String> {
		let Some(head) = head(subject) else {
			return Some(FORM.to_owned());
		};
		let type_list: Vec<&str> = if self.type_list.is_empty() {
			DEFAULT_TYPE_LIST.to_vec()
		} else {
			self.type_list.iter().map(String::as_str).collect()
		};
		if !knows(&type_list, head.kind) {
			return Some(unknown("type", head.kind, &type_list));
		}
		let scope = head.scope.filter(|_| !self.scope_list.is_empty())?;
		let scope_list: Vec<&str> = self.scope_list.iter().map(String::as_str).collect();
		if knows(&scope_list, scope) {
			return None;
		}
		scope
			.split(SCOPE_SEPARATOR_LIST)
			.map(str::trim)
			.find(|part| !knows(&scope_list, part))
			.map(|part| unknown("scope", part, &scope_list))
	}
}

#[must_use]
pub fn convention_error(convention: &Convention) -> Option<String> {
	let type_error = convention
		.type_list
		.iter()
		.find(|name| name.is_empty() || !name.chars().all(is_type_letter))
		.map(|name| {
			format!(
				"key 'type': no message can have the type `{name}`: a type is letters, digits, `-` and `_`"
			)
		});
	type_error.or_else(|| {
		convention
			.scope_list
			.iter()
			.find(|name| name.trim().is_empty() || name.contains(SCOPE_END))
			.map(|name| {
				format!(
					"key 'scope': no message can have the scope `{name}`: it is empty or holds `)`"
				)
			})
	})
}

fn head(subject: &str) -> Option<Head<'_>> {
	let end = subject.find(|letter: char| !is_type_letter(letter))?;
	let (kind, rest) = subject.split_at_checked(end)?;
	let (scope, after) = match rest.strip_prefix('(') {
		Some(opened) => {
			let (inside, after) = opened.split_once(SCOPE_END)?;
			(Some(inside), after)
		}
		None => (None, rest),
	};
	let text = after
		.strip_prefix('!')
		.unwrap_or(after)
		.strip_prefix(": ")?;
	let is_scope_empty = scope.is_some_and(|inside| inside.trim().is_empty());
	(!kind.is_empty() && !is_scope_empty && !text.trim().is_empty()).then_some(Head { kind, scope })
}

fn is_type_letter(letter: char) -> bool {
	letter.is_alphanumeric() || matches!(letter, '-' | '_')
}

fn knows(known_list: &[&str], name: &str) -> bool {
	let folded = name.to_lowercase();
	known_list
		.iter()
		.any(|known| known.to_lowercase() == folded)
}

fn unknown(what: &str, found: &str, known_list: &[&str]) -> String {
	format!(
		"{what} `{found}` is not one of {known}",
		known = known_list.join(", ")
	)
}
