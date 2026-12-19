//! "Call me White Bag Ouppy" (Java 2.34.51): posts go out under the app name. A test binary of its own, as the name is
//! the whole program's.

use wbp_core::app_name;
use wbp_post::message::test_json;

#[test]
fn posts_use_the_app_name() {
    assert!(test_json(None, false).starts_with("{\"username\":\"White Bag Puppy\""));
    assert!(app_name::set(app_name::OUPPY));
    assert!(test_json(None, false).starts_with("{\"username\":\"White Bag Ouppy\""));
    let d = wbp_post::death::Death::default();
    assert!(wbp_post::death::death_json(&d, 0, 0, false)
        .starts_with("{\"username\":\"White Bag Ouppy\""));
    // the pup's own window isn't the game, under either name
    assert!(!wbp_post::shot::is_game(
        "White Bag Ouppy - RotMG",
        "SunAwtFrame"
    ));
    assert!(app_name::set(app_name::DEFAULT));
    assert!(!app_name::set(app_name::DEFAULT), "no change");
    assert!(test_json(None, false).starts_with("{\"username\":\"White Bag Puppy\""));
}
