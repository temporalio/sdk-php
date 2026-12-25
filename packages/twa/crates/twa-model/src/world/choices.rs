use super::alternatives::Alternatives;
use twa_ir::graph::Name;
use twa_php::declaration::Visibility;
use twa_php::index::value::Value;

const MOST_COMBINATIONS: usize = 8;

type Choice = (Name, Vec<Value>);

impl Alternatives<'_> {
    pub(super) fn objects(&self, class: &Name, object: Value) -> Vec<Value> {
        let choices = self.choices(class, &object);
        let combinations: usize = choices.iter().map(|(_, values)| values.len() + 1).product();
        let changed = |objects: &[Value], (name, values): &Choice| -> Vec<_> {
            values.iter().flat_map(|value| objects.iter().map(|object| with(object, name, value)).collect::<Vec<_>>()).collect()
        };
        if combinations > MOST_COMBINATIONS {
            let object = vec![object];
            let each: Vec<_> = choices.iter().flat_map(|choice| changed(&object, choice)).collect();

            return [object, each].concat();
        }

        choices.iter().fold(vec![object], |objects, choice| {
            let changed = changed(&objects, choice);

            [objects, changed].concat()
        })
    }

    fn choices(&self, class: &Name, object: &Value) -> Vec<Choice> {
        let Ok(class) = self.facts.index.class(class) else { return vec![] };
        let is_varied = |name: &Name| self.facts.asked.fields.contains(name);
        let properties = class.properties.values().filter(|property| property.flags.visibility == Visibility::Public && is_varied(&property.name));
        let values = properties.filter_map(|property| {
            let hint = property.hint.as_ref().map(|hint| property.scope.hint(hint));
            let first = field(object, &property.name)?;
            let mut values = self.property(&property.name, hint.as_ref());
            values.retain(|value| value != first);

            Some((property.name.clone(), values))
        });

        values.filter(|(_, values)| !values.is_empty()).collect()
    }
}

fn field<'v>(object: &'v Value, field: &Name) -> Option<&'v Value> {
    let Value::Object { arguments, .. } = object else { return None };

    arguments.iter().find(|(name, _)| name.as_ref() == Some(field)).map(|(_, value)| value)
}

fn with(object: &Value, field: &Name, value: &Value) -> Value {
    let mut changed = object.clone();
    if let Value::Object { arguments, .. } = &mut changed {
        for (_, own) in arguments.iter_mut().filter(|(name, _)| name.as_ref() == Some(field)) {
            *own = value.clone();
        }
    }

    changed
}
