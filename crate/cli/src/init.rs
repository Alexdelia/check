mod cargo_tool;
mod check_name;
mod command_line;
#[cfg(test)]
mod command_line_test;
mod config_file;
#[cfg(test)]
mod config_file_test;
mod draft;
mod file_choice;
#[cfg(test)]
mod file_choice_test;
mod file_tag;
#[cfg(test)]
mod file_tag_test;
mod hook_file;
#[cfg(test)]
mod hook_file_test;
mod hook_pattern;
#[cfg(test)]
mod hook_pattern_test;
mod hook_translation;
#[cfg(test)]
mod hook_translation_test;
mod hook_type;
mod init_command;
mod init_notice;
#[cfg(test)]
mod kept_hook_test;
mod known_hook;
mod later_name;
#[cfg(test)]
mod later_name_test;
mod own_check;
mod preset_file;
#[cfg(test)]
mod preset_file_test;
mod repository_view;
#[cfg(test)]
mod repository_view_test;
mod runner;
#[cfg(test)]
mod runner_test;
mod shell_text;
mod source_file;
#[cfg(test)]
mod source_file_test;
mod source_hook;
mod tag_extension;
mod tag_name;
mod text_pattern;
#[cfg(test)]
mod text_pattern_test;
mod tool_key;
mod tool_rule;
mod tool_translation;
#[cfg(test)]
mod tool_translation_test;
mod tool_use;
mod treefmt;
#[cfg(test)]
mod treefmt_test;
mod unjudged_file;
#[cfg(test)]
mod unjudged_file_test;
mod writer;
mod writer_setting;
#[cfg(test)]
mod writer_test;
mod yaml_key;

pub(crate) use init_command::init_command;
#[cfg(test)]
pub(crate) use {
	draft::{Draft, MissingCheck, Note},
	init_command::drafted,
	repository_view::RepositoryView,
	source_file::SourceFile,
};
