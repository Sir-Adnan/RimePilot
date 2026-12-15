//! A single real-time ETW session. No file, kernel provider or global present stream.
use std::{
    io,
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
};
use windows::{
    core::{GUID, PCWSTR, PWSTR},
    Win32::{
        Foundation::WIN32_ERROR,
        System::{
            Diagnostics::Etw::*,
            Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
        },
    },
};

const DXGI: GUID = GUID::from_u128(0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9);
const D3D9: GUID = GUID::from_u128(0x783aca0a_790e_4d7f_8451_aa850511c6b9);
const MAX_BATCH: usize = 1800;

fn check(status: WIN32_ERROR) -> io::Result<()> {
    if status.0 == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status.0 as i32))
    }
}
pub fn now() -> i64 {
    let mut stamp = 0;
    let _ = unsafe { QueryPerformanceCounter(&mut stamp) };
    stamp
}

// The manifest starts with a pointer-sized swap chain followed by a DWORD of flags.
fn chain(h: &EVENT_HEADER, data: &[u8]) -> Option<u64> {
    let dxgi = h.ProviderId == DXGI && h.EventDescriptor.Id == 42;
    if !dxgi && !(h.ProviderId == D3D9 && h.EventDescriptor.Id == 1) {
        return None;
    }
    let n = if u32::from(h.Flags) & EVENT_HEADER_FLAG_32_BIT_HEADER != 0 { 4 } else { 8 };
    let flags = u32::from_le_bytes(data.get(n..n + 4)?.try_into().ok()?);
    if dxgi && flags & 1 != 0 {
        return None;
    } // DXGI_PRESENT_TEST
    let mut bytes = [0; 8];
    bytes[..n].copy_from_slice(&data[..n]);
    let key = u64::from_le_bytes(bytes);
    (key != 0).then_some(key)
}

struct Sink {
    pid: u32,
    tx: SyncSender<(u64, i64)>,
}
unsafe extern "system" fn record(event: *mut EVENT_RECORD) {
    // ProcessTrace calls us synchronously while the boxed Sink and event buffer are alive.
    let e = unsafe { &*event };
    if e.UserContext.is_null() {
        return;
    }
    let sink = unsafe { &*e.UserContext.cast::<Sink>() };
    if e.EventHeader.ProcessId != sink.pid || e.UserData.is_null() {
        return;
    }
    let data = unsafe { std::slice::from_raw_parts(e.UserData.cast::<u8>(), usize::from(e.UserDataLength)) };
    if let Some(key) = chain(&e.EventHeader, data) {
        let _ = sink.tx.try_send((key, e.EventHeader.TimeStamp));
    }
}

#[repr(C)]
struct Properties {
    header: EVENT_TRACE_PROPERTIES,
    name: [u16; 128],
}
impl Properties {
    fn new() -> Self {
        let mut header = EVENT_TRACE_PROPERTIES::default();
        header.Wnode.BufferSize = size_of::<Self>() as u32;
        header.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        header.Wnode.ClientContext = 1; // QPC
        header.LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
        header.BufferSize = 32;
        header.MinimumBuffers = 3;
        header.MaximumBuffers = 8;
        header.FlushTimer = 1;
        header.LogFileMode = EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_NO_PER_PROCESSOR_BUFFERING;
        Self { header, name: [0; 128] }
    }
}
struct Session(CONTROLTRACE_HANDLE);
impl Drop for Session {
    fn drop(&mut self) {
        let mut p = Properties::new();
        unsafe {
            let _ = ControlTraceW(self.0, PCWSTR::null(), &mut p.header, EVENT_TRACE_CONTROL_STOP);
        }
    }
}

