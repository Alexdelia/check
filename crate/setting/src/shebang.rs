use crate::nix_command::nix_command;
use crate::unquoted::unquoted;

const APPLET_PROGRAM: &[u8] = b"busybox";
const ENV_PROGRAM: &[u8] = b"env";
const ENV_VALUE_OPTION_LIST: [&[u8]; 7] = [
	b"-u", b"--unset", b"-C", b"--chdir", b"-a", b"--argv0", b"-P",
];
const LONG_SPLIT_OPTION: &[u8] = b"--split-string=";
const NIX_LIST: [&[u8]; 2] = [b"nix", b"nix-shell"];
const OTHER_SHELL_LIST: [&[u8]; 12] = [
	b"brush", b"hush", b"lksh", b"loksh", b"mksh", b"oksh", b"osh", b"pdksh", b"posh", b"rbash",
	b"rksh", b"yash",
];
const PLAIN_ENV_FLAG_LIST: [u8; 3] = *b"0iv";
const PYTHON: &[u8] = b"python";
const PYTHON_RUNNER: [&[u8]; 2] = [b"uv", b"run"];
const SHELL_END: &[u8] = b"sh";
const SHELL_OF_ANOTHER_LANGUAGE_LIST: [&[u8]; 15] = [
	b"csh", b"elvish", b"fish", b"gosh", b"jimsh", b"mongosh", b"nush", b"pwsh", b"scsh", b"ssh",
	b"tclsh", b"tcsh", b"wish", b"xonsh", b"zsh",
];
const SPLIT_FLAG: &[u8] = b"S";
const START: &[u8] = b"#!";

type Word<'line> = &'line [u8];

pub(crate) fn interpreter(head: &[u8]) -> Option<&[u8]> {
	let mut word_list = word_iter(line_iter(head).next()?.strip_prefix(START)?);
	let program = file_name(word_list.next()?);
	if program == ENV_PROGRAM {
		let target = env_target(&mut word_list)?;
		started(target, word_list)
	} else {
		started(program, word_list)
	}
}

pub(crate) fn is_other_shell(program: &[u8]) -> bool {
	let name = stem(program);
	name.ends_with(SHELL_END) && !SHELL_OF_ANOTHER_LANGUAGE_LIST.contains(&name)
}

pub(crate) fn names_other_shell(argument: &[u8]) -> bool {
	OTHER_SHELL_LIST.contains(&stem(argument))
}

pub(crate) fn names(interpreter: &[u8], program: &str) -> bool {
	interpreter
		.strip_prefix(program.as_bytes())
		.is_some_and(is_version)
}

pub(crate) fn passed_on_list(head: &[u8]) -> Vec<&[u8]> {
	if !head.starts_with(START) {
		return Vec::new();
	}
	let mut word_list: Vec<Word<'_>> = line_iter(head)
		.filter(|line| starts_nix(line))
		.flat_map(nix_command)
		.collect();
	if word_list.is_empty() || !starts_nix(head) {
		word_list.extend(line_iter(head).take(1).flat_map(word_iter));
	}
	word_list.into_iter().map(file_name).collect()
}

pub(crate) fn stem(program: &[u8]) -> &[u8] {
	let length = program
		.iter()
		.take_while(|byte| byte.is_ascii_alphabetic())
		.count();
	program.get(..length).unwrap_or(program)
}

fn env_target<'line>(word_list: &mut impl Iterator<Item = Word<'line>>) -> Option<Word<'line>> {
	while let Some(word) = word_list.next() {
		let target = split_text(word).map_or(word, unquoted);
		if is_program(target) {
			return Some(file_name(target));
		}
		if ENV_VALUE_OPTION_LIST.contains(&target) {
			let _: Option<Word<'_>> = word_list.next();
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

fn line_iter(head: &[u8]) -> impl Iterator<Item = &[u8]> {
	head.split(|&byte| byte == b'\n')
}

fn is_version(rest: &[u8]) -> bool {
	rest.iter()
		.all(|&byte| byte.is_ascii_digit() || byte == b'.' || byte == b'-')
}

fn split_text(word: &[u8]) -> Option<&[u8]> {
	word.strip_prefix(LONG_SPLIT_OPTION).or_else(|| {
		let flag_list = word.strip_prefix(b"-")?;
		let plain_count = flag_list
			.iter()
			.take_while(|flag| PLAIN_ENV_FLAG_LIST.contains(flag))
			.count();
		flag_list.get(plain_count..)?.strip_prefix(SPLIT_FLAG)
	})
}

fn started<'line>(
	program: Word<'line>,
	mut word_list: impl Iterator<Item = Word<'line>>,
) -> Option<Word<'line>> {
	if program == APPLET_PROGRAM {
		return word_list.next();
	}
	let [runner, command] = PYTHON_RUNNER;
	if program == runner && word_list.any(|word| word == command) {
		return Some(PYTHON);
	}
	Some(program)
}

fn starts_nix(line: &[u8]) -> bool {
	interpreter(line).is_some_and(|program| NIX_LIST.contains(&program))
}

fn word_iter(line: &[u8]) -> impl Iterator<Item = Word<'_>> {
	line.split(u8::is_ascii_whitespace)
		.map(unquoted)
		.filter(|word| !word.is_empty())
}
