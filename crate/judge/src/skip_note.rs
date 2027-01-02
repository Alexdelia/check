use verdict::Remark;

#[derive(Debug, Default)]
pub(crate) struct SkipNote {
	first: Option<String>,
	run_count: usize,
	skipped_count: usize,
}

impl SkipNote {
	pub(crate) fn add(&mut self, skipped: Option<&str>) {
		self.run_count = self.run_count.saturating_add(1);
		if let Some(reason) = skipped {
			self.skipped_count = self.skipped_count.saturating_add(1);
			let _: &mut String = self.first.get_or_insert_with(|| reason.to_owned());
		}
	}

	const fn is_whole(&self) -> bool {
		self.skipped_count == self.run_count
	}

	pub(crate) fn note(&self) -> Option<String> {
		self.text().filter(|_| !self.is_whole())
	}

	pub(crate) fn remark(&self, name: &str) -> Option<Remark> {
		let text = self.text().filter(|_| self.is_whole())?;
		Some(Remark {
			help: None,
			message: format!("{name} ran no test: {text}"),
		})
	}

	fn text(&self) -> Option<String> {
		let reason = match self.first.as_deref()? {
			"" => String::new(),
			first => format!(", {first}"),
		};
		Some(match self.skipped_count.saturating_sub(1) {
			0 => format!("all skipped{reason}"),
			rest => format!("all skipped{reason} +{rest}"),
		})
	}
}
