#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GitErrorKind {
	Program,
	Repository,
	Usage,
}
