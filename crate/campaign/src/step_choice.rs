use std::fs;
use std::path::{Path, PathBuf};

use crate::change::{Change, Manner, write};
use crate::mutant::{MutantKind, mutant};
use crate::path_choice::{added, mode_changed, moved, removed, touched};
use crate::random::Random;
use crate::step::StepKind;
use crate::tree_state::{FileKind, FileState};
use crate::trouble::{Attempt, OnDisk as _, Trouble};
use crate::walk::Walk;

const FILE_ATTEMPT_COUNT: usize = 12;

#[derive(Clone, Debug)]
pub(crate) struct Chosen {
	pub change_list: Vec<Change>,
	pub kind: StepKind,
	pub note: Option<String>,
	pub what: String,
}

pub(crate) struct StepChoice<'run> {
	pub source_list: Vec<PathBuf>,
	pub walk: &'run Walk<'run>,
}

impl Chosen {
	pub(crate) const fn new(kind: StepKind, what: String, change_list: Vec<Change>) -> Self {
		Self {
			change_list,
			kind,
			note: None,
			what,
		}
	}
}

impl<'run> StepChoice<'run> {
	fn by_hand(&self, random: &mut Random) -> Attempt<Option<Chosen>> {
		let Some(edit) = random.choice(self.walk.hand_edit_list) else {
			return Ok(None);
		};
		let what = format!("{name}: {tries}", name = edit.name, tries = edit.tries);
		Ok(edit
			.change_list(&self.walk.git)?
			.map(|change_list| Chosen::new(StepKind::ByHand, what, change_list)))
	}

	pub(crate) fn chosen(&self, random: &mut Random) -> Attempt<Chosen> {
		let kind = random
			.weighted(&self.weight_list())
			.copied()
			.unwrap_or(StepKind::Mutant);
		let found = match kind {
			StepKind::Add => added(self, random),
			StepKind::ByHand => self.by_hand(random),
			StepKind::Editor => self.edited(StepKind::Editor, random),
			StepKind::Ignored => Ok(self.ignored(random)),
			StepKind::Mode => mode_changed(self, random),
			StepKind::Move => Ok(moved(self, random)),
			StepKind::Mutant => self.mutant(random),
			StepKind::NextCommit => Ok(self.next_commit()),
			StepKind::Remove => Ok(removed(self, random)),
			StepKind::Start => Ok(None),
			StepKind::SameSize => self.edited(StepKind::SameSize, random),
			StepKind::Several => self.several(random),
			StepKind::Touch => Ok(touched(self, random)),
			StepKind::Undo(_) => Ok(Some(self.undone(random))),
			StepKind::UndoAll => Ok(Some(Chosen::new(
				StepKind::UndoAll,
				"every edit since the commit".to_owned(),
				self.walk.undo_stack.undo_all(),
			))),
			StepKind::Visit => Ok(self.visited(random)),
		}?;
		if let Some(chosen) = found {
			return Ok(chosen);
		}
		let instead = self.mutant(random)?.ok_or_else(|| {
			Trouble::Plan("no file of `source` can be changed any more".to_owned())
		})?;
		Ok(Chosen {
			note: Some(format!("no `{kind}` possible here", kind = kind.text())),
			..instead
		})
	}

	fn edited(&self, kind: StepKind, random: &mut Random) -> Attempt<Option<Chosen>> {
		let (mutant_kind, manner) = if kind == StepKind::SameSize {
			(MutantKind::SameSize, Manner::KeepTime)
		} else if kind == StepKind::Editor {
			(MutantKind::Any, Manner::Rename)
		} else {
			(MutantKind::Any, Manner::InPlace)
		};
		for _ in 0..FILE_ATTEMPT_COUNT {
			let Some(path) = random.choice(&self.source_list) else {
				return Ok(None);
			};
			let full = self.full(path);
			let Ok(text) = String::from_utf8(fs::read(&full).at("read", &full)?) else {
				continue;
			};
			if let Some(found) = mutant(&text, mutant_kind, random) {
				let what = format!("{path}, {what}", path = path.display(), what = found.what);
				return Ok(Some(Chosen::new(
					kind,
					what,
					vec![write(path, found.content.into_bytes(), manner)],
				)));
			}
		}
		Ok(None)
	}

	pub(crate) fn full(&self, path: &Path) -> PathBuf {
		self.walk.git.place.repository().join(path)
	}

