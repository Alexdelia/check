#[derive(Clone, Copy, Debug)]
pub struct ToolOutput<'output> {
	pub stderr: &'output [u8],
	pub stdout: &'output [u8],
}
