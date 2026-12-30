mod ascii_only;
#[cfg(test)]
mod ascii_only_test;
mod binary;
#[cfg(test)]
mod binary_test;
mod byte_search;
#[cfg(test)]
mod byte_search_test;
mod commit_message;
#[cfg(test)]
mod commit_message_test;
mod expression;
#[cfg(test)]
mod expression_test;
mod file_name;
#[cfg(test)]
mod file_name_test;
mod file_size;
#[cfg(test)]
mod file_size_test;
mod final_newline;
#[cfg(test)]
mod final_newline_test;
mod large_file;
#[cfg(test)]
mod large_file_test;
mod line;
#[cfg(test)]
mod line_test;
mod locator;
#[cfg(test)]
mod locator_test;
mod merge_conflict;
#[cfg(test)]
mod merge_conflict_test;
mod no_comment;
mod no_lint_suppression;
#[cfg(test)]
mod no_lint_suppression_test;
mod no_node;
#[cfg(test)]
mod no_node_test;
mod no_unsafe;
#[cfg(test)]
mod no_unsafe_test;
mod policy;
#[cfg(test)]
mod policy_property_test;
#[cfg(test)]
mod policy_test;
mod private_key;
#[cfg(test)]
mod private_key_test;
mod prohibited_pattern;
#[cfg(test)]
mod prohibited_pattern_test;
mod syntax;
#[cfg(test)]
mod syntax_test;
#[cfg(test)]
mod test_support;
mod text_content;
#[cfg(test)]
mod text_content_test;
mod trailing_space;
#[cfg(test)]
mod trailing_space_test;
mod trait_set;
mod violation;
mod word;
#[cfg(test)]
mod word_test;

pub use binary::is_binary;
pub use expression::pattern_error;
pub use policy::{CommitMessage, Policy, ProhibitedPattern};
pub use text_content::is_plain_text;