	fn ignored(&self, random: &mut Random) -> Option<Chosen> {
		let input = random.choice(&self.walk.plan.ignored)?;
		let changed = format!(
			"{text}\n# {salt}\n",
			salt = random.below(1000),
			text = input.text
		);
		let text = random.choice(&input.variant).unwrap_or(&changed);
		let known = fs::read(self.full(&input.path)).ok();
		let content = if known.as_deref() == Some(text.as_bytes()) {
			&input.text
		} else {
			text
		};
		Some(Chosen::new(
			StepKind::Ignored,
			input.path.display().to_string(),
			vec![write(
				&input.path,
				content.clone().into_bytes(),
				Manner::InPlace,
			)],
		))
	}

	pub(crate) fn mutant(&self, random: &mut Random) -> Attempt<Option<Chosen>> {
		self.edited(StepKind::Mutant, random)
	}

	pub(crate) fn new(walk: &'run Walk<'run>) -> Attempt<Self> {
		let pathspec_list: Vec<String> = walk
			.plan
			.source
			.iter()
			.map(|pattern| {
				pattern.strip_prefix('!').map_or_else(
					|| format!(":(glob){pattern}"),
					|rest| format!(":(exclude,glob){rest}"),
				)
			})
			.collect();
		let argument_list: Vec<&str> = [
			"ls-files",
			"-z",
			"--cached",
			"--others",
			"--exclude-standard",
			"--deduplicate",
			"--",
		]
		.into_iter()
		.chain(pathspec_list.iter().map(String::as_str))
		.collect();
		let base = walk.git.place.repository();
		let mut source_list = Vec::new();
		for path in walk.git.path_list(&argument_list)? {
			let is_file = FileState::read(&base.join(&path))?
				.is_some_and(|state| state.kind == FileKind::File);
			if is_file {
				source_list.push(path);
			}
		}
		source_list.sort_unstable();
		Ok(Self { source_list, walk })
	}

	fn next_commit(&self) -> Option<Chosen> {
		let id = self
			.walk
			.commit_list
			.get(self.walk.position.checked_add(1)?)?;
		Some(Chosen::new(
			StepKind::NextCommit,
			id.chars().take(12).collect(),
			vec![Change::Commit(id.clone())],
		))
	}

	fn several(&self, random: &mut Random) -> Attempt<Option<Chosen>> {
		let count = random.below(4).saturating_add(2);
		let mut change_list: Vec<Change> = Vec::new();
		let mut what_list = Vec::new();
		for _ in 0..count {
			let Some(found) = self.mutant(random)? else {
				continue;
			};
			let is_new = found
				.change_list
				.iter()
				.flat_map(Change::path_list)
				.all(|path| {
					!change_list
						.iter()
						.any(|known| known.path_list().contains(&path))
				});
			if is_new {
				change_list.extend(found.change_list);
				what_list.push(found.what);
			}
		}
		Ok((!change_list.is_empty())
			.then(|| Chosen::new(StepKind::Several, what_list.join("; "), change_list)))
	}

	fn undone(&self, random: &mut Random) -> Chosen {
		let index = random.below(self.walk.undo_stack.count());
		let change_list = self.walk.undo_stack.undo(index);
		let what = change_list
			.iter()
			.flat_map(Change::path_list)
			.map(|path| path.display().to_string())
			.collect::<Vec<_>>()
			.join(", ");
		Chosen::new(StepKind::Undo(index), what, change_list)
	}

	fn visited(&self, random: &mut Random) -> Option<Chosen> {
		let id = random.choice(self.walk.commit_list)?;
		Some(Chosen::new(
			StepKind::Visit,
			id.chars().take(12).collect(),
			vec![Change::Visit(id.clone())],
		))
	}

	fn weight_list(&self) -> Vec<(usize, StepKind)> {
		let undo_count = self.walk.undo_stack.count();
		vec![
			(30, StepKind::Mutant),
			(undo_count.saturating_mul(20), StepKind::Undo(0)),
			(undo_count.saturating_mul(12), StepKind::UndoAll),
			(6, StepKind::Several),
			(8, StepKind::NextCommit),
			(3, StepKind::Visit),
			(4, StepKind::Add),
			(5, StepKind::Move),
			(3, StepKind::Remove),
			(3, StepKind::Mode),
			(
				if self.walk.plan.ignored.is_empty() {
					0
				} else {
					4
				},
				StepKind::Ignored,
			),
			(6, StepKind::SameSize),
			(3, StepKind::Touch),
			(
				if self.walk.hand_edit_list.is_empty() {
					0
				} else {
					10
				},
				StepKind::ByHand,
			),
			(6, StepKind::Editor),
		]
	}
}
