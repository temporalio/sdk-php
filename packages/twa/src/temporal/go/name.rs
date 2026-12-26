pub fn owner_and_name(function: &str) -> Option<(&str, &str)> {
    let Some(method) = function.strip_prefix('(') else {
        return function.rsplit_once('.');
    };
    let (receiver, name) = method.split_once(").")?;
    let receiver = receiver.trim_start_matches('*');
    let owner = receiver
        .split_once('[')
        .map_or(receiver, |(owner, _)| owner);
    Some((owner, name))
}
