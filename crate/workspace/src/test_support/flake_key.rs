use setting::{NixSource, ShellSetting, ShellSource};
use tree::WorktreeListing;

use super::plain_folder::{PlainFolder, disk_view};
use crate::shell_origin::shell_origin;
use crate::shell_source::shell_key;

pub(crate) fn flake_setting(attribute: Option<&str>) -> ShellSetting {
	ShellSetting {
		source: Some(ShellSource::Nix(NixSource {
			attribute: attribute.map(str::to_owned),
			file: None,
		})),
		..ShellSetting::default()
	}
}

pub(crate) fn listed_key(
	place: &PlainFolder,
	setting: &ShellSetting,
	listing: &WorktreeListing,
) -> String {
	let root = place.root();
	let view = disk_view(&root, listing);
	let origin = shell_origin(&view, setting).unwrap();
	shell_key(&view, setting, origin, &[]).unwrap()
}
