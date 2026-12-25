use twa_php::declaration::Visibility;

pub fn rank(visibility: Visibility) -> u8 {
    match visibility {
        Visibility::Public => 0,
        Visibility::Protected => 1,
        Visibility::Private => 2,
    }
}

pub fn weaker(visibility: Visibility) -> &'static str {
    if visibility == Visibility::Public { "" } else { " or weaker" }
}
