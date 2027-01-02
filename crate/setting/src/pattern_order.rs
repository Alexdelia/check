use crate::PatternSet;
use crate::glob_cache::GlobCache;
use crate::path_view::PathView;
use crate::pattern::pattern_list;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LastPattern {
	Names,
	TakesAway,
}

#[derive(Clone, Debug, Default)]
pub struct PatternOrder {
	stage_list: Vec<Stage>,
}

#[derive(Clone, Debug)]
struct Stage {
	effect: LastPattern,
	set: PatternSet,
}

impl PatternOrder {
	pub(crate) fn build(cache: &GlobCache, text_list: &[String]) -> Result<Self, String> {
		let stage_list = pattern_list(text_list)?
			.chunk_by(|one, next| one.negated == next.negated)
			.filter_map(|chunk| Some((chunk.first()?.negated, chunk)))
			.map(|(negated, chunk)| {
				Ok(Stage {
					effect: if negated {
						LastPattern::TakesAway
					} else {
						LastPattern::Names
					},
					set: PatternSet::build(cache, chunk)?,
				})
			})
			.collect::<Result<_, String>>()?;
		Ok(Self { stage_list })
	}

	pub(crate) fn last(&self, view: &PathView<'_>) -> Option<LastPattern> {
		self.stage_list
			.iter()
			.rev()
			.find(|stage| stage.set.covers(view))
			.map(|stage| stage.effect)
	}
}
