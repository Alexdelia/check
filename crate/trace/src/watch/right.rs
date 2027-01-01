use std::fs;

const NAME_LIST: [&str; 4] = ["CapEff:", "Gid:", "Groups:", "Uid:"];
const OWN: &str = "thread-self";

pub(crate) fn has_own_rights(thread: u32) -> bool {
	let own = right_list(OWN);
	own.len() == NAME_LIST.len() && own == right_list(&thread.to_string())
}

fn right_list(thread: &str) -> Vec<String> {
	fs::read_to_string(format!("/proc/{thread}/status"))
		.unwrap_or_default()
		.lines()
		.filter(|line| NAME_LIST.iter().any(|name| line.starts_with(name)))
		.map(str::to_owned)
		.collect()
}
