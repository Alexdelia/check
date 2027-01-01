use finding::Unread;
use verdict::Remark;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct UnreadRemark {
	known: Option<Unread>,
}

impl UnreadRemark {
	pub(crate) fn add(&mut self, unread: Option<Unread>) {
		self.known = match (self.known, unread) {
			(Some(known), Some(more)) => Some(Unread {
				count: known.count.saturating_add(more.count),
				has_error: known.has_error || more.has_error,
				parser: known.parser,
			}),
			(known, more) => known.or(more),
		};
	}

	pub(crate) fn remark(self, name: &str) -> Option<Remark> {
		let Unread {
			count,
			has_error,
			parser,
		} = self.known?;
		let noun = if count == 1 { "finding" } else { "findings" };
		let more = if has_error {
			""
		} else {
			", warning_fails = true"
		};
		Some(Remark {
			help: Some(format!(
				"[check.{name}] parser = \"{parser}\"{more} makes them count"
			)),
			message: format!("{name} passed, but its output holds {count} {noun}"),
		})
	}
}
