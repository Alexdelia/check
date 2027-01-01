use crate::guess::collection::Collection;
use crate::guess::mention::{Mention, MentionForm, Weight};

#[derive(Default)]
pub(crate) struct MentionList<'run>(Vec<Mention<'run>>);

impl<'run> MentionList<'run> {
	pub(crate) fn add(&mut self, mention: Mention<'run>) -> usize {
		self.0.push(mention);
		self.0.len().saturating_sub(1)
	}

	pub(crate) fn finish(self, collection: &mut Collection) {
		for mention in self.of_weight(Weight::Bad) {
			add_bad(collection, mention);
		}
		for mention in self.of_weight(Weight::Plain) {
			if mention.line().is_some() {
				count_unknown_place(collection, mention);
			} else {
				collection.leave_out_path(mention.known);
			}
		}
	}

	pub(crate) fn lead(&mut self, position: usize) {
		if let Some(mention) = self.0.get_mut(position) {
			mention.is_leading = true;
		}
	}

	fn of_weight(&self, weight: Weight) -> impl Iterator<Item = &Mention<'run>> {
		self.0
			.iter()
			.filter(move |mention| mention.weight == weight)
	}
}

fn add_bad(collection: &mut Collection, mention: &Mention<'_>) {
	let path = mention.known.path;
	let finding = mention.finding();
	if collection.has_failure(path) {
		if mention.is_leading || collection.holds(path, &finding.message) {
			return;
		}
		if mention.form == MentionForm::Summary {
			count_unknown_place(collection, mention);
			return;
		}
	}
	if mention.form == MentionForm::Difference {
		collection.mark_partial();
	}
	collection.add(mention.known, finding);
}

fn count_unknown_place(collection: &mut Collection, mention: &Mention<'_>) {
	let line = mention.line();
	if line.is_some() && !collection.has_place(mention.known.path, line) {
		collection.leave_out();
	}
}
