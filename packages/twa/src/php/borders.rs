use super::clean_calls::CleanWith;
use super::functions::Name;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::function_like::FunctionLikeMetadata;

#[derive(Clone, Copy)]
pub struct Borders {
    pub is_closed: fn(&str) -> bool,
    pub keeps_the_result: fn(&FunctionLikeMetadata) -> bool,
    pub runs_elsewhere: fn(&ClassLikeMetadata) -> bool,
    pub clean_functions: &'static [&'static str],
    pub clean_with: fn(&str) -> Option<CleanWith>,
    pub methods_of_start: fn(&CodebaseMetadata) -> Vec<Name>,
}
