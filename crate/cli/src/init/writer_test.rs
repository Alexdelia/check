use crate::test_support::translated_hook::{Translated, translated};

const FILE_LIST: &[(&str, &str)] = &[("a.txt", "x\n")];

fn whole(entry: &str, file_list: &[(&str, &str)]) -> Translated {
	translated(
		&format!(
			"  - id: own\n    language: system\n    pass_filenames: false\n    entry: {entry:?}\n"
		),
		file_list,
		&[],
	)
}

#[test]
fn writer_that_names_no_file_judges_only() {
	for (entry, wanted) in [
		(
			"dart format .",
			r#"["dart", "format", "--output=none", "--set-exit-if-changed", "."]"#,
		),
		("black src", r#"["black", "--check", "src"]"#),
		(
			"poetry run black .",
			r#"["poetry", "run", "black", "--check", "."]"#,
		),
		(
			"python -m isort .",
			r#"["python", "-m", "isort", "--check-only", "."]"#,
		),
		(
			"npx prettier --write .",
			r#"["npx", "prettier", "--check", "."]"#,
		),
		("codespell -w doc", r#"["codespell", "doc"]"#),
		("yapf -i -r .", r#"["yapf", "--diff", "-r", "."]"#),
		(
			"dart format --output=none .",
			r#"["dart", "format", "--output=none", "."]"#,
		),
		(
			"uv run --frozen black .",
			r#"["uv", "run", "--frozen", "black", "--check", "."]"#,
		),
		(
			"npx prettier@3 --write .",
			r#"["npx", "prettier@3", "--check", "."]"#,
		),
		(
			"sed -n s/i/b/p a.txt",
			r#"["sed", "-n", "s/i/b/p", "a.txt"]"#,
		),
		(
			"bash -c 'black --check .'",
			r#"["bash", "-c", "black --check ."]"#,
		),
		("grep black .", r#"["grep", "black", "."]"#),
	] {
		let text = whole(entry, FILE_LIST).text;
		assert!(
			text.contains(&format!("[check.own]\ncommand = {wanted}\n")),
			"{entry}: {text}"
		);
	}
}

#[test]
fn writer_that_names_no_file_and_cannot_judge_is_left_out() {
	for entry in [
		"dart fix --apply",
		"pyupgrade a.py",
		"sed -i s/a/b/ a.txt",
		"gofmt -w .",
		"sed -i.bak s/a/b/ a.txt",
		"sed --in-place=.bak s/a/b/ a.txt",
		"sed -Ei s/a/b/ a.txt",
		"perl -0777pi.bak -e s/a/b/ a.txt",
		"bash -c 'black .'",
		"bash -euo pipefail -c 'cd src && uv run --frozen black .'",
		"nix develop --command nix fmt",
	] {
		let found = whole(entry, FILE_LIST);
		assert!(!found.text.contains("[check.own]"), "{entry}: {found:?}");
		assert!(
			found
				.left_out_list
				.iter()
				.any(|text| text.contains("it writes files")),
			"{entry}: {found:?}"
		);
	}
}

#[test]
fn writer_that_takes_files_is_a_formatter() {
	for (entry, key) in [
		("dart format", r#"format = ["dart", "format"]"#),
		(
			"pyupgrade --py310-plus",
			r#"format = ["pyupgrade", "--exit-zero-even-if-changed", "--py310-plus"]"#,
		),
		(
			"codespell --write-changes",
			r#"format = ["codespell", "--write-changes"]"#,
		),
		("autoflake -i", r#"format = ["autoflake", "-i"]"#),
		(
			"uv run --frozen black",
			r#"format = ["uv", "run", "--frozen", "black"]"#,
		),
		(
			"sed -i.bak s/a/b/",
			r#"format = ["sed", "-i.bak", "s/a/b/"]"#,
		),
		(
			r#"bash -c 'black "$@"' --"#,
			r#"format = ["bash", "-c", 'black "$@"', "--"]"#,
		),
		("codespell", r#"command = ["codespell"]"#),
		("black --check", r#"command = ["black", "--check"]"#),
	] {
		let text = translated(
			&format!("  - id: own\n    language: system\n    entry: {entry}\n"),
			FILE_LIST,
			&[],
		)
		.text;
		assert!(text.contains(key), "{entry}: {text}");
	}
	let folder = translated(
		"  - id: own\n    language: system\n    entry: dart fix --apply\n",
		FILE_LIST,
		&[],
	);
	assert!(!folder.text.contains("[check.own]"), "{folder:?}");
}

#[test]
fn writer_whose_configuration_says_write_is_a_formatter() {
	let hook = "  - id: own\n    language: system\n    entry: codespell\n";
	for (name, text, key) in [
		(".codespellrc", "[codespell]\nwrite-changes =\n", "format"),
		(
			"setup.cfg",
			"[a]\nb = 1\n[codespell]\nwrite-changes\n",
			"format",
		),
		(
			"pyproject.toml",
			"[tool.codespell]\nwrite_changes = true\n",
			"format",
		),
		(
			"pyproject.toml",
			"[tool.codespell]\nwrite-changes = false\n",
			"command",
		),
		("setup.cfg", "[other]\nwrite-changes =\n", "command"),
	] {
		let found = translated(hook, &[("a.txt", "x\n"), (name, text)], &[]);
		assert!(
			found.text.contains(&format!("{key} = [\"codespell\"]")),
			"{name}: {text}: {found:?}"
		);
	}
	let folder = whole(
		"codespell .",
		&[(".codespellrc", "[codespell]\nwrite-changes =\n")],
	);
	assert_eq!(
		folder.left_out_list,
		[
			"own: .codespellrc makes it write files with `write-changes`: take that line out, then write a check with `command`"
		]
	);
}

#[test]
fn hook_that_reads_what_check_does_not_set_is_left_out() {
	let script = [("dx/branch.sh", "echo \"$PRE_COMMIT_REMOTE_BRANCH\"\n")];
	let cause = "it reads PRE_COMMIT_REMOTE_BRANCH, which check does not set";
	for entry in [
		"./dx/branch.sh",
		"bash dx/branch.sh",
		"bash -c 'test $PRE_COMMIT_REMOTE_BRANCH != main'",
	] {
		let found = whole(entry, &script);
		assert!(!found.text.contains("[check.own]"), "{entry}: {found:?}");
		assert_eq!(found.left_out_list, [format!("own: {cause}")], "{entry}");
	}
	let set = whole("env PRE_COMMIT_HOME=x bash -c 'ls $PRE_COMMIT_HOME'", &[]);
	assert!(set.text.contains("[check.own]"), "{set:?}");
}
