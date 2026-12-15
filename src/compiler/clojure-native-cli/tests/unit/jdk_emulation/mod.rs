//! Unit tests for jdk_emulation.rs.

use super::*;

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn emulation_is_enabled_without_a_flag() {
    let args = strings(&["main.clj", "-o", "app"]);
    assert_eq!(
        take_option(&args, false),
        (args.clone(), JdkEmulation::Enabled)
    );
}

#[test]
fn the_flags_are_removed_and_the_last_one_wins() {
    let args = strings(&["--no-emulated-jdk-classes", "main.clj", "-o", "app"]);
    assert_eq!(
        take_option(&args, false),
        (strings(&["main.clj", "-o", "app"]), JdkEmulation::Disabled)
    );
    let both = strings(&[
        "--no-emulated-jdk-classes",
        "main.clj",
        "--emulated-jdk-classes",
    ]);
    assert_eq!(
        take_option(&both, false),
        (strings(&["main.clj"]), JdkEmulation::Enabled)
    );
}

#[test]
fn jvm_interop_disables_emulation_unless_a_flag_enables_it() {
    let args = strings(&["main.clj"]);
    assert_eq!(
        take_option(&args, true),
        (args.clone(), JdkEmulation::Disabled)
    );
    let enabled = strings(&["--emulated-jdk-classes", "main.clj"]);
    assert_eq!(
        take_option(&enabled, true),
        (args.clone(), JdkEmulation::Enabled)
    );
    let disabled = strings(&["--no-emulated-jdk-classes", "main.clj"]);
    assert_eq!(
        take_option(&disabled, false),
        (args, JdkEmulation::Disabled)
    );
}
