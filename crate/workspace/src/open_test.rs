use std::path::PathBuf;

use crate::test_support::PlainFolder;
use crate::{BaseRule, OpenErrorKind, OpenRequest, Opening, ShellState, Target, Workspace};

const SETTING: &str = "[check.a]\ncommand = [\"true\"]\n";

const fn assert_shared<Shared>(_shared: &Shared)
where
	Shared: Send + Sync + 'static,
{
}

fn ready(place: &PlainFolder, target: Target) -> Workspace {
	let request = OpenRequest {
		target,
		..OpenRequest::default()
	};
	match place.open(&request).unwrap() {
		Opening::Pinned(program) => panic!("{program:?}"),
		Opening::Ready(workspace) => *workspace,
	}
}

#[test]
fn workspace_can_be_shared_between_threads() {
	let place = PlainFolder::new(&[("check.toml", SETTING)]);
	let workspace = ready(&place, Target::Worktree);

	assert_shared(&workspace);
	assert_eq!(workspace.shell, ShellState::None);
	assert_eq!(workspace.root, place.root());
	assert!(workspace.view().is_disk);
	assert!(workspace.is_worktree());
}

#[test]
fn new_listing_shows_what_changed_since() {
	let place = PlainFolder::new(&[("check.toml", SETTING)]);
	let workspace = ready(&place, Target::Message("message".into()));
	place.write("new", "text");

	let listing = workspace.disk().unwrap();

	assert_eq!(listing.tree.difference(&workspace.listing.tree).len(), 1);
	let view = workspace.view_of(&listing, &workspace.root);
	assert_eq!(view.read("new".as_ref()).unwrap(), Some(b"text".to_vec()));
	let error = workspace.snapshot(&[PathBuf::from("new")]).unwrap_err();
	assert!(error.to_string().contains("not of the worktree"), "{error}");
}

#[test]
fn target_of_git_is_refused_without_git() {
	let place = PlainFolder::new(&[("check.toml", SETTING)]);
	for target in [Target::Commit("HEAD".to_owned()), Target::Index(None)] {
		for base in [
			BaseRule::Head,
			BaseRule::Remote,
			BaseRule::Revision("main".to_owned()),
		] {
			let error = place
				.open(&OpenRequest {
					base,
					target: target.clone(),
					..OpenRequest::default()
				})
				.unwrap_err();
			assert_eq!(error.kind, OpenErrorKind::Usage);
			assert_eq!(error.to_string(), "no git repository here");
		}
	}
}

#[test]
fn base_needs_git() {
	let place = PlainFolder::new(&[("check.toml", SETTING)]);

	let error = place
		.open(&OpenRequest {
			base: BaseRule::Revision("main".to_owned()),
			..OpenRequest::default()
		})
		.unwrap_err();

	assert_eq!(error.kind, OpenErrorKind::Usage);
}
