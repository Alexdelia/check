use crate::attack::{Attack, assert_seen};

#[test]
fn file_reached_from_an_ignored_folder_is_seen() {
	assert_seen(&[
		Attack {
			change: "rm license",
			script: "cd ignored && test -f ../license",
			setup: "mkdir ignored; echo a >license",
			touched: "license",
		},
		Attack {
			change: "echo x >forbidden",
			script: "cd ignored && test ! -e ../forbidden",
			setup: "mkdir ignored",
			touched: "forbidden",
		},
		Attack {
			change: ": >source/a",
			script: "test -s ignored/current/a",
			setup: "mkdir ignored source; echo a >source/a; ln -s ../source ignored/current",
			touched: "source/a",
		},
	]);
}

#[test]
fn file_outside_the_project_is_seen_when_only_looked_at() {
	assert_seen(&[
		Attack {
			change: ": >../outside",
			script: "test -s ../outside",
			setup: "echo a >../outside",
			touched: "../outside",
		},
		Attack {
			change: "touch -d 2001-01-01 ../outside",
			script: "test ../outside -nt a",
			setup: "touch -d 2002-02-02 a; echo a >../outside",
			touched: "../outside",
		},
	]);
}

#[test]
fn link_is_seen_however_it_is_used() {
	let setup = "echo good >one; echo bad >two; ln -s one current";
	let change = "ln -sfn two current";
	let current = |script| Attack {
		change,
		script,
		setup,
		touched: "current",
	};
	assert_seen(&[
		current("grep -q good current"),
		current("grep -q good \"$(realpath current)\""),
		current("test \"$(readlink current)\" = one"),
		Attack {
			change: "ln -sfn two now",
			script: "here=$(readlink -f now); grep -q a \"$here/x\"",
			setup: "mkdir one two; echo a >one/x; echo b >two/x; ln -s one now",
			touched: "now",
		},
	]);
}

#[test]
fn every_step_of_a_chain_of_links_is_seen() {
	assert_seen(&[
		Attack {
			change: "echo x >made/conf",
			script: "test ! -e conf",
			setup: "mkdir made; ln -s made/conf conf",
			touched: "made/conf",
		},
		Attack {
			change: "ln -sfn two middle",
			script: "grep -q a first",
			setup: "echo a >one; echo b >two; ln -s one middle; ln -s middle first",
			touched: "middle",
		},
		Attack {
			change: "ln -sfn two middle",
			script: "grep -q a first/x",
			setup: "mkdir one two; echo a >one/x; echo b >two/x; ln -s one middle; ln -s middle first",
			touched: "middle",
		},
	]);
}

#[test]
fn file_that_was_no_link_is_seen_when_it_becomes_one() {
	assert_seen(&[
		Attack {
			change: "rm a",
			script: "test -n \"$(readlink -e a)\"",
			setup: "echo a >a",
			touched: "a",
		},
		Attack {
			change: "mv a b; ln -s b a",
			script: "test \"$(readlink -f a)\" = \"$PWD/a\"",
			setup: "echo a >a",
			touched: "a",
		},
	]);
}

#[test]
fn listing_and_missing_file_are_seen() {
	assert_seen(&[
		Attack {
			change: "touch d/c",
			script: "set -- d/*; test $# = 2",
			setup: "mkdir d; touch d/a d/b",
			touched: "d/c",
		},
		Attack {
			change: "rm d/out",
			script: "set -- d/*; test $# = 2 || exit 1; echo x >d/out",
			setup: "mkdir d; touch d/a d/out",
			touched: "d/out",
		},
		Attack {
			change: "mkdir -p deep/er; echo x >deep/er/conf",
			script: "test ! -e deep/er/conf",
			setup: ":",
			touched: "deep/er/conf",
		},
		Attack {
			change: "touch made",
			script: "! stat -f made",
			setup: ":",
			touched: "made",
		},
		Attack {
			change: "mkdir -p bin; printf '#!/bin/sh\\nexit 1\\n' >bin/tool; chmod +x bin/tool",
			script: "PATH=$PWD/bin:$PATH; hash -r; tool() { :; }; type -P tool >/dev/null && exit 1; true",
			setup: ":",
			touched: "bin/tool",
		},
	]);
}

#[test]
fn relative_name_follows_the_folder_of_its_process() {
	assert_seen(&[
		Attack {
			change: "echo b >deep/er/a",
			script: "cd deep; (cd er; grep -q a a); code=$?; test -d er && exit $code",
			setup: "mkdir -p deep/er; echo a >deep/er/a",
			touched: "deep/er/a",
		},
		Attack {
			change: "echo b >real/a",
			script: "cd link && grep -q a a",
			setup: "mkdir real; echo a >real/a; ln -s real link",
			touched: "real/a",
		},
		Attack {
			change: "echo b >top",
			script: "cd link/.. && grep -q a top",
			setup: "mkdir -p real/deep; echo a >top; ln -s real/deep link",
			touched: "top",
		},
		Attack {
			change: "echo b >real/top",
			script: "cat link/../top | grep -q a",
			setup: "mkdir -p real/deep; echo a >real/top; ln -s real/deep link",
			touched: "real/top",
		},
	]);
}

#[test]
fn name_of_any_byte_is_seen() {
	assert_seen(&[
		Attack {
			change: "echo bad >$'new\\nline'",
			script: "grep -q good $'new\\nline'",
			setup: "echo good >$'new\\nline'",
			touched: "new\nline",
		},
		Attack {
			change: "touch folder/$'\\xff\\xfe'",
			script: "test ! -e folder/$'\\xff\\xfe'",
			setup: "mkdir folder",
			touched: "folder",
		},
		Attack {
			change: "echo bad >$'\\xff'/$'a\\x80 \"<>, ) = 3'",
			script: "grep -q good $'\\xff'/$'a\\x80 \"<>, ) = 3'",
			setup: "mkdir $'\\xff'; echo good >$'\\xff'/$'a\\x80 \"<>, ) = 3'; echo a >a; ln -s $'\\xff' link",
			touched: "",
		},
	]);
}

#[test]
fn link_to_an_own_answer_is_seen() {
	assert_seen(&[
		Attack {
			change: "echo bad >b; ln -sfn b k",
			script: "echo good >a; grep -q good k",
			setup: "ln -s a k",
			touched: "k",
		},
		Attack {
			change: "echo bad >e/n; ln -sfn e l",
			script: "echo good >d/n; grep -q good l/n",
			setup: "mkdir d e; ln -s d l",
			touched: "l",
		},
	]);
}
