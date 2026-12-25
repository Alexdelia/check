use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rewrite::FileChange;
use tree::{Git, GitError, StagedFile};

use crate::line_end::{has_crlf, is_wholly_crlf, with_crlf, with_lf};

pub(crate) struct CheckoutLineEnd<'call> {
	pub git: &'call Git<'call>,
	pub index_file: Option<&'call Path>,
	pub is_index_repair: bool,
}

impl CheckoutLineEnd<'_> {
	pub(crate) fn applied(
		&self,
		change_list: Vec<FileChange>,
	) -> Result<Vec<FileChange>, GitError> {
		let free_set = self.free_set(&change_list)?;
		if free_set.is_empty() {
			return Ok(change_list);
		}
		let crlf_set = self.crlf_set(&change_list, &free_set)?;
		Ok(change_list
			.into_iter()
			.map(|change| {
				if crlf_set.contains(&change.path) {
					FileChange {
						content: with_crlf(&change.content),
						..change
					}
				} else {
					change
				}
			})
			.filter(|change| change.content != change.judged)
			.collect())
	}

	fn crlf_set(
		&self,
		change_list: &[FileChange],
		free_set: &BTreeSet<PathBuf>,
	) -> Result<BTreeSet<PathBuf>, GitError> {
		let (kept_list, asked_list): (Vec<&FileChange>, Vec<&FileChange>) = change_list
			.iter()
			.filter(|change| free_set.contains(&change.path))
			.partition(|change| {
				is_wholly_crlf(&change.judged)
					&& (self.is_index_repair || has_crlf(&change.content))
			});
		let file_list: Vec<StagedFile> = asked_list
			.iter()
			.map(|change| file(change, change.content.clone()))
			.collect();
		let form_list = self.git.checkout_form(self.index_file, &file_list)?;
		let checked_out = asked_list
			.into_iter()
			.zip(form_list)
			.filter(|(change, form)| has_crlf(form) && *form == with_crlf(&change.content))
			.map(|(change, _)| change);
		Ok(kept_list
			.into_iter()
			.chain(checked_out)
			.map(|change| change.path.clone())
			.collect())
	}

	fn free_set(&self, change_list: &[FileChange]) -> Result<BTreeSet<PathBuf>, GitError> {
		let (judged_list, plain_list): (Vec<StagedFile>, Vec<StagedFile>) = change_list
			.iter()
			.filter(|change| has_crlf(&change.judged))
			.map(|change| {
				(
					file(change, change.judged.clone()),
					file(change, with_lf(&change.judged)),
				)
			})
			.unzip();
		let judged_id_list = self.git.clean_id_list(&judged_list)?;
		let plain_id_list = self.git.clean_id_list(&plain_list)?;
		Ok(judged_list
			.into_iter()
			.zip(judged_id_list.into_iter().zip(plain_id_list))
			.filter(|(_, (judged, plain))| judged == plain)
			.map(|(known, _)| known.path)
			.collect())
	}
}

fn file(change: &FileChange, content: Vec<u8>) -> StagedFile {
	StagedFile {
		content,
		is_executable: false,
		path: change.path.clone(),
	}
}
