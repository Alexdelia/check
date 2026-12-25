use super::command_line::{CommandLine, program_name};

fn word_list(entry: &str) -> Option<Vec<String>> {
	CommandLine::read(entry, &[]).map(|line| line.word_list)
}

#[test]
fn quotes_and_escapes_stay_in_1_word() {
	assert_eq!(
		word_list(r#"bash -c 'cat "a b" | wc' x\ y """#),
		Some(
			["bash", "-c", r#"cat "a b" | wc"#, "x y", ""]
				.map(str::to_owned)
				.to_vec()
		)
	);
}

#[test]
fn an_open_quote_is_not_understood() {
	assert_eq!(word_list("bash -c 'cat"), None);
	assert_eq!(word_list("cat \\"), None);
}

#[test]
fn the_argument_list_follows_the_entry() {
	let read = CommandLine::read("typos --config a.toml", &["--hidden".to_owned()]);
	assert_eq!(
		read.map(|line| line.word_list),
		Some(
			["typos", "--config", "a.toml", "--hidden"]
				.map(str::to_owned)
				.to_vec()
		)
	);
}

#[test]
fn variables_in_front_leave_the_command() {
	for entry in ["env A=1 B=x=y tool --flag=1", "A=1 B=x=y tool --flag=1"] {
		let line = CommandLine::read(entry, &[]).expect("not understood");
		assert_eq!(
			line.env_list,
			[
				("A".to_owned(), "1".to_owned()),
				("B".to_owned(), "x=y".to_owned())
			]
		);
		assert_eq!(line.word_list, ["tool", "--flag=1"]);
	}
}

#[test]
fn a_program_is_named_by_its_last_part() {
	assert_eq!(program_name("/nix/store/x-typos/bin/typos"), "typos");
	assert_eq!(program_name("typos"), "typos");
}
