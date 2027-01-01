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
	pub fn output_text(&self) -> String {
		[&self.stdout, &self.stderr]
			.into_iter()
			.flat_map(|byte_list| {
				String::from_utf8_lossy(byte_list)
					.trim_end()
					.lines()
					.map(str::to_owned)
					.collect::<Vec<_>>()
			})
			.collect::<Vec<_>>()
			.join("\n")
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
