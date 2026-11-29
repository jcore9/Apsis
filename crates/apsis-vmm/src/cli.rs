use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(about = "Run the Apsis First Light guest fixture")]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub command: Mode,
}

#[derive(Subcommand)]
pub(crate) enum Mode {
    /// Boot a tiny real-mode fixture through KVM.
    #[command(args_override_self = true)]
    RunFixture(FixtureOptions),

    #[command(hide = true)]
    Worker {
        #[arg(value_parser = clap::value_parser!(u32).range(1..))]
        parent_pid: u32,
        #[command(flatten)]
        options: FixtureOptions,
    },
}

#[derive(Args)]
pub(crate) struct FixtureOptions {
    /// Raw guest payload.
    #[arg(value_name = "PAYLOAD")]
    pub payload: PathBuf,

    /// Size of guest RAM in MiB.
    #[arg(long, value_name = "N", default_value_t = 64, value_parser = clap::value_parser!(u64).range(1..=256))]
    pub memory_mib: u64,

    /// Deadline in milliseconds.
    #[arg(long, value_name = "N", default_value_t = 5000, value_parser = clap::value_parser!(u64).range(1..=60_000))]
    pub timeout_ms: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::error::ErrorKind;
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    #[test]
    fn preserves_defaults_and_non_utf8_payload_paths() {
        let path = OsString::from_vec(b"tiny-\xff.bin".to_vec());
        let cli =
            Cli::try_parse_from(["apsis-vmm".into(), "run-fixture".into(), path.clone()]).unwrap();
        let Mode::RunFixture(options) = cli.command else {
            panic!("expected the public fixture command");
        };
        assert_eq!(options.payload, PathBuf::from(path));
        assert_eq!(options.memory_mib, 64);
        assert_eq!(options.timeout_ms, 5000);
    }

    #[test]
    fn enforces_the_runtime_limits_at_parse_time() {
        for (flag, value) in [
            ("--memory-mib", "0"),
            ("--memory-mib", "257"),
            ("--timeout-ms", "0"),
            ("--timeout-ms", "60001"),
        ] {
            let result = Cli::try_parse_from(["apsis-vmm", "run-fixture", "tiny.bin", flag, value]);
            assert!(matches!(result, Err(error) if error.kind() == ErrorKind::ValueValidation));
        }
    }
}