pub struct Trace {
    _session: Session,
    rx: Receiver<(u64, i64)>,
    clock: i64,
    last: Option<(u64, i64)>,
}
impl Trace {
    pub fn start(pid: u32) -> io::Result<Self> {
        let mut name: Vec<u16> = format!("RimePilot.Frames.{}.{pid}\0", std::process::id()).encode_utf16().collect();
        let mut p = Properties::new();
        let mut handle = CONTROLTRACE_HANDLE::default();
        let mut clock = 0;
        unsafe {
            QueryPerformanceFrequency(&mut clock)?;
            check(StartTraceW(&mut handle, PCWSTR(name.as_ptr()), &mut p.header))?;
        }
        let session = Session(handle);
        let mut filter = EVENT_FILTER_DESCRIPTOR { Ptr: (&raw const pid) as u64, Size: 4, Type: EVENT_FILTER_TYPE_PID };
        let settings = ENABLE_TRACE_PARAMETERS {
            Version: ENABLE_TRACE_PARAMETERS_VERSION_2,
            EnableFilterDesc: &mut filter,
            FilterDescCount: 1,
            ..Default::default()
        };
        for provider in [DXGI, D3D9] {
            check(unsafe {
                EnableTraceEx2(
                    handle,
                    &provider,
                    EVENT_CONTROL_CODE_ENABLE_PROVIDER.0,
                    TRACE_LEVEL_VERBOSE as u8,
                    2,
                    0,
                    1000,
                    Some(&settings),
                )
            })?;
        }
        let (tx, rx) = mpsc::sync_channel(4096);
        let mut sink = Box::new(Sink { pid, tx });
        let mut log = EVENT_TRACE_LOGFILEW {
            LoggerName: PWSTR(name.as_mut_ptr()),
            Context: (&raw mut *sink).cast(),
            Anonymous1: EVENT_TRACE_LOGFILEW_0 {
                ProcessTraceMode: PROCESS_TRACE_MODE_REAL_TIME
                    | PROCESS_TRACE_MODE_EVENT_RECORD
                    | PROCESS_TRACE_MODE_RAW_TIMESTAMP,
            },
            Anonymous2: EVENT_TRACE_LOGFILEW_1 { EventRecordCallback: Some(record) },
            ..Default::default()
        };
        let reader = unsafe { OpenTraceW(&mut log) };
        if reader.Value == u64::MAX {
            return Err(io::Error::last_os_error());
        }
        // Session drop wakes ProcessTrace. Its thread owns the context until the last callback.
        if let Err(e) = thread::Builder::new().name("frame-events".into()).spawn(move || {
            unsafe {
                let _ = ProcessTrace(&[reader], None, None);
                let _ = CloseTrace(reader);
            }
            drop((sink, name));
        }) {
            unsafe {
                let _ = CloseTrace(reader);
            }
            return Err(e);
        }
        Ok(Self { _session: session, rx, clock, last: None })
    }
    pub fn read(&mut self, since: i64) -> io::Result<Vec<u32>> {
        let mut events = Vec::new();
        for _ in 0..4096 {
            match self.rx.try_recv() {
                Ok((key, t)) if t >= since && since > 0 => events.push((key, t)),
                Ok(_) => (),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(_) => return Err(io::ErrorKind::BrokenPipe.into()),
            }
        }
        if since == 0 || self.last.is_some_and(|(_, time)| time < since) {
            self.last = None;
        }
        Ok(intervals(&events, &mut self.last, self.clock))
    }
}

// Use only the busiest chain in the batch. Never bridge two chains or a long pause.
fn intervals(events: &[(u64, i64)], last: &mut Option<(u64, i64)>, clock: i64) -> Vec<u32> {
    if events.is_empty() {
        return vec![];
    }
    let mut counts = [(0u64, 0usize); 8];
    for &(id, _) in events {
        if let Some(pair) = counts.iter_mut().find(|p| p.0 == id || p.1 == 0) {
            pair.0 = id;
            pair.1 += 1;
        }
    }
    let key = counts.iter().max_by_key(|p| p.1).unwrap().0;
    let mut out = Vec::with_capacity(events.len().min(MAX_BATCH));
    for &(id, t) in events {
        if id != key {
            continue;
        }
        if let Some((prev, start)) = last.replace((id, t)) {
            if prev == id && t > start && t - start <= 2 * clock && out.len() < MAX_BATCH {
                let us = ((t - start) * 1_000_000 + clock / 2) / clock;
                if us > 0 {
                    out.push(us as u32);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_real_present_calls_for_each_bitness() {
        let mut h = EVENT_HEADER { ProviderId: DXGI, ..Default::default() };
        h.EventDescriptor.Id = 42;
        let mut bytes = [0; 12];
        bytes[0] = 23;
        assert_eq!(chain(&h, &bytes), Some(23));
        bytes[8] = 1;
        assert_eq!(chain(&h, &bytes), None);
        h.Flags = 32;
        assert_eq!(chain(&h, &bytes[..8]), Some(23));
        assert_eq!(chain(&h, &bytes[..7]), None);
        h.ProviderId = D3D9;
        assert_eq!(chain(&h, &bytes), None);
        h.EventDescriptor.Id = 1;
        bytes[4] = 1;
        assert_eq!(chain(&h, &bytes), Some(23));
    }
    #[test]
    fn ignores_auxiliary_chains_and_breaks_across_gaps() {
        let mut last = None;
        assert_eq!(intervals(&[(1, 0), (2, 5), (1, 10), (1, 25)], &mut last, 1000), [10000, 15000]);
        assert_eq!(intervals(&[(1, 40), (1, 3030)], &mut last, 1000), [15000]);
        assert!(intervals(&[(2, 3040)], &mut last, 1000).is_empty());
    }
    #[test]
    fn own_process_trace_stops_or_reports_permissions() {
        match Trace::start(std::process::id()) {
            Ok(t) => {
                drop(t);
                drop(Trace::start(std::process::id()).unwrap());
            }
            Err(e) => {
                eprintln!("Trace unavailable: {e}");
                assert_eq!(e.kind(), io::ErrorKind::PermissionDenied);
            }
        }
    }
}
