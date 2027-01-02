use std::fs;
use std::io;
use std::path::Path;

use once::ContentHash;
use policy::{FileState, LineEnding};
use tree::{
	Conversion, EndingAttribute, EndingRule, Git, configured_value_list, ending_attribute_list,
};

use crate::check_survey::CheckSurvey;
use crate::file_state::Located;

const CARRIAGE_RETURN_NEWLINE: &[u8] = b"\r\n";
const CONVERTS: &str = r"^core\.autocrlf$";
const OFF: &[u8] = b"false";

pub(crate) fn ending_list(
	survey: &CheckSurvey<'_>,
	file_list: &[Located<'_>],
) -> io::Result<Vec<FileState>> {
	let view = &survey.survey.view;
	let Some(git) = view.git else {
		return Ok(vec![FileState::default(); file_list.len()]);
	};
	let path_list: Vec<&Path> = file_list.iter().map(|(_, file)| file.path).collect();
	let tree = (!view.is_disk).then_some(&view.listing.tree);
	let attribute_list = ending_attribute_list(git, tree, &path_list).map_err(io::Error::other)?;
	let converts_the_rest = view.is_disk && converts_by_setting(git, &attribute_list)?;
	let is_converted = |attribute: &EndingAttribute| {
		view.is_disk
			&& (attribute.conversion == Conversion::Always
				|| (attribute.conversion == Conversion::Configured && converts_the_rest))
	};
	Ok(path_list
		.iter()
		.zip(&attribute_list)
		.map(|(path, attribute)| FileState {
			disk_content: is_converted(attribute)
				.then(|| unlike_stored(&view.place.join(path)))
				.flatten(),
			ending: attribute.rule.map(|rule| match rule {
				EndingRule::CarriageReturnNewline => LineEnding::CarriageReturnNewline,
				EndingRule::Newline => LineEnding::Newline,
			}),
			..FileState::default()
		})
		.collect())
}

fn converts_by_setting(git: &Git<'_>, attribute_list: &[EndingAttribute]) -> io::Result<bool> {
	let asks = attribute_list
		.iter()
		.any(|attribute| attribute.conversion == Conversion::Configured);
	if !asks {
		return Ok(false);
	}
	let value_list = configured_value_list(git, CONVERTS, &[]).map_err(io::Error::other)?;
	Ok(value_list.last().is_some_and(|(_, value)| value != OFF))
}

fn unlike_stored(place: &Path) -> Option<String> {
	let content = fs::read(place).ok()?;
	content
		.windows(CARRIAGE_RETURN_NEWLINE.len())
		.any(|pair| pair == CARRIAGE_RETURN_NEWLINE)
		.then(|| ContentHash::of(&content).to_string())
}
