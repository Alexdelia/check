mod absent_file;
mod batch_key;
#[cfg(test)]
mod batch_key_test;
mod cargo_unit;
#[cfg(test)]
mod cargo_unit_test;
mod check;
mod check_builder;
#[cfg(test)]
mod check_builder_test;
mod check_key;
mod check_name;
#[cfg(test)]
mod check_name_test;
mod check_table;
mod check_value;
mod closed_preset;
#[cfg(test)]
mod closed_preset_test;
mod closest;
#[cfg(test)]
mod closest_test;
mod common_folder;
#[cfg(test)]
mod common_folder_test;
mod config_name;
#[cfg(test)]
mod config_name_test;
mod config_table;
mod decided_variable;
#[cfg(test)]
mod decided_variable_test;
mod definition;
#[cfg(test)]
mod definition_test;
mod duration_text;
#[cfg(test)]
mod duration_text_test;
mod entry;
#[cfg(test)]
mod exclusion_test;
mod file_rule;
#[cfg(test)]
mod file_rule_test;
mod folder_choice;
#[cfg(test)]
mod folder_choice_test;
mod formatted_source;
#[cfg(test)]
mod formatted_source_test;
mod glob_alternative;
mod glob_cache;
mod glob_scan;
mod glob_text;
#[cfg(test)]
mod glob_text_test;
mod gone_key;
mod graph;
mod idle_exclude;
mod idle_folder;
#[cfg(test)]
mod idle_folder_test;
mod idle_input;
mod initial_config;
mod initial_file;
#[cfg(test)]
mod initial_file_test;
mod input_key;
#[cfg(test)]
mod input_key_test;
mod input_line;
#[cfg(test)]
mod input_line_test;
mod input_value;
mod key;
mod key_list;
mod key_path;
#[cfg(test)]
mod key_path_test;
mod kind;
mod left_out;
mod lenient_shell;
#[cfg(test)]
mod lenient_shell_test;
mod letter_set;
mod listed_source;
mod listing;
mod load;
#[cfg(test)]
mod load_test;
mod lost_folder;
#[cfg(test)]
mod lost_folder_test;
mod manifest;
#[cfg(test)]
mod marked_preset_test;
mod merged;
mod name_pattern;
mod named_path;
#[cfg(test)]
mod named_path_test;
mod nix_setting;
#[cfg(test)]
mod nix_setting_test;
mod origin;
mod origin_conflict;
#[cfg(test)]
mod origin_conflict_test;
mod outline_memory;
#[cfg(test)]
mod outline_memory_test;
mod own_glob;
#[cfg(test)]
mod own_glob_test;
mod package_edition;
mod package_target;
#[cfg(test)]
mod package_target_test;
mod parser_reader;
mod partial_exclude;
#[cfg(test)]
mod partial_exclude_test;
mod path_choice;
#[cfg(test)]
mod path_choice_test;
mod path_regex;
#[cfg(test)]
mod path_regex_test;
mod path_view;
mod pattern;
mod pattern_set;
#[cfg(test)]
mod pattern_test;
mod place;
mod placeholder;
#[cfg(test)]
mod placeholder_test;
mod preset;
mod preset_kind;
#[cfg(test)]
mod preset_kind_test;
mod preset_schema;
mod preset_scope;
mod preset_sign;
mod preset_use;
mod program_choice;
#[cfg(test)]
mod program_choice_test;
mod project;
mod project_builder;
mod project_view;
mod python_regex;
mod reached_package;
#[cfg(test)]
mod reached_package_test;
#[cfg(test)]
mod readme_test;
#[cfg(test)]
mod refused_source_test;
mod regex_class;
mod regex_flag;
mod regex_letter;
mod regex_reader;
mod regex_repeat;
mod regex_search;
mod relative_path;
mod repeated_judge;
#[cfg(test)]
mod repeated_judge_test;
mod repo_path;
#[cfg(test)]
mod repo_path_test;
mod required_version;
#[cfg(test)]
mod required_version_test;
mod root_setting;
mod running_version;
#[cfg(test)]
mod sample_config_test;
mod scan_memory;
#[cfg(test)]
mod scan_memory_test;
mod schema;
#[cfg(test)]
mod schema_test;
mod script_glob;
mod selection;
#[cfg(test)]
mod selection_test;
mod setting_error;
#[cfg(test)]
mod setting_error_test;
#[cfg(test)]
mod setting_file_test;
mod shebang;
mod shell_setting;
mod shell_table;
#[cfg(test)]
mod shell_table_test;
mod source;
mod source_sign;
#[cfg(test)]
mod source_sign_test;
#[cfg(test)]
mod source_test;
mod stage;
mod subject;
mod taken_folder;
#[cfg(test)]
mod taken_folder_test;
mod target_kind;
mod taskless_text;
#[cfg(test)]
mod taskless_text_test;
#[cfg(test)]
mod test_support;
mod tool_kind;
#[cfg(test)]
mod tool_kind_test;
mod unit_rule;
mod value_kind;
mod value_reader;
mod value_schema;
mod work_folder;
mod workspace_member;

pub use absent_file::AbsentFile;
pub use check::{CacheRule, Check, OwnGlob, Promise, UnitFolder, UnitRule};
pub use closed_preset::is_closed;
pub use closest::closest;
pub use config_name::ConfigName;
pub use file_rule::FileRule;
pub use initial_file::initial_file;
pub use key::{Key, KeyPlace};
pub use key_list::KEY_LIST;
pub use kind::{
	ArgvGroup, CommandGroup, CoverageRule, FileArgument, Kind, TestRule, ToolCommand, ToolFormat,
};
pub use left_out::LeftOut;
pub use lenient_shell::lenient_shell;
pub use letter_set::LetterSet;
pub use listing::Listing;
pub use load::{FILE_NAME, load, load_listed, load_view};
pub use nix_setting::NixSetting;
pub use own_glob::FILE_KEY;
pub use partial_exclude::PartialExclude;
pub use path_regex::PathRegex;
pub use pattern_set::PatternSet;
pub use preset::{
	FILE_PLACEHOLDER, Preset, PresetFile, PresetInput, PresetJudge, PresetReach, PresetRead,
	PresetUnit, ROOT_PLACEHOLDER, VARIANT_PLACEHOLDER, cargo_code, preset, preset_list,
	preset_name_list,
};
pub use program_choice::ProgramChoice;
pub use project::{HookSetting, Project};
pub use project_view::ProjectView;
pub use scan_memory::{ScanMemory, ScanQuestion, SourceQuestion};
pub use schema::{SCHEMA_URL, schema};
pub use setting_error::SettingError;
pub use shell_setting::{NixSource, ShellSetting, ShellSource};
pub use stage::Stage;
pub use subject::Subject;
pub use taskless_text::taskless_text;
pub use value_kind::ValueKind;
pub use work_folder::DirectoryRule;
