#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Captured {
	pub code: Option<i32>,
	pub stderr: Vec<u8>,
	pub stdout: Vec<u8>,
}

impl Captured {
	#[must_use]
	pub fn error_text(&self) -> String {
		String::from_utf8_lossy(&self.stderr).trim().to_owned()
	}

	#[must_use]
	pub fn passed(&self) -> bool {
		self.code == Some(0)
	}

	#[must_use]
	pub fn text(&self) -> String {
		String::from_utf8_lossy(&self.stdout).trim().to_owned()
	}
}
