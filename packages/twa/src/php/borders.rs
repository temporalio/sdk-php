use super::functions::Name;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::function_like::FunctionLikeMetadata;

#[derive(Clone, Copy)]
pub struct Borders {
    pub is_closed: fn(&str) -> bool,
    pub keeps_the_result: fn(&FunctionLikeMetadata) -> bool,
    pub runs_elsewhere: fn(&ClassLikeMetadata) -> bool,
    pub methods_of_start: fn(&CodebaseMetadata) -> Vec<Name>,
}
