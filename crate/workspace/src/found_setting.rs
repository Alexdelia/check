use std::path::Path;

use setting::Project;
use tree::WorktreeListing;

use crate::absent_setting::AbsentSetting;
use crate::disk_listing::plain_listing;
use crate::project_reader::{setting_text, unlisted_project};
use crate::setting_choice::SettingChoice;
use crate::target_tree::{known_commit, needed, tracked};
use crate::{OpenError, OpenRequest, ProjectPlace, SettingFile, SettingRequest, Target, View};

#[derive(Debug)]
pub struct FoundSetting {
	pub file: SettingFile,
	pub project: Project,
}

impl FoundSetting {
	pub fn file(
		place: &ProjectPlace,
		directory: &Path,
		request: &OpenRequest,
	) -> Result<SettingFile, OpenError> {
		let listing = stored_listing(place, &request.target)?;
		file_in(&listing, place, directory, request)
	}

	pub fn named_file(
		place: &ProjectPlace,
		directory: &Path,
		setting: &SettingRequest,
	) -> Result<SettingFile, OpenError> {
		SettingChoice {
			directory,
			request: &OpenRequest {
				setting: setting.clone(),
				..OpenRequest::default()
			},
			view: View::of(place, &WorktreeListing::default(), true),
		}
		.chosen()
		.map(|chosen| chosen.file)
	}

	pub fn read(
		place: &ProjectPlace,
		directory: &Path,
		request: &OpenRequest,
	) -> Result<Self, OpenError> {
		let listing = stored_listing(place, &request.target)?;
		let file = file_in(&listing, place, directory, request)?;
		let view = View::of(place, &listing, is_disk(&request.target));
		Ok(Self {
			project: unlisted_project(&view, &file.path)?,
			file,
		})
	}
}

fn file_in(
	listing: &WorktreeListing,
	place: &ProjectPlace,
	directory: &Path,
	request: &OpenRequest,
) -> Result<SettingFile, OpenError> {
	let is_disk = is_disk(&request.target);
	let view = View::of(place, listing, is_disk);
	let file = SettingChoice {
		directory,
		request,
		view,
	}
	.chosen()?
	.file;
	if !matches!(setting_text(&view, &file.path), Ok(None)) {
		return Ok(file);
	}
	let on_disk = if is_disk {
		Some(plain_listing(place.git.as_ref(), &place.root)?)
	} else {
		None
	};
	Err(AbsentSetting {
		file: &file,
		remembered: None,
		request,
		view: View::of(place, on_disk.as_ref().unwrap_or(listing), is_disk),
	}
	.error())
}

const fn is_disk(target: &Target) -> bool {
	matches!(target, Target::Message(_) | Target::Worktree)
}

fn stored_listing(place: &ProjectPlace, target: &Target) -> Result<WorktreeListing, OpenError> {
	let git = place.git.as_ref();
	Ok(match target {
		Target::Commit(revision) => {
			let repository = needed(git)?;
			tracked(repository.commit_tree(&known_commit(repository, revision)?)?)
		}
		Target::Index(file) => tracked(needed(git)?.index_tree(file.as_deref())?),
		Target::Message(_) | Target::Worktree => WorktreeListing::default(),
	})
}
