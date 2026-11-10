//! The DLL exporting each Windows API function a member reaches through
//! an `__imp_` name that no input defines.
//!
//! Rust's standard library names the DLL of every function it binds
//! (the `link!` lines of `library/std/src/sys/pal/windows/c/windows_sys.rs`
//! in the toolchain's source), but without `raw-dylib` it links them all
//! through `kernel32.lib` and adds the other import libraries by name
//! only, so its objects keep the `__imp_` names and nothing else: which
//! DLL each one lives in is gone by the time the link reads them. The
//! runtime's own bindings are kernel32's, or come with their import
//! members (`raw-dylib`). The functions below are every one std binds
//! outside kernel32, with the DLL it names; every other name is taken
//! to be kernel32's. A name kernel32 does not export makes the loader
//! refuse the image, naming the function, rather than run it.

/// Functions outside kernel32, by DLL.
const ELSEWHERE: &[(&str, &[&str])] = &[
    (
        "ntdll.dll",
        &[
            "NtCreateFile",
            "NtCreateNamedPipeFile",
            "NtOpenFile",
            "NtReadFile",
            "NtWriteFile",
            "RtlNtStatusToDosError",
        ],
    ),
    (
        "ws2_32.dll",
        &[
            "GetHostNameW",
            "WSACleanup",
            "WSADuplicateSocketW",
            "WSAGetLastError",
            "WSARecv",
            "WSASend",
            "WSASocketW",
            "WSAStartup",
            "accept",
            "bind",
            "closesocket",
            "connect",
            "freeaddrinfo",
            "getaddrinfo",
            "getpeername",
            "getsockname",
            "getsockopt",
            "ioctlsocket",
            "listen",
            "recv",
            "recvfrom",
            "select",
            "send",
            "sendto",
            "setsockopt",
            "shutdown",
        ],
    ),
    ("userenv.dll", &["GetUserProfileDirectoryW"]),
    // `RtlGenRandom` is exported as `SystemFunction036`
    ("advapi32.dll", &["OpenProcessToken", "SystemFunction036"]),
    (
        "api-ms-win-core-synch-l1-2-0.dll",
        &["WaitOnAddress", "WakeByAddressAll", "WakeByAddressSingle"],
    ),
    ("bcryptprimitives.dll", &["ProcessPrng"]),
];

/// The DLL exporting function `name`.
pub(crate) fn dll_of(name: &[u8]) -> &'static str {
    ELSEWHERE
        .iter()
        .find(|(_, names)| names.iter().any(|n| n.as_bytes() == name))
        .map_or("kernel32.dll", |(dll, _)| dll)
}
