#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Frame {
	Arithmetic { depth: usize, opening: usize },
	Backtick(Command),
	HeredocBody,
	Parameter { literal_quote: bool },
	Paren(Command),
	Pattern { depth: usize, group: bool },
	Quoted,
	Substitution(Command),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Command {
	pub case_depth: usize,
}
