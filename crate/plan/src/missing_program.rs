use environment::CheckEnvironment;

pub(crate) fn missing_program_list(environment: &CheckEnvironment) -> Vec<String> {
	environment
		.missing_list
		.iter()
		.filter(|name| !name.contains(setting::FILE_PLACEHOLDER))
		.cloned()
		.collect()
}
