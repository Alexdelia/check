use std::path::Path;

use crate::{Access, Trace};

fn check(text: &[u8], expected_list: &[(Access, &[&str])], written_list: &[&str]) {
	let trace = Trace::read(text, Path::new("/work")).unwrap();
	for access in [Access::Absent, Access::List, Access::Read, Access::Stat] {
		let found: Vec<_> = trace
			.access_map
			.iter()
			.filter(|entry| *entry.1 == access)
			.map(|entry| entry.0.to_str().unwrap())
			.collect();
		let expected = expected_list
			.iter()
			.find(|entry| entry.0 == access)
			.map_or([].as_slice(), |entry| entry.1);
		assert_eq!(found, expected, "{access:?}");
	}
	assert_eq!(trace.unseen_list, []);
	assert_eq!(trace.modified_set.len(), 0);
	let written: Vec<_> = trace
		.written_set
		.iter()
		.map(|path| path.to_str().unwrap())
		.collect();
	assert_eq!(written, written_list);
}

#[test]
fn deadnix() {
	check(
		include_bytes!("../tests/fixture/deadnix.strace"),
		&[
			(
				Access::List,
				&["/work", "/work/folder name", "/work/listed", "/work/source"],
			),
			(Access::Read, &["/work/flake.nix"]),
		],
		&[],
	);
}

#[test]
fn shell_script() {
	check(
		include_bytes!("../tests/fixture/shell-script.strace"),
		&[
			(
				Access::Absent,
				&["/work/folder name/missing", "/work/listed/output"],
			),
			(Access::List, &["/work/listed"]),
			(
				Access::Read,
				&["/work/folder name/deep", "/work/read_file", "/work/run"],
			),
			(
				Access::Stat,
				&["/tmp", "/work", "/work/folder name", "/work/looked_at"],
			),
		],
		&["/work/listed/output", "/work/listing", "/work/output.draft"],
	);
}

#[test]
fn shellcheck() {
	check(
		include_bytes!("../tests/fixture/shellcheck.strace"),
		&[
			(
				Access::Absent,
				&[
					"/.shellcheckrc",
					"/home/user/.config/shellcheckrc",
					"/home/user/.shellcheckrc",
					"/shellcheckrc",
					"/tmp/.shellcheckrc",
					"/tmp/shellcheckrc",
					"/work/.shellcheckrc",
					"/work/shellcheckrc",
				],
			),
			(Access::Read, &["/work/tool.sh"]),
		],
		&[],
	);
}

#[test]
fn typos() {
	check(
		include_bytes!("../tests/fixture/typos.strace"),
		&[
			(
				Access::Absent,
				&[
					"/.git",
					"/.git/info/exclude",
					"/.gitignore",
					"/.ignore",
					"/.jj",
					"/etc/gitconfig",
					"/home/user/.config/git/config",
					"/home/user/.config/git/ignore",
					"/home/user/.gitconfig",
					"/tmp/.git",
					"/tmp/.git/info/exclude",
					"/tmp/.gitignore",
					"/tmp/.ignore",
					"/tmp/.jj",
				],
			),
			(
				Access::List,
				&["/work", "/work/folder name", "/work/listed", "/work/source"],
			),
			(
				Access::Read,
				&[
					"/work/flake.nix",
					"/work/folder name/deep",
					"/work/listed/one",
					"/work/listed/output",
					"/work/listing",
					"/work/looked_at",
					"/work/note.md",
					"/work/read_file",
					"/work/run",
					"/work/source/main.rs",
					"/work/tool.sh",
					"/work/typos.toml",
				],
			),
		],
		&[],
	);
}
