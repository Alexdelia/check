const LOCKED: &str = "--locked was passed";
const MACHINE_LIST: [&str; 18] = [
	"authenticate",
	"cannot allocate memory",
	"could not connect",
	"could not resolve",
	"credential",
	"curl failed",
	"failed to acquire package cache lock",
	"failed to create directory",
	"failed to download",
	"failed to fetch",
	"failed to open",
	"no space left on device",
	"permission denied",
	"read-only file system",
	"spurious network error",
	"timed out",
	"token rejected",
	"unable to update registry",
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CrateFailure {
	Behind,
	Machine(String),
	Project,
}

impl CrateFailure {
	pub(crate) fn of(text: &str) -> Self {
		if text.contains(LOCKED) {
			return Self::Behind;
		}
		let lower = text.to_lowercase();
		if MACHINE_LIST.iter().any(|sign| lower.contains(sign)) {
			Self::Machine(cause(text))
		} else {
			Self::Project
		}
	}
}

fn cause(text: &str) -> String {
	let told = text
		.lines()
		.map(str::trim)
		.rfind(|line| !line.is_empty() && !line.ends_with(':') && !is_remark(line))
		.unwrap_or("cargo gave no reason");
	let plain = told
		.strip_prefix('[')
		.and_then(|rest| rest.split_once("] "))
		.map_or(told, |(_, rest)| rest);
	plain
		.split_once('(')
		.and_then(|(_, rest)| rest.strip_suffix(')'))
		.filter(|inner| inner.contains(": "))
		.unwrap_or(plain)
		.to_owned()
}

fn is_remark(line: &str) -> bool {
	["help:", "note:", "warning:"]
		.iter()
		.any(|start| line.starts_with(start))
}
