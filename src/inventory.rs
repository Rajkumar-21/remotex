//! Host inventory: a list of targets with connection parameters, loadable from
//! YAML (or built programmatically).

use crate::transport::{Credential, TransportKind};
use serde::{Deserialize, Serialize};

/// A single managed host.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Host {
    pub hostname: String,
    pub port: u16,
    pub username: String,
    /// Wire protocol used to reach this host.
    #[serde(default)]
    pub transport_kind: TransportKind,
    /// Authentication credential. Optional in YAML; a host without one cannot
    /// be executed against and produces an auth error at run time.
    #[serde(default)]
    pub credential: Option<Credential>,
    #[serde(default)]
    pub groups: Vec<String>,
}

impl Host {
    pub fn ssh(hostname: impl Into<String>, username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            hostname: hostname.into(),
            port: 22,
            username: username.into(),
            transport_kind: TransportKind::Ssh,
            credential: Some(Credential::Password(password.into())),
            groups: vec!["linux".into()],
        }
    }

    pub fn winrm(hostname: impl Into<String>, username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            hostname: hostname.into(),
            port: 5985,
            username: username.into(),
            transport_kind: TransportKind::Winrm,
            credential: Some(Credential::Password(password.into())),
            groups: vec!["windows".into()],
        }
    }
}

/// A named group of hosts.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Inventory {
    pub hosts: Vec<Host>,
    /// group name -> hostnames
    #[serde(default)]
    pub groups: std::collections::HashMap<String, Vec<String>>,
}

impl Inventory {
    pub fn hosts_in_group(&self, group: &str) -> Vec<&Host> {
        self.hosts
            .iter()
            .filter(|h| h.groups.contains(&group.to_string()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const YAML: &str = r#"
hosts:
  - hostname: linux01.example.com
    port: 22
    username: root
    credential:
      kind: PrivateKey
      args:
        key_data: "ssh-ed25519 AAAA... "
        passphrase: null
    groups: [linux]
  - hostname: win01.example.com
    port: 5985
    username: Administrator
    credential:
      kind: Password
      args: changeme
    groups: [windows]
  - hostname: win02.example.com
    port: 5986
    username: Administrator
    credential:
      kind: Password
      args: changeme
    groups: [windows, psremoting]
"#;

    #[test]
    fn loads_inventory_with_credentials() {
        let inv: Inventory = serde_yaml::from_str(YAML).unwrap();
        assert_eq!(inv.hosts.len(), 3);

        let linux = &inv.hosts[0];
        assert_eq!(linux.port, 22);
        assert!(matches!(
            linux.credential,
            Some(Credential::PrivateKey { .. })
        ));
        assert_eq!(linux.groups, vec!["linux"]);

        let win = &inv.hosts[1];
        assert_eq!(win.port, 5985);
        assert!(matches!(win.credential, Some(Credential::Password(_))));

        assert_eq!(inv.hosts_in_group("windows").len(), 2);
        assert_eq!(inv.hosts_in_group("psremoting").len(), 1);
        assert_eq!(inv.hosts_in_group("nonexistent").len(), 0);
    }

    #[test]
    fn host_without_credential_deserializes_to_none() {
        let inv: Inventory = serde_yaml::from_str(
            "hosts:\n  - hostname: h\n    port: 22\n    username: u\n    groups: []\n",
        )
        .unwrap();
        assert!(inv.hosts[0].credential.is_none());
    }
}
