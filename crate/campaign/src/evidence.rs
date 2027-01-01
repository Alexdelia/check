use std::fs;
use std::path::Path;

use crate::record::StepRecord;
use crate::trouble::{Attempt, OnDisk as _};

fn file_name(name: &str) -> String {
	name.replace('/', "_")
}

pub(crate) fn kept(record_folder: &Path, record: &StepRecord) -> Attempt<()> {
	if record.difference.is_empty() {
		return Ok(());
	}
	let folder = record_folder.join(record.step.number.to_string());
	fs::create_dir_all(&folder).at("make", &folder)?;
	write(&folder.join("answer.txt"), &record.answer.raw)?;
	for (index, answer) in record.disturbed.iter().enumerate() {
		write(&folder.join(format!("disturbed.{index}.txt")), &answer.raw)?;
	}
	for check in &record.answer.check {
		if !check.log_text.is_empty() {
			let name = file_name(&check.name);
			write(&folder.join(format!("{name}.log.txt")), &check.log_text)?;
		}
	}
	for (check, end) in &record.truth {
		let name = file_name(check);
		write(&folder.join(format!("{name}.plain.txt")), &end.raw)?;
	}
	Ok(())
}

fn write(path: &Path, text: &str) -> Attempt<()> {
	fs::write(path, text).at("write", path)
}
