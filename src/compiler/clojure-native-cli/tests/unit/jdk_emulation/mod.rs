//! Unit tests for jdk_emulation.rs.

use super::*;

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn emulation_is_enabled_without_a_flag() {
    let args = strings(&["main.clj", "-o", "app"]);
    assert_eq!(take_option(&args), (args.clone(), JdkEmulation::Enabled));
}

#[test]
fn the_flags_are_removed_and_the_last_one_wins() {
    let args = strings(&["--no-emulated-jdk-classes", "main.clj", "-o", "app"]);
    assert_eq!(
        take_option(&args),
        (strings(&["main.clj", "-o", "app"]), JdkEmulation::Disabled)
    );
    let both = strings(&[
        "--no-emulated-jdk-classes",
        "main.clj",
        "--emulated-jdk-classes",
    ]);
    assert_eq!(
        take_option(&both),
        (strings(&["main.clj"]), JdkEmulation::Enabled)
    );
}
