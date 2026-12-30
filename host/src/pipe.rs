// Минимальная обёртка над именованными пайпами Windows с overlapped I/O:
// чтение и запись с одного handle должны идти одновременно (reader-поток +
// writer-поток), а синхронные ReadFile/WriteFile на Windows сериализуются.
use std::ffi::{c_void, OsStr};
use std::fs::File;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::ptr;

type Handle = *mut c_void;

#[repr(C)]
struct Overlapped {
    internal: usize,
    internal_high: usize,
    offset: u32,
    offset_high: u32,
    h_event: Handle,
}

const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const FILE_SHARE_READ_WRITE: u32 = 0x3;
const OPEN_EXISTING: u32 = 3;
const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
const ERROR_IO_PENDING: i32 = 997;
const INFINITE: u32 = 0xFFFF_FFFF;
const WAIT_OBJECT_0: u32 = 0;
const WAIT_FAILED: u32 = 0xFFFF_FFFF;

#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        sec: *mut c_void,
        disposition: u32,
        flags: u32,
        template: Handle,
    ) -> Handle;
    fn ReadFile(h: Handle, buf: *mut u8, len: u32, read: *mut u32, ov: *mut Overlapped) -> i32;
    fn WriteFile(h: Handle, buf: *const u8, len: u32, written: *mut u32, ov: *mut Overlapped) -> i32;
    fn GetOverlappedResult(h: Handle, ov: *mut Overlapped, transferred: *mut u32, wait: i32) -> i32;
    fn CreateEventW(sec: *mut c_void, manual: i32, initial: i32, name: *const u16) -> Handle;
    fn WaitForSingleObject(h: Handle, ms: u32) -> u32;
    fn CloseHandle(h: Handle) -> i32;
}

struct Event(Handle);

impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

fn make_event() -> io::Result<Event> {
    let h = unsafe { CreateEventW(ptr::null_mut(), 0, 0, ptr::null()) };
    if h.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(Event(h))
}

pub fn open_pipe(path: &str) -> io::Result<File> {
    let wide: Vec<u16> = OsStr::new(path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let h = unsafe {
        CreateFileW(
            wide.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ_WRITE,
            ptr::null_mut(),
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            ptr::null_mut(),
        )
    };
    if h as isize == -1 {
        return Err(io::Error::last_os_error());
    }
    let owned = unsafe { OwnedHandle::from_raw_handle(h as RawHandle) };
    Ok(File::from(owned))
}

fn overlapped_io(file: &File, is_write: bool, buf: *mut u8, len: u32) -> io::Result<u32> {
    let ev = make_event()?;
    let mut ov = Overlapped {
        internal: 0,
        internal_high: 0,
        offset: 0,
        offset_high: 0,
        h_event: ev.0,
    };
    let mut transferred: u32 = 0;
    let h = file.as_raw_handle() as Handle;
    let started = unsafe {
        if is_write {
            WriteFile(h, buf as *const u8, len, &mut transferred, &mut ov)
        } else {
            ReadFile(h, buf, len, &mut transferred, &mut ov)
        }
    };
    if started == 0 {
        let err = io::Error::last_os_error();
        if err.raw_os_error() != Some(ERROR_IO_PENDING) {
            return Err(err);
        }
        let w = unsafe { WaitForSingleObject(ev.0, INFINITE) };
        if w == WAIT_FAILED {
            return Err(io::Error::last_os_error());
        }
        if w != WAIT_OBJECT_0 {
            return Err(io::Error::new(io::ErrorKind::Other, "pipe wait failed"));
        }
        let ok = unsafe { GetOverlappedResult(h, &mut ov, &mut transferred, 0) };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(transferred)
}

pub fn read_exact(file: &File, buf: &mut [u8]) -> io::Result<()> {
    let mut done = 0usize;
    while done < buf.len() {
        let n = overlapped_io(file, false, buf[done..].as_mut_ptr(), (buf.len() - done) as u32)?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "pipe closed"));
        }
        done += n as usize;
    }
    Ok(())
}

pub fn write_all(file: &File, buf: &[u8]) -> io::Result<()> {
    let mut done = 0usize;
    while done < buf.len() {
        let n = overlapped_io(
            file,
            true,
            buf[done..].as_ptr() as *mut u8,
            (buf.len() - done) as u32,
        )?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::WriteZero, "pipe write returned 0"));
        }
        done += n as usize;
    }
    Ok(())
}
