#[derive(Clone, Copy, Debug)]
pub(crate) struct Output<'text> {
	pub stderr: &'text str,
	pub stdout: &'text str,
}
