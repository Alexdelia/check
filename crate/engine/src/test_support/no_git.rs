use std::io;

use capture::{Call, Capture, Captured};

const NO_REPOSITORY: i32 = 128;

#[derive(Clone, Copy, Debug)]
pub(crate) struct NoGit;

impl Capture for NoGit {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		if call
			.argv()
			.first()
			.is_none_or(|program| program.to_str() != Some("git"))
		{
			return Err(io::Error::other("only git is known here"));
		}
		Ok(Captured {
			code: Some(NO_REPOSITORY),
			stderr: b"fatal: not a git repository (or any of the parent directories): .git\n"
				.to_vec(),
			stdout: Vec::new(),
		})
	}
}
