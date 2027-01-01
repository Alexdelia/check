use std::path::Path;

use capture::Captured;

const RUN_MARK: &str = "_check_";
const SHOWN_PRIVATE_FOLDER: &str = "TOP/tmp/check-1000/";

pub(crate) fn masked(folder: &Path, uid: u32, captured: &Captured) -> String {
	let text = format!(
		"{error}{text}exit {code:?}\n",
		code = captured.code,
		error = lined(&captured.error_text()),
		text = lined(&captured.text())
	);
	let known = text
		.replace(folder.to_str().unwrap().trim_end_matches('/'), "TOP")
		.replace(&format!("TOP/tmp/check-{uid}/"), SHOWN_PRIVATE_FOLDER);
	known
		.lines()
		.map(masked_line)
		.map(|line| format!("{line}\n"))
		.collect::<Vec<_>>()
		.concat()
}

fn is_duration(word: &str) -> bool {
	let number = word
		.strip_suffix("ms")
		.or_else(|| word.strip_suffix('s'))
		.or_else(|| word.strip_suffix('m'))
		.unwrap_or_default();
	!number.is_empty() && number.chars().all(|letter| letter.is_ascii_digit())
}

fn lined(text: &str) -> String {
	if text.is_empty() || text.ends_with('\n') {
		text.to_owned()
	} else {
		format!("{text}\n")
	}
}

fn masked_line(line: &str) -> String {
	let mut word_list: Vec<String> = Vec::new();
	for word in line.split(' ') {
		if is_duration(word) {
			if word_list.last().is_none_or(|last| last != "TIME") {
				word_list.push("TIME".to_owned());
			}
		} else {
			word_list.push(masked_run(word));
		}
	}
	word_list.join(" ")
}

fn masked_run(word: &str) -> String {
	word.split('/')
		.map(|part| {
			if part.contains(RUN_MARK) || (part.starts_with("20") && part.contains('T')) {
				"RUN"
			} else {
				part
			}
		})
		.collect::<Vec<_>>()
		.join("/")
}
