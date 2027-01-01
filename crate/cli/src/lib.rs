mod audit;
mod cache_command;
mod cache_place;
mod cache_sweep;
#[cfg(test)]
mod cache_sweep_test;
mod cached_repository;
mod check_candidate;
mod command;
#[cfg(test)]
mod command_test;
mod core_command;
mod dispatch;
mod doctor_listing;
mod doctor_probe;
mod duration_argument;
#[cfg(test)]
mod duration_argument_test;
mod environment_status;
mod failure;
mod failure_document;
mod folder_content;
mod hook_command;
mod hook_config;
mod housekeeping;
#[cfg(test)]
mod housekeeping_test;
mod init;
mod json_refusal;
#[cfg(test)]
mod json_refusal_test;
mod launched;
mod list_command;
mod machine;
mod main_entry;
#[cfg(test)]
mod main_entry_test;
mod misplaced_word;
#[cfg(test)]
mod misplaced_word_test;
mod prek_leftover;
mod process_host;
mod refused_option;
#[cfg(test)]
mod refused_option_test;
mod report_command;
mod run_argument;
mod run_command;
#[cfg(test)]
mod run_command_test;
mod schema_command;
mod screen;
mod shell_project;
#[cfg(test)]
mod shell_project_test;
mod snapshot_place;
#[cfg(test)]
mod snapshot_place_test;
mod stable_program;
#[cfg(test)]
mod stable_program_test;
mod standard_input;
mod table;
#[cfg(test)]
mod table_test;
mod target_runner;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod theme_test;
mod unknown_name;
#[cfg(test)]
mod unknown_name_test;
mod usage_error;
mod user_setting;
#[cfg(test)]
mod user_setting_test;
mod value_tip;
#[cfg(test)]
mod value_tip_test;
mod worktree_scope;

pub use main_entry::main_entry;
