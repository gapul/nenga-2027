//! One-thread Tokio runtime. No new processes, threads or outbound sockets after activation.
#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
pub fn install() -> anyhow::Result<()> {
    anyhow::bail!("unsupported service architecture")
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
pub fn install() -> anyhow::Result<()> {
    use anyhow::ensure;
    use libc::*;
    #[cfg(target_arch = "x86_64")]
    const ARCH: u32 = 0xc000003e;
    #[cfg(target_arch = "aarch64")]
    const ARCH: u32 = 0xc00000b7;
    let ins = |code: u16, jt: u8, jf: u8, k: u32| sock_filter { code, jt, jf, k };
    let kill = ins(6, 0, 0, SECCOMP_RET_KILL_PROCESS);
    // seccomp_data.arch at offset 4, syscall nr at 0. Only the native ABI is accepted.
    let mut filter = vec![
        ins(0x20, 0, 0, 4),
        ins(0x15, 1, 0, ARCH),
        kill,
        ins(0x20, 0, 0, 0),
    ];
    #[cfg(target_arch = "x86_64")]
    filter.extend([ins(0x35, 0, 1, 1 << 30), kill]);
    for nr in [
        SYS_execve,
        SYS_execveat,
        SYS_socket,
        SYS_connect,
        SYS_io_uring_setup,
        SYS_io_uring_enter,
        SYS_io_uring_register,
        SYS_clone3,
        SYS_clone,
        #[cfg(target_arch = "x86_64")]
        SYS_fork,
        #[cfg(target_arch = "x86_64")]
        SYS_vfork,
    ] {
        filter.extend([ins(0x15, 0, 1, nr as u32), kill]);
    }
    filter.push(ins(6, 0, 0, SECCOMP_RET_ALLOW));
    let prog = sock_fprog {
        len: filter.len().try_into()?,
        filter: filter.as_mut_ptr(),
    };
    let mut action = SECCOMP_RET_KILL_PROCESS;
    // Both pointers stay live until the kernel has copied the requested values.
    unsafe {
        ensure!(
            prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) == 0,
            "no_new_privs failed"
        );
        ensure!(
            syscall(SYS_seccomp, SECCOMP_GET_ACTION_AVAIL, 0, &mut action) == 0,
            "KILL_PROCESS unavailable"
        );
        ensure!(
            syscall(
                SYS_seccomp,
                SECCOMP_SET_MODE_FILTER,
                SECCOMP_FILTER_FLAG_TSYNC,
                &prog
            ) == 0,
            "seccomp TSYNC failed"
        );
    }
    Ok(())
}

#[cfg(all(
    test,
    target_os = "linux",
    any(target_arch = "aarch64", target_arch = "x86_64")
))]
mod tests {
    use std::{os::unix::process::ExitStatusExt, process::Command};
    #[test]
    fn lockdown_probes() {
        if let Ok(probe) = std::env::var("NENGA_LOCKDOWN_TEST") {
            let nr = probe.parse::<libc::c_long>().unwrap();
            super::install().unwrap();
            // Invalid descriptors and null paths cannot start a program or reach a peer.
            unsafe {
                libc::syscall(nr, -1_i64, 0_i64, 0_i64, 0_i64, 0_i64, 0_i64);
            }
            std::process::exit(42)
        }
        for nr in [
            libc::SYS_execve,
            libc::SYS_execveat,
            libc::SYS_socket,
            libc::SYS_connect,
            libc::SYS_clone3,
            libc::SYS_io_uring_setup,
        ] {
            let result = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "lockdown::tests::lockdown_probes"])
                .env("NENGA_LOCKDOWN_TEST", nr.to_string())
                .status()
                .unwrap();
            assert_eq!(result.signal(), Some(libc::SIGSYS));
        }
    }
}
