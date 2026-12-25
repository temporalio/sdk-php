use super::super::object::title;
use super::super::{Engine, Outcome};
use std::collections::HashSet;
use std::rc::Rc;
use twa_ir::graph::FunctionId;
use twa_php::declaration::{Alias, ClassKind};
use twa_php::index::class::Class;
use twa_php::index::missing::Gap;

impl Engine<'_> {
    pub(super) fn check_composition(&mut self, class: &Class) -> Outcome<()> {
        self.check_precedences(class)?;
        for rule in &class.declaration.aliases {
            let is_source = |used: &&Rc<Class>| {
                let is_named = rule.class.as_ref().is_none_or(|name| used.is_named(name));

                is_named && used.methods.contains_key(&*rule.method.to_ascii_lowercase())
            };
            if class.traits.iter().filter(is_source).count() != 1 || rule.flags.is_some_and(|flags| flags.is_static || flags.is_abstract) {
                return Err(self.unknown("TraitUseAdaptation", "an alias without exactly one method"));
            }
        }
        for gap in &class.gaps {
            let Gap::Clash { method, first, second } = gap else { continue };
            let source = class.traits.iter().find(|used| used.is_named(second)).filter(|used| !used.methods.contains_key(&*method.to_ascii_lowercase()));
            let has = |rule: &Alias| source.is_some_and(|used| used.methods.contains_key(&*rule.method.to_ascii_lowercase()));
            let is_alias = |rule: &&Alias| rule.alias.as_ref() == Some(method) && has(rule);
            let written = class.declaration.aliases.iter().find(is_alias).map_or(method, |rule| &rule.method);
            let message = format!(
                "Trait method {second}::{written} has not been applied as {}::{method}, because of collision with {first}::{}",
                title(class.name()),
                class.methods[&*method.to_ascii_lowercase()].name
            );

            return Err(self.class_fatal(&class.declaration, message));
        }

        Ok(())
    }

    fn check_precedences(&mut self, class: &Class) -> Outcome<()> {
        let mut excluded = HashSet::new();
        for rule in &class.declaration.precedences {
            for name in std::iter::once(&rule.class).chain(&rule.excluded) {
                if !class.traits.iter().any(|used| used.is_named(name)) {
                    let message = match self.find_class(name, false)? {
                        Some(found) if found.kind() != ClassKind::Trait => {
                            format!("Class {} is not a trait, Only traits may be used in 'as' and 'insteadof' statements", found.name)
                        }
                        Some(found) => format!("Required Trait {} wasn't added to {}", found.name, title(class.name())),
                        None => format!("Could not find trait {name}"),
                    };

                    return Err(self.class_fatal(&class.declaration, message));
                }
            }
            let (name, method) = (&rule.class, &rule.method);
            let key = method.to_ascii_lowercase();
            let twice = rule.excluded.iter().find(|name| !excluded.insert((name.to_ascii_lowercase(), key.clone())));
            let message = if !class.traits.iter().any(|used| used.is_named(name) && used.methods.contains_key(&*key)) {
                format!("A precedence rule was defined for {name}::{method} but this method does not exist")
            } else if rule.excluded.iter().any(|excluded| excluded.eq_ignore_ascii_case(name)) {
                format!("Inconsistent insteadof definition. The method {method} is to be used from {name}, but {name} is also on the exclude list")
            } else if let Some(twice) = twice {
                format!("Failed to evaluate a trait precedence ({method}). Method of trait {twice} was defined to be excluded multiple times")
            } else {
                continue;
            };

            return Err(self.class_fatal(&class.declaration, message));
        }

        Ok(())
    }

    pub(super) fn has_same_value(&mut self, left: Option<FunctionId>, right: Option<FunctionId>) -> Outcome<bool> {
        let mut value = |routine: Option<FunctionId>| routine.map(|routine| self.evaluate_routine(routine, None, None)).transpose();
        let (Ok(left), Ok(right)) = (value(left), value(right)) else {
            return Err(self.unknown("TraitUse", "the value of a member in a trait and a class"));
        };

        match (left, right) {
            (Some(left), Some(right)) => self.is_identical(&left, &right),
            (Some(value), None) | (None, Some(value)) => Ok(value.is_null()),
            (None, None) => Ok(true),
        }
    }
}
