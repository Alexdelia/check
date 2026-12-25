const ENV_PROGRAM: &[u8] = b"env";
const ENV_VALUE_OPTION_LIST: [&[u8]; 4] = [b"-u", b"--unset", b"-C", b"--chdir"];
const SPLIT_OPTION_LIST: [&[u8]; 2] = [b"--split-string=", b"-S"];

pub(crate) fn interpreter(first_line: &[u8]) -> Option<&[u8]> {
	let line = first_line
		.split(|&byte| byte == b'\n')
		.next()?
		.strip_prefix(b"#!")?;
	let mut word_list = line
		.split(u8::is_ascii_whitespace)
		.filter(|word| !word.is_empty());
	let program = file_name(word_list.next()?);
	if program == ENV_PROGRAM {
		env_target(word_list)
	} else {
		Some(program)
	}
}

pub(crate) fn names(interpreter: &[u8], program: &str) -> bool {
	interpreter
		.strip_prefix(program.as_bytes())
		.is_some_and(is_version)
}

fn env_target<'line>(mut word_list: impl Iterator<Item = &'line [u8]>) -> Option<&'line [u8]> {
	while let Some(word) = word_list.next() {
		let target = SPLIT_OPTION_LIST
			.iter()
			.find_map(|&option| word.strip_prefix(option))
			.unwrap_or(word);
		if is_program(target) {
			return Some(file_name(target));
		}
		if ENV_VALUE_OPTION_LIST.contains(&target) {
			let _: Option<&[u8]> = word_list.next();
		}
	}
	None
}

fn file_name(path: &[u8]) -> &[u8] {
	path.rsplit(|&byte| byte == b'/').next().unwrap_or(path)
}

fn is_program(word: &[u8]) -> bool {
	!word.is_empty() && !word.starts_with(b"-") && !word.contains(&b'=')
}

fn is_version(rest: &[u8]) -> bool {
	rest.iter()
		.all(|&byte| byte.is_ascii_digit() || byte == b'.' || byte == b'-')
}
