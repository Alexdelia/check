use std::path::Path;

use crate::test_support::Repository;
use crate::{Conversion, EndingAttribute, EndingRule, ending_attribute_list};

const CRLF: Option<EndingRule> = Some(EndingRule::CarriageReturnNewline);
const LF: Option<EndingRule> = Some(EndingRule::Newline);
const CASE_LIST: [(&str, Conversion, Option<EndingRule>); 13] = [
	("a", Conversion::Configured, None),
	("a.auto", Conversion::Always, None),
	("a.bat", Conversion::Always, CRLF),
	("a.bin", Conversion::Never, None),
	("a.input", Conversion::Always, LF),
	("a.odd", Conversion::Configured, None),
	("a.old", Conversion::Never, None),
	("a.older", Conversion::Always, LF),
	("a.set", Conversion::Always, None),
	("a.sh", Conversion::Always, LF),
	("a.won", Conversion::Never, None),
	("s p\n.sh", Conversion::Always, LF),
	("sub/a.sh", Conversion::Always, CRLF),
];
const RULE: &str = "*.auto text=auto
*.bat eol=crlf
*.bin eol=crlf -text
*.input text=input
*.odd text=odd
*.old -crlf eol=crlf
*.older crlf=input
*.set crlf
*.sh text eol=lf
*.won crlf -text
";

#[test]
fn the_line_end_of_a_file_is_the_one_its_attributes_name() {
	let repository = Repository::new();
	repository.write(".gitattributes", RULE);
	repository.write("sub/.gitattributes", "*.sh eol=crlf\n");
	let path_list = CASE_LIST.map(|(name, _, _)| Path::new(name));
	let expected = CASE_LIST.map(|(_, conversion, rule)| EndingAttribute { conversion, rule });
	let git = repository.git();
	assert_eq!(
		ending_attribute_list(&git, None, &path_list).unwrap(),
		expected
	);

	repository.run(&["add", "."]);
	let tree = git.worktree_tree().unwrap().tree;
	repository.write(".gitattributes", "");
	repository.write("sub/.gitattributes", "");
	assert_eq!(
		ending_attribute_list(&git, Some(&tree), &path_list).unwrap(),
		expected
	);
	let unruled = ending_attribute_list(&git, None, &path_list).unwrap();
	assert!(
		unruled
			.iter()
			.all(|attribute| attribute.conversion == Conversion::Configured)
	);
}
