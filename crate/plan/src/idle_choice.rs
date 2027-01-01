use std::io;

use setting::Check;

use crate::idle_glob::idle_glob_list;
use crate::survey::Survey;
use crate::unit_folder::outside_unit_text;

pub(crate) fn idle_choice_list(check: &Check, survey: &Survey<'_>) -> io::Result<Vec<String>> {
	let mut warning_list = idle_glob_list(check, survey)?;
	warning_list.extend(outside_unit_text(check, survey));
	Ok(warning_list)
}
