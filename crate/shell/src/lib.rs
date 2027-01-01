#[cfg(test)]
mod asked_env_test;
mod attempt;
#[cfg(test)]
mod attempt_test;
#[cfg(test)]
mod blocked_folder_test;
mod bookkeeping;
#[cfg(test)]
mod bookkeeping_test;
mod build_env;
#[cfg(test)]
mod build_env_test;
mod build_failure;
#[cfg(test)]
mod build_failure_test;
mod builder_noise;
#[cfg(test)]
mod builder_noise_test;
mod cached_env;
#[cfg(test)]
mod cached_env_test;
mod caller_env;
#[cfg(test)]
mod caller_env_test;
mod command_change;
#[cfg(test)]
mod command_change_test;
mod command_error;
#[cfg(test)]
mod command_error_test;
mod command_variable;
#[cfg(test)]
mod command_variable_test;
mod environment_word;
#[cfg(test)]
mod environment_word_test;
mod flake_attribute;
#[cfg(test)]
mod flake_attribute_test;
mod git_folder;
#[cfg(test)]
mod git_folder_test;
mod git_setting;
#[cfg(test)]
mod git_setting_test;
mod handed_env;
mod handed_path;
#[cfg(test)]
mod handed_path_test;
mod inherited_env;
#[cfg(test)]
mod inherited_env_test;
mod key_file;
#[cfg(test)]
mod key_file_test;
mod known_path;
#[cfg(test)]
mod known_path_test;
mod literal;
#[cfg(test)]
mod literal_test;
mod nix_trace;
#[cfg(test)]
mod nix_trace_test;
mod older_key;
#[cfg(test)]
mod older_key_test;
mod output_search_path;
#[cfg(test)]
mod output_search_path_test;
mod path_boundary;
#[cfg(test)]
mod path_boundary_test;
mod place;
mod printed_env;
#[cfg(test)]
mod printed_env_test;
mod random_seed;
#[cfg(test)]
mod random_seed_test;
mod rebased;
#[cfg(test)]
mod rebased_test;
mod recent_use;
#[cfg(test)]
mod recent_use_test;
mod search_path;
#[cfg(test)]
mod search_path_test;
mod shell_build;
mod shell_call;
#[cfg(test)]
mod shell_call_test;
mod shell_change;
#[cfg(test)]
mod shell_change_test;
mod shell_env;
mod shell_error;
#[cfg(test)]
mod shell_error_test;
mod shell_place;
#[cfg(test)]
mod shell_place_test;
mod shell_request;
mod shell_slot;
#[cfg(test)]
mod shell_slot_test;
mod spelling;
#[cfg(test)]
mod spelling_test;
mod store_path;
#[cfg(test)]
mod store_path_test;
mod stored_env;
#[cfg(test)]
mod stored_env_test;
mod template;
#[cfg(test)]
mod template_test;
#[cfg(test)]
mod test_support;
mod work_folder;
#[cfg(test)]
mod work_folder_test;

pub use bookkeeping::is_bookkeeping;
pub use build_env::build_env;
pub use cached_env::cached_env;
pub use caller_env::has_nix;
pub use command_error::{command_name, told_line};
pub use command_variable::is_of_program;
pub use environment_word::environment_word;
pub use inherited_env::inherited_env;
pub use literal::Literal;
pub use shell_env::ShellEnv;
pub use shell_error::ShellError;
pub use shell_place::ShellPlace;
pub use shell_request::{ShellOrigin, ShellRequest};
