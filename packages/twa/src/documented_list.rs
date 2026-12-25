use crate::ast::Hint;
use crate::error::Result;
use crate::types::{DOCUMENTED_LISTS, Kind, Type, Types};

pub fn documented_list(types: &Types, hint: &Hint) -> Result<Option<Type>> {
    Ok(match hint {
        Hint::Nullable(inner) => documented_list(types, inner)?,
        Hint::Generic(name, arguments) if DOCUMENTED_LISTS.contains(&name.as_str()) => match arguments.last() {
            Some(element) => plain_element(types, element)?.map(|element| Type::list(Some(element))),
            None => None,
        },
        _ => None,
    })
}

fn plain_element(types: &Types, hint: &Hint) -> Result<Option<Type>> {
    if let Some(list) = documented_list(types, hint)? {
        return Ok(Some(list));
    }
    let declared = types.declared(Some(hint))?;

    Ok(Some(declared).filter(|declared| declared.is(&[Kind::Int, Kind::String, Kind::Bool])))
}

pub fn documented_class(types: &Types, hint: &Hint) -> Result<Option<String>> {
    Ok(match hint {
        Hint::Nullable(inner) => documented_class(types, inner)?,
        Hint::Generic(name, arguments) if DOCUMENTED_LISTS.contains(&name.as_str()) => match arguments.last() {
            Some(element @ Hint::Name(_)) => {
                let element = types.declared(Some(element))?;
                element.class.filter(|class| element.kind == Kind::Object && types.project.is_own(class))
            }
            _ => None,
        },
        _ => None,
    })
}
