//! OS boundary for the child only. Fail closed if an OS restriction fails.
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
pub fn restrict() -> std::io::Result<&'static str> {
    use libc::*;
    // Classic seccomp BPF: check audit architecture first, then accept only the
    // system calls needed by the allocator, signals, clocks and inherited pipes.
    #[cfg(target_arch = "x86_64")]
    const ARCH: u32 = 0xc000003e;
    #[cfg(target_arch = "aarch64")]
    const ARCH: u32 = 0xc00000b7;
    let ins = |code: u16, jt: u8, jf: u8, k: u32| sock_filter { code, jt, jf, k };
    let deny = SECCOMP_RET_ERRNO | EPERM as u32;
    let mut filter = vec![
        ins(0x20, 0, 0, 4),
        ins(0x15, 1, 0, ARCH),
        ins(0x06, 0, 0, SECCOMP_RET_KILL_PROCESS),
        ins(0x20, 0, 0, 0),
    ];
    for call in [
        SYS_read,
        SYS_write,
        SYS_writev,
        SYS_readv,
        SYS_close,
        SYS_fstat,
        SYS_futex,
        SYS_getpid,
        SYS_gettid,
        SYS_sched_yield,
        SYS_getrandom,
        SYS_munmap,
        SYS_brk,
        SYS_mremap,
        SYS_madvise,
        SYS_clock_gettime,
        SYS_clock_nanosleep,
        SYS_nanosleep,
        SYS_rt_sigreturn,
        SYS_rt_sigaction,
        SYS_rt_sigprocmask,
        SYS_sigaltstack,
        SYS_restart_syscall,
        SYS_exit,
        SYS_exit_group,
    ] {
        filter.push(ins(0x15, 0, 1, call as u32));
        filter.push(ins(0x06, 0, 0, SECCOMP_RET_ALLOW));
    }
    // Allow non-executable mappings and permission changes only.
    for call in [SYS_mmap, SYS_mprotect] {
        filter.push(ins(0x15, 0, 4, call as u32));
        filter.push(ins(0x20, 0, 0, 32));
        filter.push(ins(0x45, 0, 1, PROT_EXEC as u32));
        filter.push(ins(0x06, 0, 0, deny));
        filter.push(ins(0x06, 0, 0, SECCOMP_RET_ALLOW));
    }
    filter.push(ins(0x06, 0, 0, deny));
    let prog = sock_fprog {
        len: filter.len() as u16,
        filter: filter.as_mut_ptr(),
    };
    // SAFETY: the kernel copies the filter synchronously. All rlimit and BPF
    // structures remain initialized and live for the duration of each syscall.
    unsafe {
        for (kind, n) in [
            (RLIMIT_CORE, 0),
            (RLIMIT_AS, 1024 * 1024 * 1024),
            (RLIMIT_CPU, 20),
            (RLIMIT_FSIZE, 0),
        ] {
            if setrlimit(
                kind,
                &rlimit {
                    rlim_cur: n,
                    rlim_max: n,
                },
            ) != 0
            {
                return Err(std::io::Error::last_os_error());
            }
        }
        if prctl(PR_SET_PDEATHSIG, SIGKILL, 0, 0, 0) != 0
            || prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0
        {
            return Err(std::io::Error::last_os_error());
        }
        if syscall(
            SYS_seccomp,
            SECCOMP_SET_MODE_FILTER,
            SECCOMP_FILTER_FLAG_TSYNC,
            &prog as *const sock_fprog,
        ) != 0
        {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok("linux-seccomp")
}

#[cfg(windows)]
pub fn restrict() -> std::io::Result<&'static str> {
    use std::{
        mem::size_of_val,
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::{
        Foundation::*,
        Security::*,
        System::{JobObjects::*, Threading::*},
    };
    // SAFETY: all handles are initialized by Win32, all lengths match their
    // buffers. Job and impersonation last until the child process exits.
    unsafe {
        let process = GetCurrentProcess();
        let job = CreateJobObjectW(null(), null());
        if job.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_ACTIVE_PROCESS
            | JOB_OBJECT_LIMIT_PROCESS_MEMORY
            | JOB_OBJECT_LIMIT_PROCESS_TIME
            | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
        limits.BasicLimitInformation.ActiveProcessLimit = 1;
        limits.BasicLimitInformation.PerProcessUserTimeLimit = 20 * 10_000_000;
        limits.ProcessMemoryLimit = 768 * 1024 * 1024;
        let ui = JOBOBJECT_BASIC_UI_RESTRICTIONS {
            UIRestrictionsClass: JOB_OBJECT_UILIMIT_HANDLES
                | JOB_OBJECT_UILIMIT_READCLIPBOARD
                | JOB_OBJECT_UILIMIT_WRITECLIPBOARD
                | JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS
                | JOB_OBJECT_UILIMIT_DISPLAYSETTINGS
                | JOB_OBJECT_UILIMIT_GLOBALATOMS
                | JOB_OBJECT_UILIMIT_DESKTOP
                | JOB_OBJECT_UILIMIT_EXITWINDOWS,
        };
        if SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        ) == 0
            || SetInformationJobObject(
                job,
                JobObjectBasicUIRestrictions,
                (&raw const ui).cast(),
                size_of_val(&ui) as u32,
            ) == 0
            || AssignProcessToJobObject(job, process) == 0
        {
            return Err(std::io::Error::last_os_error());
        }
        let mut token = null_mut();
        let mut restricted = null_mut();
        let mut imp = null_mut();
        let mut storage = [0u64; 12];
        let mut n = size_of_val(&storage) as u32;
        let sid = SID_AND_ATTRIBUTES {
            Sid: storage.as_mut_ptr().cast(),
            Attributes: 0,
        };
        if CreateWellKnownSid(WinNullSid, null_mut(), sid.Sid, &mut n) == 0
            || OpenProcessToken(process, TOKEN_DUPLICATE | TOKEN_QUERY, &mut token) == 0
            || CreateRestrictedToken(
                token,
                DISABLE_MAX_PRIVILEGE,
                0,
                null(),
                0,
                null(),
                1,
                &sid,
                &mut restricted,
            ) == 0
            || DuplicateToken(restricted, SecurityImpersonation, &mut imp) == 0
            || SetThreadToken(null(), imp) == 0
        {
            return Err(std::io::Error::last_os_error());
        }
        CloseHandle(imp);
        CloseHandle(restricted);
        CloseHandle(token);
    }
    Ok("windows-job-restricted-thread")
}
#[cfg(not(any(
    windows,
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
)))]
pub fn restrict() -> std::io::Result<&'static str> {
    Err(std::io::Error::other("No process policy for this platform"))
}
