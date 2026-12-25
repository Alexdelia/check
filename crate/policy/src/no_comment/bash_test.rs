use crate::Policy::NoComment;
use crate::test_support::{assert_accepted, assert_refused, report};

#[test]
fn bash_refuses_a_comment() {
	assert_refused(&NoComment, "a.sh", &["echo hi # note\n", "# note\n"]);
	assert_refused(
		&NoComment,
		"a.bash",
		&[
			"echo hi\n#!/usr/bin/env bash\n",
			"echo hi;# note\n",
			"(# note\necho hi)\n",
			"echo hi \\\n# note\n",
			"f() { # note\n\techo hi\n}\n",
			"a=1 # note\n",
			"((a > 1)) # note\n",
			"[[ $a == b ]] # note\n",
		],
	);
}

#[test]
fn bash_finds_a_comment_after_a_quote() {
	assert_refused(
		&NoComment,
		"a.bash",
		&[
			"echo it\\'s # note\n",
			"echo 'a' # note\n",
			"echo 'a\nb' # note\n",
			"echo $'it\\'s' # note\n",
			"echo $\"a\" # note\n",
			"echo \"a \\\" b\" # note\n",
			"echo \"$(echo \"b\")\" # note\n",
			"echo \"${a:-\"b\"}\" # note\n",
			"echo \"${a:-it's}\" # note\n",
			"echo \"${a[0]:-it's}\" # note\n",
			"echo \"${a#'}'}\" # note\n",
			"echo \"${!a%'\"'}\" # note\n",
			"echo \"${@#'}'}\" # note\n",
			"echo ${a:-'}'} # note\n",
			"echo \"$'\" # note\n",
			"echo don't # note\n",
		],
	);
}

#[test]
fn bash_finds_a_comment_inside_a_substitution() {
	assert_refused(
		&NoComment,
		"a.bash",
		&[
			"echo \"$(echo hi # note\n)\"\n",
			"echo `echo hi # note`\n",
			"echo \"`echo hi # note`\"\n",
			"diff <(echo hi # note\n) b\n",
		],
	);
	assert_accepted(&NoComment, "a.bash", &["echo `echo a # TODO: b` '#c'\n"]);
}

#[test]
fn bash_accepts_a_hash_inside_a_word() {
	assert_accepted(
		&NoComment,
		"a.bash",
		&[
			"#!/usr/bin/env bash\necho \"${#x}\" \"$#\"\n",
			"#!/usr/bin/env bash\necho \"$#\"\n",
			"echo it\\'s \"a # b\"\n",
			"echo $# ${#a} ${a#b} ${a##* } ${a/ #/b}\n",
			"echo a#b 'c # d' $'e # f'\n",
			"echo $((16#ff)) $(( 16 #a ))\n",
			"echo $(echo a)#b \\#c\n",
			"nix run .#check\n",
			"echo {#a,!#}\n",
			"[[ $a =~ ^( #|b)$ ]]\n",
			"[[ $a == @( #|b) ]]\n",
			"echo \"a\n# b\"\n",
		],
	);
}

#[test]
fn bash_accepts_a_hash_inside_a_here_document() {
	assert_accepted(
		&NoComment,
		"a.bash",
		&[
			"cat <<EOF\n# text\nEOF\n",
			"cat <<'EOF' >b\n# it's\nEOF\necho hi\n",
			"cat <<\\EOF\n# text\nEOF\n",
			"cat <<\"E F\"\n# text\nE F\n",
			"cat <<-EOF\n\t# text\n\tEOF\n",
			"cat <<A <<B\n# a\nA\n# b\nB\n",
			"a=$(cat <<EOF\n# it's (\nEOF\n)\n",
		],
	);
}

#[test]
fn bash_finds_a_comment_in_a_command_inside_a_here_document() {
	assert_eq!(
		report(
			&NoComment,
			"a.bash",
			"cat <<A <<B\n\" # it's $(echo a # note\n)\nA\n`echo b # note`\nB\n# note\n"
		),
		["2:19: comment", "5:9: comment", "7:1: comment"]
	);
	assert_accepted(
		&NoComment,
		"a.bash",
		&[
			"cat <<'EOF'\n$(echo a # b\n)\nEOF\n",
			"cat <<\\EOF\n$(echo a # b\n)\nEOF\n",
			"cat <<EOF\n\\$(echo a # b\n)\nEOF\n",
		],
	);
}

#[test]
fn bash_finds_a_comment_after_a_here_document() {
	assert_eq!(
		report(
			&NoComment,
			"a.bash",
			"cat <<EOF # note\n# text\nEOF\n# note\n"
		),
		["1:11: comment", "4:1: comment"]
	);
	assert_refused(
		&NoComment,
		"a.bash",
		&[
			"cat <<EOF\n\tEOF\n# note\n",
			"cat <<<EOF\n# note\nEOF\n",
			"((a = 1 << 2))\n# note\n2\n",
			"echo $((1 << (2 + 1)))\n# note\n",
			"cat <<EOF\n# text\nEOF\n# note\n",
		],
	);
}

#[test]
fn bash_reads_a_case_pattern_inside_a_substitution() {
	assert_eq!(
		report(
			&NoComment,
			"a.bash",
			"a=\"$(case b in\nb) echo \"c # d\" ;; # note\nesac)\" # note\n"
		),
		["2:20: comment", "3:8: comment"]
	);
	assert_accepted(
		&NoComment,
		"a.bash",
		&["a=\"$(if true; then case b in (b) echo c ;; esac; fi) # d\"\n"],
	);
}

#[test]
fn bash_reads_a_double_parenthesis_that_holds_commands() {
	assert_eq!(
		report(
			&NoComment,
			"a.bash",
			"((echo a # note\n); echo b)# note\necho $((echo a # note\n); echo b)#c\n"
		),
		["1:10: comment", "2:11: comment", "3:16: comment"]
	);
	assert_refused(
		&NoComment,
		"a.bash",
		&[
			"diff <((echo a # note\n)) b\n",
			"$(( $(echo 1 # note\n) ); echo a)\n",
		],
	);
	assert_accepted(&NoComment, "a.bash", &["echo $(( (1 + 2) * 16#ff ))\n"]);
}

#[test]
fn bash_leaves_a_misread_arithmetic_or_pattern() {
	assert_refused(
		&NoComment,
		"a.bash",
		&[
			"((echo a); echo b) # note\n",
			"$((echo a); echo b) # note\n",
			"[[ $a =~ (b\n# note\n",
			"[[ $a =~ b) ]] # note\n",
			"echo )\n# note\n",
		],
	);
}

#[test]
fn bash_finds_a_comment_where_a_regex_should_begin() {
	assert_refused(&NoComment, "a.bash", &["echo =~ # note\n"]);
}

#[test]
fn bash_queues_a_here_document_once_when_it_reads_a_command_again() {
	assert_eq!(
		report(
			&NoComment,
			"a.bash",
			"echo $(( $(cat <<A) ); echo b)\ntext\nA\n# note\ncat <<A\ntext\nA\n"
		),
		["4:1: comment"]
	);
}
