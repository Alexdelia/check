pub(crate) const LENGTH_LIMIT: usize = 64;
pub(crate) const RESERVED_LIST: [&str; 21] = [
	"audit",
	"cache",
	"completion",
	"config",
	"doctor",
	"exec",
	"explain",
	"fix",
	"help",
	"hook",
	"init",
	"list",
	"log",
	"plan",
	"replay",
	"report",
	"run",
	"schema",
	"shell",
	"status",
	"target-runner",
];

pub(crate) fn name_error(name: &str) -> Option<String> {
	if RESERVED_LIST.contains(&name) {
		return Some(format!(
			"'{name}' is a command of check, give the check another name"
		));
	}
	if name.chars().count() > LENGTH_LIMIT {
		return Some(format!(
			"name '{name}' is longer than {LENGTH_LIMIT} characters"
		));
	}
	let valid = name.starts_with(is_start) && name.chars().all(is_inner);
	(!valid).then(|| {
		format!("name '{name}' must be made of a-z 0-9 . _ - and start with a letter or a digit")
	})
}

const fn is_inner(letter: char) -> bool {
	is_start(letter) || matches!(letter, '.' | '_' | '-')
}

const fn is_start(letter: char) -> bool {
	letter.is_ascii_lowercase() || letter.is_ascii_digit()
}
