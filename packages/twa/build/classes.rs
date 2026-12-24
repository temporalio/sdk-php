use crate::stubs::extension;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::symbol::SymbolKind;
use mago_prelude::Prelude;

const EXTENSIONS: [&str; 10] = ["bcmath", "core", "date", "hash", "intl", "json", "random", "reflection", "spl", "standard"];
const THROWABLE: [&str; 2] = ["error", "exception"];
const COMMANDS: [&str; 3] = ["closure", "fiber", "generator"];

pub fn table(prelude: &Prelude) -> Vec<String> {
    prelude.metadata.class_likes.values().filter(|class| is_described(prelude, class)).map(|class| line(class)).collect()
}

fn is_described(prelude: &Prelude, class: &ClassLikeMetadata) -> bool {
    class.kind == SymbolKind::Class && EXTENSIONS.contains(&extension(prelude, &class.span.file_id).as_str())
}

fn line(class: &ClassLikeMetadata) -> String {
    let name = class.name.to_string();
    let is_throwable = THROWABLE.contains(&name.as_str()) || class.all_parent_classes.iter().any(|parent| THROWABLE.contains(&parent.to_string().as_str()));

    match name.as_str() {
        name if is_throwable => format!("{name} throwable"),
        name if COMMANDS.contains(&name) => format!("{name} commands"),
        name => name.into(),
    }
}
