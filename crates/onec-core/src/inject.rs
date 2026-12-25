//! Windows: v8dark.dll into a 1C process started suspended (`CREATE_SUSPENDED`): a remote thread calls
//! `LoadLibraryW` with the DLL's path, then the process runs. The DLL redirects 1C's cairo.dll before 1C
//! draws (see the onec-v8dark crate). Antivirus programs may flag this way of loading a DLL into another
//! process; then 1C starts as it is and the window says so.

use std::ffi::c_void;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::process::Child;

type Handle = *mut c_void;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Handle;
    fn GetProcAddress(module: Handle, name: *const u8) -> *mut c_void;
    fn VirtualAllocEx(p: Handle, addr: *mut c_void, size: usize, kind: u32, protect: u32) -> *mut c_void;
    fn VirtualFreeEx(p: Handle, addr: *mut c_void, size: usize, kind: u32) -> i32;
    fn WriteProcessMemory(p: Handle, addr: *mut c_void, buf: *const c_void, size: usize, written: *mut usize) -> i32;
    fn CreateRemoteThread(p: Handle, sa: *mut c_void, stack: usize, start: *mut c_void, param: *mut c_void, flags: u32, id: *mut u32) -> Handle;
    fn WaitForSingleObject(h: Handle, ms: u32) -> u32;
    fn GetExitCodeThread(h: Handle, code: *mut u32) -> i32;
    fn CloseHandle(h: Handle) -> i32;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
    fn Thread32First(snap: Handle, entry: *mut ThreadEntry) -> i32;
    fn Thread32Next(snap: Handle, entry: *mut ThreadEntry) -> i32;
    fn OpenThread(access: u32, inherit: i32, id: u32) -> Handle;
    fn ResumeThread(h: Handle) -> u32;
}

#[repr(C)]
struct ThreadEntry {
    size: u32,
    usage: u32,
    thread_id: u32,
    owner_pid: u32,
    base_pri: i32,
    delta_pri: i32,
    flags: u32,
}

pub const CREATE_SUSPENDED: u32 = 0x4;
const MEM_COMMIT_RESERVE: u32 = 0x3000;
const MEM_RELEASE: u32 = 0x8000;
const PAGE_READWRITE: u32 = 0x04;
const TH32CS_SNAPTHREAD: u32 = 0x4;
const THREAD_SUSPEND_RESUME: u32 = 0x2;
const INVALID: Handle = -1isize as Handle;

/// Loads `dll` into the suspended `child`; Err: why not (the child is resumed either way by [`resume`]).
pub fn load_into(child: &Child, dll: &Path) -> Result<(), String> {
    let proc = child.as_raw_handle() as Handle;
    let wide: Vec<u16> = dll.as_os_str().encode_wide_z();
    let bytes = wide.len() * 2;
    unsafe {
        let k32 = GetModuleHandleW("kernel32.dll\0".encode_utf16().collect::<Vec<_>>().as_ptr());
        let load = GetProcAddress(k32, b"LoadLibraryW\0".as_ptr());
        if load.is_null() {
            return Err("LoadLibraryW не найдена".into());
        }
        let mem = VirtualAllocEx(proc, std::ptr::null_mut(), bytes, MEM_COMMIT_RESERVE, PAGE_READWRITE);
        if mem.is_null() {
            return Err("память в процессе 1С не выделена".into());
        }
        let mut n = 0usize;
        let ok = WriteProcessMemory(proc, mem, wide.as_ptr() as *const c_void, bytes, &mut n) != 0;
        let thread = if ok { CreateRemoteThread(proc, std::ptr::null_mut(), 0, load, mem, 0, std::ptr::null_mut()) } else { std::ptr::null_mut() };
        if thread.is_null() {
            VirtualFreeEx(proc, mem, 0, MEM_RELEASE);
            return Err("поток загрузки v8dark.dll не создан (антивирус?)".into());
        }
        WaitForSingleObject(thread, 15_000);
        let mut code = 0u32;
        GetExitCodeThread(thread, &mut code);
        CloseHandle(thread);
        VirtualFreeEx(proc, mem, 0, MEM_RELEASE);
        if code == 0 { Err(format!("v8dark.dll не загрузилась в 1С: {}", dll.display())) } else { Ok(()) }
    }
}

/// Lets the suspended process run: resumes its threads.
pub fn resume(child: &Child) {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snap == INVALID {
            return;
        }
        let mut e = ThreadEntry { size: size_of::<ThreadEntry>() as u32, usage: 0, thread_id: 0, owner_pid: 0, base_pri: 0, delta_pri: 0, flags: 0 };
        let mut more = Thread32First(snap, &mut e) != 0;
        while more {
            if e.owner_pid == child.id() {
                let t = OpenThread(THREAD_SUSPEND_RESUME, 0, e.thread_id);
                if !t.is_null() {
                    ResumeThread(t);
                    CloseHandle(t);
                }
            }
            more = Thread32Next(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
}

trait WideZ {
    fn encode_wide_z(&self) -> Vec<u16>;
}

impl WideZ for std::ffi::OsStr {
    fn encode_wide_z(&self) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().chain(std::iter::once(0)).collect()
    }
}
