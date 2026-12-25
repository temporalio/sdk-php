use mago_prelude::Prelude;

pub fn classes(prelude: &Prelude) -> Vec<String> {
    let classes = prelude.metadata.class_likes.values();

    classes
        .map(|class| {
            let mut above: Vec<_> =
                class.all_parent_classes.iter().chain(&class.all_parent_interfaces).map(|name| name.to_string().to_ascii_lowercase()).collect();
            above.sort();
            above.dedup();

            format!("{}\t{}", class.original_name, above.join(","))
        })
        .collect()
}
