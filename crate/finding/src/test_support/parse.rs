use crate::{Parsed, Parser, ToolOutput};

pub(crate) fn parse_both(parser: &Parser, stdout: &[u8], stderr: &[u8]) -> Parsed {
	parser.parse(ToolOutput { stderr, stdout })
}

pub(crate) fn parse_stderr(parser: &Parser, stderr: &[u8]) -> Parsed {
	parse_both(parser, b"", stderr)
}

pub(crate) fn parse_stdout(parser: &Parser, stdout: &[u8]) -> Parsed {
	parse_both(parser, stdout, b"")
}
