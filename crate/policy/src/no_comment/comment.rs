#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CommentKind {
	Block,
	Docstring,
	Line,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Comment {
	pub end: usize,
	pub kind: CommentKind,
	pub start: usize,
}
