use std::fs;

const COUNT: &str = "Seccomp_filters:";

pub(crate) fn when_watched() -> String {
	let status = fs::read_to_string("/proc/self/status").unwrap();
	let known: usize = status
		.lines()
		.find_map(|line| line.strip_prefix(COUNT))
		.unwrap()
		.trim()
		.parse()
		.unwrap();
	format!(
		"grep --quiet '^{COUNT}[[:space:]]*{watched}$' /proc/self/status",
		watched = known.saturating_add(1)
	)
}
