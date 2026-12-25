mod cargo_tool;
mod command_line;
#[cfg(test)]
mod command_line_test;
mod config_file;
#[cfg(test)]
mod config_file_test;
mod draft;
mod file_pattern;
#[cfg(test)]
mod file_pattern_test;
mod file_tag;
mod hook_translation;
#[cfg(test)]
mod hook_translation_test;
mod init_command;
mod init_notice;
mod known_hook;
mod own_check;
mod repository_view;
#[cfg(test)]
mod repository_view_test;
mod source_hook;
mod tool_key;
mod tool_rule;
mod tool_translation;
#[cfg(test)]
mod tool_translation_test;
mod tool_use;
mod treefmt;
#[cfg(test)]
mod treefmt_test;
mod yaml_block;
mod yaml_scalar;
mod yaml_text;
#[cfg(test)]
mod yaml_text_test;

pub(crate) use init_command::init_command;
#[cfg(test)]
pub(crate) use {init_command::drafted, repository_view::RepositoryView};
