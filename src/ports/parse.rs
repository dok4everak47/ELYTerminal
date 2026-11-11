//! The listening ports `lsof` names, read into entries.

/// A TCP port something of the user's is listening on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub port: u16,
    pub pid: u32,
    /// The process `lsof` names, in full, `+c0`.
    pub command: String,
    /// Whether the port is a container's or VM's, forwarded by one of the forwarders' processes.
    pub container: bool,
}

/// The processes whose listening ports a container or VM forwards, as Tellurion names them.
const CONTAINERS: [&str; 12] = [
    "ssh",
    "limactl",
    "com.docker.backend",
    "com.docker.vpnkit",
    "vpnkit-bridge",
    "docker-proxy",
    "colima",
    "OrbStack Helper",
    "orbstack",
    "qemu-system-aarch64",
    "qemu-system-x86_64",
    "gvproxy",
];

/// Parses `lsof -nP -iTCP -sTCP:LISTEN +c0`'s table; the header, blanks and failures pass by.
pub fn parse(output: &str) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    for line in output.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        // COMMAND PID USER FD TYPE DEVICE SIZE/OFF NODE NAME (LISTEN): the name is the ninth column.
        let (command, pid, name) = match (fields.first(), fields.get(1), fields.get(8)) {
            (Some(command), Some(pid), Some(name)) => (*command, *pid, *name),
            _ => continue,
        };
        let Ok(pid) = pid.parse() else { continue };
        let Some((_, port)) = name.rsplit_once(':') else {
            continue;
        };
        let Ok(port) = port.parse() else { continue };
        let entry = Entry {
            port,
            pid,
            command: command.to_string(),
            container: container(command),
        };
        if !entries.contains(&entry) {
            entries.push(entry);
        }
    }
    entries.sort_by_key(|entry| (entry.port, entry.pid));
    entries
}

/// Whether a process forwards a container's or VM's ports.
pub fn container(command: &str) -> bool {
    CONTAINERS.contains(&command)
}
