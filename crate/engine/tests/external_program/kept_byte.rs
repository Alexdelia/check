use std::fs;

use crate::hook_project::{commit, hook};
use crate::project::{Project, engine_program};

const ATTRIBUTE: &str = "*.bin binary\n*.exact -text\n";
const HELD_EXACT: &str = "a.exact: not repaired: its git attribute -text keeps its bytes from final-newline, correct it by hand or `exclude` it";
const KEPT_LIST: [(&str, &[u8]); 6] = [
	("a.bin", b"text \nno end"),
	("a.patch", b"+a \n no end"),
	("latin.txt", b"caf\xe9 \nno end"),
	("logo.pdf", b"%PDF-1.4 \nno end"),
	("raw", b"\x91\x02 \n\x7f\xc3 \x88"),
	("wide.txt", b"\xff\xfea\0 \0\n\0b\0"),
];
const REPAIRED_LIST: [(&str, &[u8], &[u8]); 4] = [
	("a.txt", b"a \nno end", b"a\nno end\n"),
	("crlf.txt", b"a \r\nno end", b"a\r\nno end\r\n"),
	(
		"mark.txt",
		b"\xef\xbb\xbfa \nno end",
		b"\xef\xbb\xbfa\nno end\n",
	),
	("one", b"no end", b"no end\n"),
];
const SETTING: &str = "preset = [\"final-newline\", \"trailing-space\"]\n";
const SPELL: &str = "
export LC_ALL=C
[[ $1 == --write ]] && is_writing=1 && shift
(($# > 0)) || touch whole
code=0
for file in \"$@\"; do
	text=$(<\"$file\")
	[[ $text == *teh* ]] || continue
	if [[ -v is_writing ]]; then
		printf '%s\\n' \"${text/teh/the}\" >\"$file\"
	else
		printf '%s:1: teh\\n' \"$file\"
		code=1
	fi
done
exit $code
";
const SPELL_SETTING: &str = "[check.spell]
command = [\"spell\"]
fix = [\"spell\", \"--write\"]
file = [\"*.txt\", \"*.bin\", \"*.exact\"]
input = []
";
const TIDY: &str = "
for file in \"$@\"; do
	text=$(<\"$file\")
	printf '%s\\n' \"${text//  / }\" >\"$file\"
done
";
const TIDY_SETTING: &str = "[check.tidy]\nformat = [\"tidy\"]\nfile = [\"*.tidy\"]\ninput = []\n";

fn assert_only_text_changed(read: impl Fn(&str) -> Vec<u8>) {
	for (name, content) in KEPT_LIST {
		assert_eq!(read(name), content, "{name}");
	}
	for (name, _, content) in REPAIRED_LIST {
		assert_eq!(read(name), content, "{name}");
	}
}

fn blob(project: &Project, name: &str) -> Vec<u8> {
	project.run("git", &["show", name]).stdout
}

fn on_disk(project: &Project, name: &str) -> Vec<u8> {
	fs::read(project.root().join(name)).unwrap()
}

fn project(setting: &str) -> Project {
	let project = Project::new(setting);
	project.write(".gitattributes", ATTRIBUTE);
	project.commit("attribute");
	hook(
		&project,
		"pre-commit",
		&format!(
			"exec {program} hook pre-commit",
			program = engine_program().display()
		),
	);
	project
}

fn write(project: &Project, name: &str, content: &[u8]) {
	let path = project.root().join(name);
	fs::create_dir_all(path.parent().unwrap()).unwrap();
	fs::write(path, content).unwrap();
}

fn write_every_kind(project: &Project) {
	for (name, content) in KEPT_LIST {
		write(project, name, content);
	}
	for (name, content, _) in REPAIRED_LIST {
		write(project, name, content);
	}
}

#[test]
fn commit_changes_text_and_no_other_byte() {
	let project = project(SETTING);
	write_every_kind(&project);
	project.git(&["add", "--all"]);

	let captured = commit(&project, &[]);

	assert_eq!(
		captured.code,
		Some(0_i32),
		"{shown}",
		shown = project.masked(&captured)
	);
	assert_only_text_changed(|name| blob(&project, &format!("HEAD:{name}")));
	assert_only_text_changed(|name| on_disk(&project, name));
}

#[test]
fn repair_changes_text_and_no_other_byte() {
	let project = project(SETTING);
	write_every_kind(&project);

	assert_eq!(project.code(&["run", "fix"]), 0_i32);

	assert_only_text_changed(|name| on_disk(&project, name));
}

#[test]
fn file_whose_bytes_git_keeps_is_judged_told_and_left_alone() {
	let project = project(SETTING);
	write(&project, "a.exact", b"no end");
	project.git(&["add", "--all"]);

	let judged = project.shown(&["run", "full"]);
	let committed = project.masked(&commit(&project, &[]));
	let repaired = project.shown(&["run", "fix"]);

	assert!(
		judged.contains("a.exact:1: missing final newline"),
		"{judged}"
	);
	for shown in [&committed, &repaired] {
		assert!(shown.contains(HELD_EXACT), "{shown}");
	}
	for shown in [judged, committed, repaired] {
		assert!(!shown.contains("--fix repairs"), "{shown}");
		assert!(shown.ends_with("exit Some(1)\n"), "{shown}");
	}
	assert_eq!(blob(&project, ":a.exact"), b"no end");
	assert_eq!(on_disk(&project, "a.exact"), b"no end");
}

#[test]
fn file_stored_through_a_filter_is_not_judged_by_a_repair() {
	let project = project(SETTING);
	project.write(
		".gitattributes",
		"*.big filter=lfs diff=lfs merge=lfs -text\n",
	);
	write(&project, "a.big", b"no end \nno end");
	project.git(&["add", "--all"]);

	assert_eq!(commit(&project, &[]).code, Some(0_i32));
	assert_eq!(project.code(&["run", "fix"]), 0_i32);
	assert_eq!(on_disk(&project, "a.big"), b"no end \nno end");
}

#[test]
fn formatter_changes_no_other_encoding_and_no_byte_git_keeps() {
	let project = project(&format!("{SETTING}{TIDY_SETTING}"));
	project.tool("tidy", TIDY);
	project.write(".gitattributes", "exact.* -text\n*.kept.tidy binary\n");
	let kept_list: [(&str, &[u8]); 4] = [
		(".hg/a.tidy", b"a  b \nno end"),
		("a.kept.tidy", b"a  b \nno end"),
		("exact.tidy", b"a  b \nno end"),
		("latin.tidy", b"caf\xe9  b\n"),
	];
	for (name, content) in kept_list {
		write(&project, name, content);
	}
	write(&project, "words.sig.tidy", b"a  b\n");
	project.git(&["add", "--all", "--force"]);

	let committed = project.masked(&commit(&project, &[]));
	let repaired = project.shown(&["run", "fix"]);

	for shown in [&committed, &repaired] {
		for text in [
			".hg/a.tidy: not repaired: tidy would change the store of a version control system",
			"a.kept.tidy: not repaired: its git attribute -text keeps its bytes from tidy",
			"exact.tidy: not repaired: its git attribute -text keeps its bytes from final-newline",
			"latin.tidy: not repaired: tidy would change a file that is not UTF-8",
		] {
			assert!(shown.contains(text), "{text}: {shown}");
		}
		assert!(shown.ends_with("exit Some(1)\n"), "{shown}");
	}
	for (name, content) in kept_list {
		assert_eq!(blob(&project, &format!(":{name}")), content, "{name}");
		assert_eq!(on_disk(&project, name), content, "{name}");
	}
	assert_eq!(on_disk(&project, "words.sig.tidy"), b"a b\n");
}

#[test]
fn command_repairs_text_and_no_other_byte() {
	let project = project(SPELL_SETTING);
	project.tool("spell", SPELL);
	let kept_list: [(&str, &[u8]); 4] = [
		(".hg/a.txt", b"teh\n"),
		("a.bin", b"teh\n"),
		("a.exact", b"teh\n"),
		("latin.txt", b"caf\xe9 teh\n"),
	];
	for (name, content) in kept_list {
		write(&project, name, content);
	}
	write(&project, "a.txt", b"teh\n");
	project.git(&["add", "--all", "--force"]);

	for round in 0_u8..2 {
		let shown = project.shown(&["run", "fix"]);
		for text in [
			".hg/a.txt: not repaired: spell would change the store of a version control system",
			"a.bin: not repaired: its git attribute -text keeps its bytes from spell",
			"a.exact: not repaired: its git attribute -text keeps its bytes from spell",
			"latin.txt: not repaired: spell would change a file that is not UTF-8",
		] {
			assert!(shown.contains(text), "{round}: {text}: {shown}");
		}
		assert!(shown.ends_with("exit Some(1)\n"), "{shown}");
	}

	for (name, content) in kept_list {
		assert_eq!(on_disk(&project, name), content, "{name}");
	}
	assert_eq!(on_disk(&project, "a.txt"), b"the\n");
	assert!(!project.root().join("whole").exists());
	let judged = project.shown(&["run", "full"]);
	assert!(!judged.contains("--fix repairs"), "{judged}");
}

#[test]
fn tracked_file_in_a_folder_named_like_a_store_is_judged() {
	let project = project("preset = [\"merge-conflict\"]\n");
	write(
		&project,
		"src/CVS/parser.py",
		b"<<<<<<< a\n=======\n>>>>>>> b\n",
	);
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	project.git(&["add", "--all"]);

	let shown = project.shown(&["run", "full"]);

	assert!(shown.contains("src/CVS/parser.py:1"), "{shown}");
	assert!(shown.ends_with("exit Some(1)\n"), "{shown}");
}

#[test]
fn store_of_another_version_control_system_is_never_repaired() {
	let project = project(SETTING);
	let store_list = [
		".hg/store/00changelog.d",
		".jj/repo/store/type",
		"sub/CVS/Root",
	];
	for name in store_list {
		write(&project, name, b"git \nno end");
	}
	write(&project, "a.txt", b"no end");

	for step in ["untracked", "tracked", "without git"] {
		match step {
			"tracked" => {
				project.git(&["add", "--all", "--force"]);
				assert_eq!(commit(&project, &[]).code, Some(0_i32));
			}
			"without git" => fs::remove_dir_all(project.root().join(".git")).unwrap(),
			_ => {}
		}
		assert_eq!(project.code(&["run", "fix"]), 0_i32, "{step}");
		for name in store_list {
			assert_eq!(on_disk(&project, name), b"git \nno end", "{step}: {name}");
		}
	}
	assert_eq!(on_disk(&project, "a.txt"), b"no end\n");
}
