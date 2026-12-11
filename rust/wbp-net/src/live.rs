//! Live capture through Npcap (Windows) or libpcap (Linux, macOS), loaded when the pup starts.
//!
//! Loading the library at run time, like the Java version does through JNA, means the pup builds without Npcap's
//! SDK and can say plainly "Npcap isn't installed" instead of failing to start.
//!
//! Every network interface is opened with the filter `tcp port 2050`, each on its own thread; frames from all of
//! them come out of one channel, tagged with the interface. The caller keeps to the first interface that carries
//! game traffic (as the Java `Sniffer` does).

use std::ffi::{c_char, c_int, c_uchar, c_uint, c_void, CStr, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::Arc;
use std::thread::JoinHandle;

use libloading::Library;

#[repr(C)]
struct PcapIf {
    next: *mut PcapIf,
    name: *mut c_char,
    description: *mut c_char,
    addresses: *mut c_void,
    flags: c_uint,
}

/// `struct timeval` is two `long`s: 32-bit on Windows, 64-bit on Linux and macOS.
#[repr(C)]
struct PktHdr {
    ts_sec: std::ffi::c_long,
    ts_usec: std::ffi::c_long,
    caplen: c_uint,
    len: c_uint,
}

#[repr(C)]
struct BpfProgram {
    len: c_uint,
    insns: *mut c_void,
}

type FindAllDevs = unsafe extern "C" fn(*mut *mut PcapIf, *mut c_char) -> c_int;
type FreeAllDevs = unsafe extern "C" fn(*mut PcapIf);
type OpenLive =
    unsafe extern "C" fn(*const c_char, c_int, c_int, c_int, *mut c_char) -> *mut c_void;
type Compile =
    unsafe extern "C" fn(*mut c_void, *mut BpfProgram, *const c_char, c_int, c_uint) -> c_int;
type SetFilter = unsafe extern "C" fn(*mut c_void, *mut BpfProgram) -> c_int;
type FreeCode = unsafe extern "C" fn(*mut BpfProgram);
type NextEx = unsafe extern "C" fn(*mut c_void, *mut *mut PktHdr, *mut *const c_uchar) -> c_int;
type Datalink = unsafe extern "C" fn(*mut c_void) -> c_int;
type Close = unsafe extern "C" fn(*mut c_void);
type GetErr = unsafe extern "C" fn(*mut c_void) -> *const c_char;

/// The capture library, loaded.
pub struct Pcap {
    lib: Library,
}

/// A network interface the pup can watch.
#[derive(Debug, Clone)]
pub struct Device {
    pub name: String,
    pub description: String,
}

/// What [`Pcap::start`] gives back: the frames, the interfaces it couldn't open (name, why), and the threads.
pub type Started = (
    Receiver<Captured>,
    Vec<(String, String)>,
    Vec<JoinHandle<()>>,
);

/// A captured frame from interface `device` (an index into the list given to [`Pcap::start`]).
pub struct Captured {
    pub device: usize,
    pub link_type: u32,
    pub ts_us: u64,
    pub data: Vec<u8>,
}

fn err_text(buf: &[c_char]) -> String {
    unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

impl Pcap {
    /// Loads Npcap or libpcap. The error says what to install.
    pub fn load() -> Result<Pcap, String> {
        let names: &[&str] = if cfg!(windows) {
            &["C:\\Windows\\System32\\Npcap\\wpcap.dll", "wpcap.dll"]
        } else if cfg!(target_os = "macos") {
            &["libpcap.dylib", "libpcap.A.dylib"]
        } else {
            &["libpcap.so.1", "libpcap.so", "libpcap.so.0.8"]
        };
        for n in names {
            if let Ok(lib) = unsafe { Library::new(*n) } {
                return Ok(Pcap { lib });
            }
        }
        Err(if cfg!(windows) {
            "Npcap isn't installed. Get it from https://npcap.com (tick \"WinPcap API-compatible mode\")".into()
        } else {
            "libpcap isn't installed (on Linux: install libpcap, e.g. `apt install libpcap0.8`)"
                .into()
        })
    }

    fn sym<T: Copy>(&self, name: &[u8]) -> Result<T, String> {
        unsafe { self.lib.get::<T>(name) }.map(|s| *s).map_err(|e| {
            format!(
                "the capture library has no {}: {e}",
                String::from_utf8_lossy(name)
            )
        })
    }

    /// The network interfaces.
    pub fn devices(&self) -> Result<Vec<Device>, String> {
        let find: FindAllDevs = self.sym(b"pcap_findalldevs\0")?;
        let free: FreeAllDevs = self.sym(b"pcap_freealldevs\0")?;
        let mut err = [0 as c_char; 256];
        let mut list: *mut PcapIf = std::ptr::null_mut();
        if unsafe { find(&mut list, err.as_mut_ptr()) } != 0 {
            return Err(format!(
                "couldn't list network interfaces: {}",
                err_text(&err)
            ));
        }
        let mut out = Vec::new();
        let mut d = list;
        while !d.is_null() {
            let i = unsafe { &*d };
            let text = |p: *mut c_char| {
                if p.is_null() {
                    String::new()
                } else {
                    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
                }
            };
            out.push(Device {
                name: text(i.name),
                description: text(i.description),
            });
            d = i.next;
        }
        unsafe { free(list) };
        Ok(out)
    }

    /// Starts watching these interfaces for game traffic. Frames arrive on the returned channel until `stop` is set.
    /// Interfaces that can't be opened are skipped (listed in the second value with why).
    pub fn start(
        self: &Arc<Self>,
        devices: &[Device],
        stop: Arc<AtomicBool>,
    ) -> Result<Started, String> {
        let open: OpenLive = self.sym(b"pcap_open_live\0")?;
        let compile: Compile = self.sym(b"pcap_compile\0")?;
        let set_filter: SetFilter = self.sym(b"pcap_setfilter\0")?;
        let free_code: FreeCode = self.sym(b"pcap_freecode\0")?;
        let datalink: Datalink = self.sym(b"pcap_datalink\0")?;
        let close: Close = self.sym(b"pcap_close\0")?;
        let geterr: GetErr = self.sym(b"pcap_geterr\0")?;
        let next_ex: NextEx = self.sym(b"pcap_next_ex\0")?;
        let (tx, rx) = sync_channel::<Captured>(4096);
        let mut failed = Vec::new();
        let mut threads = Vec::new();
        let filter = CString::new("tcp port 2050").unwrap();
        for (k, d) in devices.iter().enumerate() {
            let name = CString::new(d.name.clone()).map_err(|e| e.to_string())?;
            let mut err = [0 as c_char; 256];
            // snap length 65535, promiscuous off, 100 ms read timeout so `stop` is noticed
            let h = unsafe { open(name.as_ptr(), 65535, 0, 100, err.as_mut_ptr()) };
            if h.is_null() {
                failed.push((d.name.clone(), err_text(&err)));
                continue;
            }
            let mut prog = BpfProgram {
                len: 0,
                insns: std::ptr::null_mut(),
            };
            let netmask_unknown = 0xffff_ffff;
            if unsafe { compile(h, &mut prog, filter.as_ptr(), 1, netmask_unknown) } != 0
                || unsafe { set_filter(h, &mut prog) } != 0
            {
                let e = unsafe { CStr::from_ptr(geterr(h)) }
                    .to_string_lossy()
                    .into_owned();
                failed.push((d.name.clone(), e));
                unsafe { close(h) };
                continue;
            }
            unsafe { free_code(&mut prog) };
            let link_type = unsafe { datalink(h) } as u32;
            let handle = SendPtr(h);
            let tx = tx.clone();
            let stop = stop.clone();
            let keep = Arc::clone(self); // the library stays loaded while the thread runs
            threads.push(std::thread::spawn(move || {
                let _keep = keep;
                let h = handle;
                while !stop.load(Ordering::Relaxed) {
                    let mut hdr: *mut PktHdr = std::ptr::null_mut();
                    let mut data: *const c_uchar = std::ptr::null();
                    match unsafe { next_ex(h.0, &mut hdr, &mut data) } {
                        1 => {
                            let hd = unsafe { &*hdr };
                            let bytes =
                                unsafe { std::slice::from_raw_parts(data, hd.caplen as usize) }
                                    .to_vec();
                            let ts_us = hd.ts_sec as u64 * 1_000_000 + hd.ts_usec as u64;
                            if tx
                                .send(Captured {
                                    device: k,
                                    link_type,
                                    ts_us,
                                    data: bytes,
                                })
                                .is_err()
                            {
                                break;
                            }
                        }
                        0 => continue, // read timeout
                        _ => break,    // interface gone or an error
                    }
                }
                unsafe { close(h.0) };
            }));
        }
        Ok((rx, failed, threads))
    }
}

struct SendPtr(*mut c_void);
// SAFETY: a pcap handle is used from one thread only (the one it's moved to).
unsafe impl Send for SendPtr {}
