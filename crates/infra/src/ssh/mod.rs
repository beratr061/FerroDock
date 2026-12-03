mod attended;
mod command;
mod keys;
mod pool;
mod session;
mod shell;
mod tunnel;
mod upload;

pub use command::RemoteOutput;
pub use keys::{SshKey, fingerprint_of, import_key};
pub use pool::{SshHost, SshPool};
pub use session::{HostFacts, SshTarget};
pub use shell::{RemoteShell, RemoteShellControl};

pub fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::quote;

    #[test]
    fn quoted_values_stay_one_word() {
        assert_eq!(quote("/srv/app"), "'/srv/app'");
        assert_eq!(quote("a'; reboot '"), r"'a'\''; reboot '\'''");
    }
}
