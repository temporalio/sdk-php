use super::options::limited;
use twa::ModelOptions;

#[test]
fn check_without_seconds_stops_after_sixty_seconds() {
    assert_eq!(limited(ModelOptions::default()).seconds, Some(60));
}

#[test]
fn check_keeps_the_given_seconds() {
    let mut options = ModelOptions::default();
    options.seconds = Some(0);

    assert_eq!(limited(options).seconds, Some(0));
}
