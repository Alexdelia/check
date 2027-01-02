use std::path::Path;

use crate::{CacheRule, Check, FILE_NAME, FileArgument, Kind, Stage, UnitRule, load};

const OWN: &str = "[check.cz]\ncommand = [\"cz\", \"check\"]\nstage = \"message\"\n";

fn check(text: &str) -> Result<Check, String> {
	load(Path::new(FILE_NAME), &|path| {
		Ok((path == Path::new(FILE_NAME)).then(|| text.to_owned()))
	})
	.map(|project| project.check_list.into_iter().next().unwrap())
	.map_err(|error| error.to_string())
}

#[test]
fn an_own_command_judges_the_message() {
	let own = check(OWN).unwrap();
	assert_eq!(own.stage, Stage::Message);
	assert_eq!(own.unit, UnitRule::File);
	assert_eq!(own.cache, CacheRule::Never);
	let argument = |text: &str| match check(text).unwrap().kind {
		Kind::Command(command) => command.file_argument,
		Kind::Format(_) | Kind::Policy(_) | Kind::Test(_) => panic!("no command"),
	};
	assert_eq!(argument(OWN), FileArgument::Append);
	assert_eq!(
		argument("[check.a]\ncommand = [\"a\", \"--file\", \"{file}\"]\nstage = \"message\"\n"),
		FileArgument::Placeholder
	);
}

#[test]
fn a_key_that_says_nothing_about_a_message_is_refused() {
	for line in [
		"file = [\"*.md\"]",
		"input = [\"a\"]",
		"exclude = [\"a\"]",
		"cache = true",
		"fix = [\"a\"]",
		"batch = true",
	] {
		let told = check(&format!("{OWN}{line}\n")).unwrap_err();
		assert!(told.contains("judges the commit message"), "{line}: {told}");
	}
}

#[test]
fn a_formatter_or_a_tool_judges_no_message() {
	for text in [
		"[check.a]\nformat = [\"a\"]\nfile = [\"*.md\"]\ninput = []\nstage = \"message\"\n",
		"[check.typos]\nstage = \"message\"\n",
	] {
		let told = check(text).unwrap_err();
		assert!(told.contains("a 'command' of your own"), "{told}");
	}
}

#[test]
fn lines_are_sorted_only_in_files_that_are_named() {
	assert!(
		check("[check.sorted]\n")
			.unwrap_err()
			.contains("'sorted' needs the key 'file'")
	);
	assert!(
		check("[check.sorted]\nfile = [\"!a\"]\n")
			.unwrap_err()
			.contains("'file'")
	);
	assert_eq!(
		check("[check.sorted]\nfile = [\"requirements.txt\"]\n")
			.unwrap()
			.stage,
		Stage::Commit
	);
}
