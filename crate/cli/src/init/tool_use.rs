use setting::Stage;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ToolUse {
	pub env_list: Vec<(String, String)>,
	pub exclude_list: Vec<String>,
	pub file_list: Vec<String>,
	pub rewrites: bool,
	pub stage: Option<Stage>,
	pub subject: String,
	pub takes_file: bool,
	pub word_list: Vec<String>,
}
