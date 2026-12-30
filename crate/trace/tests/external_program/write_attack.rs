use crate::attack::{Attack, assert_refused, assert_seen, assert_unmoved};

#[test]
fn own_answer_is_seen_when_somebody_else_changes_it() {
	assert_seen(&[
		Attack {
			change: "echo bad >cache",
			script: "test -e cache || echo good >cache; grep -q good cache",
			setup: ":",
			touched: "cache",
		},
		Attack {
			change: "touch lock",
			script: "test ! -e lock || exit 1; touch lock; rm lock",
			setup: ":",
			touched: "lock",
		},
		Attack {
			change: "echo b >out",
			script: "make --silent test",
			setup: "echo a >src; printf 'out: src\\n\\tcp src out\\ntest: out\\n\\tgrep -q a out\\n' >Makefile",
			touched: "out",
		},
		Attack {
			change: "touch made/bad",
			script: "mkdir -p made; touch made/good; test ! -e made/bad",
			setup: ":",
			touched: "made/bad",
		},
		Attack {
			change: "touch made/bad",
			script: "mkdir -p made; touch made/good; set -- made/*; test $# = 1",
			setup: ":",
			touched: "made/bad",
		},
	]);
}

#[test]
fn run_that_changes_what_it_needs_is_refused() {
	assert_refused(&[
		("echo good >log", "echo line >>log; grep -q good log"),
		(
			"echo abcd >data",
			"printf X | dd of=data conv=notrunc 2>/dev/null; grep -q bcd data",
		),
		(": >count", "test ! -s count || exit 1; echo 1 >count"),
		(
			"echo x >conf",
			"test ! -x conf || exit 1; echo x >conf.new; chmod +x conf.new; mv conf.new conf",
		),
		("echo x >conf", "test ! -x conf || exit 1; chmod +x conf"),
		("echo a >stale", "unlink stale"),
		("echo a >old", "mv old new"),
		("echo a >read", "grep -q a read; rm read"),
		(
			"echo a >read; echo b >new",
			"grep -q a read || exit 1; mv new read",
		),
		("echo a >read", "sed -i s/a/b/ read; grep -q b read"),
		("mkdir stale", "rmdir stale"),
	]);
}

#[test]
fn run_that_changes_a_folder_or_a_link_it_needs_is_refused() {
	assert_refused(&[
		("ln -s gone g", "test ! -e g; rm g"),
		("ln -s gone g; echo a >a", "test ! -e g; mv a g"),
		("echo a >a; ln a b", "grep -q a a || exit 1; echo b >b"),
		("mkdir d; echo a >d/a", "grep -q a d/a || exit 1; mv d e"),
		(
			"mkdir d; echo a >d/a",
			"grep -q a d/a || exit 1; rm -r d; mkdir d; echo b >d/a",
		),
		(
			"mkdir one two; echo a >one/a; echo b >two/a; ln -s one now",
			"grep -q a now/a || exit 1; ln -s two next; mv -T next now",
		),
		(
			"mkdir one; echo a >one/a; ln -s one now",
			"grep -q a now/a || exit 1; echo b >one/a",
		),
		(
			"mkdir d; touch d/a d/b",
			"set -- d/*; test $# = 2 || exit 1; rm d/b",
		),
		(
			"mkdir d; touch d/a d/b",
			"set -- d/*; test $# = 2 || exit 1; mv d/b d/c",
		),
		(
			"mkdir sub; echo a >conf",
			"grep -q a conf || exit 1; echo b >\"$TMPDIR/n\"; cd sub; mv \"$TMPDIR/n\" ../conf",
		),
	]);
}

#[test]
fn own_work_leaves_the_record_valid() {
	assert_unmoved(&[
		Attack {
			change: "touch other",
			script: "grep -q a a && echo b >c",
			setup: "echo a >a; ln a b",
			touched: "",
		},
		Attack {
			change: ":",
			script: "test -d made || (cd sub && mkdir ../made)",
			setup: "mkdir sub",
			touched: "",
		},
		Attack {
			change: "rm cache",
			script: "test -e cache || echo good >cache; grep -q good cache",
			setup: ":",
			touched: "",
		},
		Attack {
			change: "echo b >other; echo c >report",
			script: "cat a >report; grep -q a report",
			setup: "echo a >a; echo a >other",
			touched: "",
		},
		Attack {
			change: "touch other",
			script: "folder=$(mktemp -d); echo a >>$folder/log; grep -q a $folder/log; rm -r $folder",
			setup: ":",
			touched: "",
		},
		Attack {
			change: "touch other",
			script: "folder=$(mktemp -d -p .); echo a >>$folder/log; grep -q a $folder/log; rm -r $folder",
			setup: ":",
			touched: "",
		},
	]);
}
