use super::Interface;

const LOCAL: &str = "Temporal\\Activity\\LocalActivityInterface";
const REMOTE: &str = "Temporal\\Activity\\ActivityInterface";

pub(crate) struct Activity {
    pub name: String,
    pub is_local: bool,
}

pub(crate) fn activity(interface: &Interface<'_>, method: &str) -> Option<Activity> {
    let (local, remote) = (interface.declaring(LOCAL), interface.declaring(REMOTE));
    let is_local = local.is_some();
    let (_, prefix) = local.or(remote)?;
    interface.method(method)?;
    let own = interface.attribute(method, "Temporal\\Activity\\ActivityMethod").and_then(|attribute| attribute.text(0, "name"));

    Some(Activity { name: format!("{}{}", prefix.text(0, "prefix").unwrap_or_default(), own.as_deref().unwrap_or(method)), is_local })
}
