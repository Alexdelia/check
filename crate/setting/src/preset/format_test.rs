use crate::preset::test_support::Request;
use crate::{Kind, preset_list};

#[test]
fn formatter_that_misjudges_an_excluded_file_on_stdin_gets_copies() {
	let copied: Vec<&str> = preset_list()
		.iter()
		.map(|preset| preset.name)
		.filter(|name| {
			matches!(
				Request::default().build(name),
				Ok(Kind::Format(format)) if !format.stdin
			)
		})
		.collect();

	assert_eq!(copied, ["biome-format"]);
	for name in copied {
		let format = Request::default().format(name);

		assert!(format.argv.contains(&"--write".to_owned()));
		assert_eq!(format.argv.last().map(String::as_str), Some("--"));
	}
}

#[test]
fn excluded_shell_script_is_left_alone() {
	let format = Request::default().format("shfmt");

	assert!(format.argv.contains(&"--apply-ignore".to_owned()));
	assert!(format.answer.blank_is_ignored);
	assert_eq!(format.answer.too_old.unwrap().needs, "3.8");
}

#[test]
fn formatter_announces_the_path_in_1_argument_with_its_flag() {
	for (name, flag) in [
		("nixfmt", "--filename={file}"),
		("ruff-format", "--stdin-filename={root}/{file}"),
		("shfmt", "--filename={file}"),
		("stylua", "--stdin-filepath={file}"),
		("taplo-format", "--stdin-filepath={file}"),
		("tombi-format", "--stdin-filename={file}"),
	] {
		assert!(
			Request::default()
				.format(name)
				.argv
				.contains(&flag.to_owned()),
			"{name}"
		);
	}
}
