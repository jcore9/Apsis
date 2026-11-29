use apsis_core::marker::TinyMarker;
use apsis_core::memory::{GuestAddress, MemoryRegion};
use apsis_core::payload::{load_tiny_guest, TINY_PAYLOAD_MAX};
use apsis_core::vm::{MemorySize, VcpuCount, VmConfig, VmId};
use apsis_kvm::{Exit, Kvm};
use std::error::Error;
use std::ffi::{c_char, c_int, c_uint, c_ulong, CStr};
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const USAGE: &str = "usage: apsis-vmm run-fixture PAYLOAD [--memory-mib N] [--timeout-ms N]";
const PR_SET_PDEATHSIG: c_int = 1;
const SIGKILL: c_ulong = 9;
const AT_EXECFN: c_ulong = 31;

struct Options {
    payload: PathBuf,
    memory_mib: u64,
    timeout_ms: u64,
}

pub fn run() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mode = args.next().ok_or(USAGE)?;
    let parent = if mode == "--worker" {
        Some(
            args.next()
                .ok_or(USAGE)?
                .to_str()
                .ok_or(USAGE)?
                .parse::<u32>()?,
        )
    } else if mode == "run-fixture" {
        None
    } else {
        return Err(USAGE.into());
    };

    let mut options = Options {
        payload: args.next().ok_or(USAGE)?.into(),
        memory_mib: 64,
        timeout_ms: 5000,
    };
    while let Some(flag) = args.next() {
        let value = args
            .next()
            .ok_or(USAGE)?
            .to_str()
            .ok_or(USAGE)?
            .parse::<u64>()?;
        match flag.to_str() {
            Some("--memory-mib") => options.memory_mib = value,
            Some("--timeout-ms") => options.timeout_ms = value,
            _ => return Err(USAGE.into()),
        }
    }
    if !(1..=256).contains(&options.memory_mib) {
        return Err("memory must be between 1 and 256 MiB".into());
    }
    if !(1..=60_000).contains(&options.timeout_ms) {
        return Err("timeout must be between 1 and 60000 ms".into());
    }

    if let Some(parent) = parent {
        guard_worker(parent, options.timeout_ms)?;
        let marker = run_guest(&options.payload, options.memory_mib)?;
        io::stdout().write_all(&[marker, b'\n'])?;
    } else {
        run_with_deadline(&options)?;
    }
    Ok(())
}

struct Worker(Child);

impl Drop for Worker {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn run_with_deadline(options: &Options) -> Result<()> {
    let timeout = Duration::from_millis(options.timeout_ms);
    let deadline = Instant::now() + timeout;
    let mut worker = Worker(
        Command::new(worker_executable()?)
            .arg("--worker")
            .arg(std::process::id().to_string())
            .arg(&options.payload)
            .arg("--memory-mib")
            .arg(options.memory_mib.to_string())
            .arg("--timeout-ms")
            .arg(options.timeout_ms.to_string())
            .spawn()?,
    );

    loop {
        if let Some(status) = worker.0.try_wait()? {
            return check_exit(status);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            // Interrupts even a guest that never exits KVM_RUN. The Worker
            // guard always kills and reaps the child before we return.
            return Err(
                format!("guest execution timed out after {} ms", options.timeout_ms).into(),
            );
        }
        std::thread::sleep(remaining.min(Duration::from_millis(5)));
    }
}

fn check_exit(status: ExitStatus) -> Result<()> {
    if status.success() {
        Ok(())
    } else {
        Err(format!("guest worker exited with {status}").into())
    }
}

#[allow(unsafe_code)]
unsafe extern "C" {
    fn prctl(option: c_int, ...) -> c_int;
    fn getppid() -> c_int;
    fn alarm(seconds: c_uint) -> c_uint;
    fn getauxval(kind: c_ulong) -> c_ulong;
}

#[allow(unsafe_code)]
fn worker_executable() -> io::Result<PathBuf> {
    std::env::current_exe().or_else(|proc_error| {
        // SAFETY: AT_EXECFN is zero when unavailable. Otherwise Linux's
        // auxiliary vector points to the original NUL-terminated executable
        // path in this process. No code here modifies that storage.
        let path = unsafe { getauxval(AT_EXECFN) } as *const c_char;
        if path.is_null() {
            return Err(proc_error);
        }
        let path = unsafe { CStr::from_ptr(path) };
        let path = Path::new(std::ffi::OsStr::from_bytes(path.to_bytes()));
        if path.as_os_str().is_empty() {
            return Err(proc_error);
        }
        // Resolve relative paths against the current directory, rather than
        // letting Command search PATH for something other than this binary.
        std::path::absolute(path)
    })
}

#[allow(unsafe_code)]
fn guard_worker(expected_parent: u32, timeout_ms: u64) -> Result<()> {
    // SAFETY: PR_SET_PDEATHSIG takes an integer signal and zero unused
    // arguments. It applies to this single-threaded disposable worker.
    if unsafe {
        prctl(
            PR_SET_PDEATHSIG,
            SIGKILL,
            0 as c_ulong,
            0 as c_ulong,
            0 as c_ulong,
        )
    } < 0
    {
        return Err(io::Error::last_os_error().into());
    }
    // SAFETY: getppid and alarm take no pointers. The parent check closes the
    // race before prctl, and the alarm backs up the supervisor deadline.
    if unsafe { getppid() } as u32 != expected_parent {
        return Err("guest supervisor is no longer the worker's parent".into());
    }
    unsafe { alarm((timeout_ms.div_ceil(1000) + 1) as c_uint) };
    Ok(())
}

fn run_guest(payload: &Path, memory_mib: u64) -> Result<u8> {
    let config = VmConfig {
        id: VmId::new(1)?,
        memory: MemorySize::from_mib(memory_mib)?,
        vcpus: VcpuCount::new(1)?,
    };

    let mut bytes = Vec::new();
    File::open(payload)?
        .take(TINY_PAYLOAD_MAX as u64 + 1)
        .read_to_end(&mut bytes)?;
    let mut memory = MemoryRegion::new(GuestAddress::new(0), config.memory)?;
    let entry = load_tiny_guest(&mut memory, &bytes)?;

    let kvm = Kvm::open()?;
    let vm = kvm.create_vm()?.register_ram(memory)?;
    let vcpu = vm.create_vcpu(u32::from(config.vcpus.get() - 1))?;
    let mut vcpu = kvm.prepare_real_mode(vcpu, entry)?;
    let mut marker = TinyMarker::default();
    loop {
        match vcpu.run_once()? {
            Exit::ByteOut { port, byte } => marker.record(port, byte)?,
            Exit::Halt => return Ok(marker.finish()?),
            Exit::Unsupported(reason) => {
                return Err(format!("unsupported KVM exit {reason}").into())
            }
        }
    }
}
