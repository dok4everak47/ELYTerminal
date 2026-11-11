//! Tests for the ports panel's parsing and classification.

use super::parse::{container, parse};

const TABLE: &str = "\
COMMAND     PID     USER   FD   TYPE             DEVICE SIZE/OFF NODE NAME
magpie-bun          435 dok4ever    6u  IPv4 0x7d857f5685e11314      0t0  TCP 127.0.0.1:62456 (LISTEN)
ControlCenter       911 dok4ever    6u  IPv4 0x4307ab25dc73503      0t0  TCP *:7000 (LISTEN)
ControlCenter       911 dok4ever    7u  IPv6 0x4307ab25dc73504      0t0  TCP *:7000 (LISTEN)
colima              512 dok4ever   12u  IPv4 0x4307ab25dc73505      0t0  TCP *:2375 (LISTEN)
ssh                 513 dok4ever    4u  IPv6 0x4307ab25dc73506      0t0  TCP [::1]:8443 (LISTEN)
";

#[test]
fn a_row_gives_its_port_pid_and_command() {
    let entries = parse(TABLE);
    let magpie = entries.iter().find(|entry| entry.pid == 435).unwrap();
    assert_eq!(magpie.port, 62456);
    assert_eq!(magpie.command, "magpie-bun");
    assert!(!magpie.container);
}

#[test]
fn the_same_pid_on_one_port_reads_once() {
    let entries = parse(TABLE);
    let centers = entries.iter().filter(|entry| entry.pid == 911).count();
    assert_eq!(centers, 1);
}

#[test]
fn entries_sort_by_port_then_pid() {
    let ports: Vec<u16> = parse(TABLE).iter().map(|entry| entry.port).collect();
    let mut sorted = ports.clone();
    sorted.sort_unstable();
    assert_eq!(ports, sorted);
}

#[test]
fn a_forwarder_marks_its_port_a_containers() {
    let entries = parse(TABLE);
    assert!(
        entries
            .iter()
            .find(|entry| entry.pid == 512)
            .unwrap()
            .container
    );
    assert!(
        entries
            .iter()
            .find(|entry| entry.pid == 513)
            .unwrap()
            .container
    );
    assert!(
        !entries
            .iter()
            .find(|entry| entry.pid == 911)
            .unwrap()
            .container
    );
}

#[test]
fn a_star_or_bracketed_name_yields_its_port() {
    let entries = parse(TABLE);
    assert!(entries.iter().any(|entry| entry.port == 7000));
    assert!(entries.iter().any(|entry| entry.port == 8443));
}

#[test]
fn the_header_and_short_rows_pass_by() {
    assert!(parse("COMMAND PID USER\n").is_empty());
    assert!(parse("").is_empty());
    assert!(parse("garbage line\nno columns here\n").is_empty());
}

#[test]
fn forwarders_are_named_by_their_process() {
    for name in [
        "ssh",
        "colima",
        "com.docker.backend",
        "OrbStack Helper",
        "gvproxy",
    ] {
        assert!(container(name), "{name}");
    }
    assert!(!container("node"));
    assert!(!container("ControlCenter"));
}
