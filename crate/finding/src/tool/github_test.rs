use crate::Parser;
use crate::test_support::{parse_stdout, view};

#[test]
fn annotation_of_real_tools() {
	let stdout = b"::error file=.github/workflows/v.yml,line=8,title=template-injection::v.yml:8: code injection via template expansion\n\
		::warning file=t.md,line=3,col=1,endLine=5,endColumn=1,title=MD012::Multiple consecutive blank lines (3 found, 1 allowed)\n\
		::error title=ruff (F401),file=/repo/a.py,line=1,col=8,endLine=1::a.py:1:8: F401 `os` imported but unused%0A  help: Remove it: 50%25\n\
		::notice file=a%2Cb.py,title=Odd words here::see it\n\
		::error::no file\n\
		::group::Install\n::endgroup::\n";
	assert_eq!(
		view(&parse_stdout(&Parser::Github, stdout)),
		[
			"error .github/workflows/v.yml:8 code injection via template expansion [template-injection]",
			"warning t.md:3:1 Multiple consecutive blank lines (3 found, 1 allowed) [MD012]",
			"error /repo/a.py:1:8 `os` imported but unused [F401]\n  help: Remove it: 50%",
			"info a,b.py Odd words here: see it [-]",
			"error  no file [-]",
		]
	);
}
