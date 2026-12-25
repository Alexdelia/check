use crate::init::drafted;
use crate::test_support::sample_repository::SampleRepository;

pub(crate) const SOURCE: &str = ".pre-commit-config.yaml";

#[derive(Debug)]
pub(crate) struct Translated {
	pub missing_list: Vec<String>,
	pub note_list: Vec<String>,
	pub stand_in_list: Vec<String>,
	pub text: String,
}

pub(crate) fn translated(
	hook_text: &str,
	file_list: &[(&str, &str)],
	program_list: &[&str],
) -> Translated {
	let source = format!("repos:\n- repo: local\n  hooks:\n{hook_text}");
	let whole = [file_list, &[(SOURCE, source.as_str())]].concat();
	let sample = SampleRepository::new(&whole, program_list);
	let (draft, _) = drafted(&sample.view);
	Translated {
		missing_list: draft
			.missing_list
			.iter()
			.map(|missing| missing.check.name.clone())
			.collect(),
		note_list: draft
			.note_list
			.iter()
			.map(|note| {
				format!(
					"{subject}: {text}",
					subject = note.subject,
					text = note.text
				)
			})
			.collect(),
		stand_in_list: draft.stand_in_list.clone(),
		text: draft.text(),
	}
}

pub(crate) fn translated_entry(
	entry: &str,
	file_list: &[(&str, &str)],
	program_list: &[&str],
) -> Translated {
	translated(
		&format!(
			"  - id: hook\n    language: system\n    pass_filenames: false\n    entry: {entry:?}\n"
		),
		file_list,
		program_list,
	)
}
