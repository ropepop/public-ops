//! Reuse the installed curl HTTP/TLS adapter and its connection cache.
use std::{
    collections::BTreeMap,
    ffi::{CString, c_char, c_int, c_long, c_void},
    ptr,
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, String>;
#[cfg_attr(
    target_os = "linux",
    link(name = "libcurl.so.4", modifiers = "+verbatim")
)]
#[cfg_attr(not(target_os = "linux"), link(name = "curl"))]
unsafe extern "C" {
    fn curl_easy_init() -> *mut c_void;
    fn curl_easy_cleanup(handle: *mut c_void);
    fn curl_easy_setopt(handle: *mut c_void, option: c_int, ...) -> c_int;
    fn curl_easy_getinfo(handle: *mut c_void, info: c_int, ...) -> c_int;
    fn curl_easy_perform(handle: *mut c_void) -> c_int;
    fn curl_slist_append(list: *mut c_void, value: *const c_char) -> *mut c_void;
    fn curl_slist_free_all(list: *mut c_void);
    fn getsockopt(
        socket: c_int,
        level: c_int,
        option: c_int,
        value: *mut c_void,
        length: *mut u32,
    ) -> c_int;
}
// Stable curl ABI values checked against the installed curl headers. Cookies
// live only within one request/redirect journey; no file or debug output.
const URL: c_int = 10002;
const WRITEDATA: c_int = 10001;
const WRITEFUNCTION: c_int = 20011;
const HEADERDATA: c_int = 10029;
const HEADERFUNCTION: c_int = 20079;
const POSTFIELDS: c_int = 10015;
const POSTFIELDSIZE: c_int = 60;
const HTTPHEADER: c_int = 10023;
const USERAGENT: c_int = 10018;
const COOKIEFILE: c_int = 10031;
const COOKIELIST: c_int = 10135;
const ACCEPT_ENCODING: c_int = 10102;
const CUSTOMREQUEST: c_int = 10036;
const HTTPGET: c_int = 80;
const NOBODY: c_int = 44;
const POST: c_int = 47;
const FOLLOWLOCATION: c_int = 52;
const CONNECTTIMEOUT: c_int = 78;
const NOSIGNAL: c_int = 99;
const MAXREDIRS: c_int = 68;
const MAXCONNECTS: c_int = 71;
const PATH_AS_IS: c_int = 234;
const HTTP_VERSION: c_int = 84;
const FRESH_CONNECT: c_int = 74;
const NOPROGRESS: c_int = 43;
const XFERINFOFUNCTION: c_int = 20219;
const XFERINFODATA: c_int = 10057;
const VERBOSE: c_int = 41;
const DEBUGFUNCTION: c_int = 20094;
const DEBUGDATA: c_int = 10095;
const SOCKOPTFUNCTION: c_int = 20148;
const SOCKOPTDATA: c_int = 10149;
const RESPONSE_CODE: c_int = 0x200002;
const REDIRECT_COUNT: c_int = 0x200014;
const PRETRANSFER_TIME: c_int = 0x300006;
#[derive(Default)]
pub struct Response {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}
struct Transfer {
    response: Response,
    requests: u32,
    started: bool,
    received: Instant,
    handle: *mut c_void,
    socket_bytes: Option<(c_int, u64)>,
    socket: c_int,
}
impl Transfer {
    fn new(handle: *mut c_void) -> Self {
        Self {
            response: Response::default(),
            requests: 0,
            started: false,
            received: Instant::now(),
            handle,
            socket_bytes: None,
            socket: -1,
        }
    }
}
unsafe extern "C" fn body(
    data: *mut c_char,
    size: usize,
    count: usize,
    opaque: *mut c_void,
) -> usize {
    let Some(length) = size.checked_mul(count) else {
        return 0;
    };
    let transfer = unsafe { &mut *opaque.cast::<Transfer>() };
    let bytes = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), length) };
    transfer.response.body.extend_from_slice(bytes);
    transfer.received = Instant::now();
    length
}
unsafe extern "C" fn header(
    data: *mut c_char,
    size: usize,
    count: usize,
    opaque: *mut c_void,
) -> usize {
    let Some(length) = size.checked_mul(count) else {
        return 0;
    };
    let transfer = unsafe { &mut *opaque.cast::<Transfer>() };
    let bytes = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), length) };
    let line: String = bytes.iter().map(|v| char::from(*v)).collect();
    transfer.received = Instant::now();
    transfer.started = true;
    if line.starts_with("HTTP/") {
        transfer.response.headers.clear();
        transfer.response.body.clear();
    } else if let Some((name, value)) = line.split_once(':') {
        let key = name.to_ascii_lowercase();
        let value = value.trim().to_owned();
        transfer
            .response
            .headers
            .entry(key.clone())
            .and_modify(|old| {
                old.push_str(
                    if matches!(key.as_str(), "content-security-policy" | "set-cookie") {
                        "\n"
                    } else {
                        ", "
                    },
                );
                old.push_str(&value);
            })
            .or_insert(value);
    }
    length
}
unsafe extern "C" fn progress(
    opaque: *mut c_void,
    _total: i64,
    _now: i64,
    _upload_total: i64,
    _upload_now: i64,
) -> c_int {
    let transfer = unsafe { &mut *opaque.cast::<Transfer>() };
    // Curl delivers complete header lines. Count actual socket input too, so
    // a header arriving in pieces resets the same 10s idle fence as Requests.
    if let Some(input) = socket_input(transfer.socket)
        && transfer.socket_bytes != Some(input)
    {
        transfer.received = Instant::now();
        transfer.socket_bytes = Some(input);
    }
    if !transfer.started {
        let mut ready = 0.0f64;
        if unsafe { curl_easy_getinfo(transfer.handle, PRETRANSFER_TIME, &mut ready) } == 0
            && ready > 0.0
        {
            transfer.started = true;
            transfer.received = Instant::now();
        }
    }
    c_int::from(transfer.started && transfer.received.elapsed() > Duration::from_secs(10))
}
unsafe extern "C" fn socket_open(opaque: *mut c_void, socket: c_int, _purpose: c_int) -> c_int {
    unsafe { (*opaque.cast::<Transfer>()).socket = socket };
    0
}
fn socket_input(socket: c_int) -> Option<(c_int, u64)> {
    if socket < 0 {
        return None;
    }
    // Offsets checked against actual Linux UAPI/macOS SDK headers. Kernel
    // counters contain byte totals only; no socket content is inspected.
    #[cfg(target_os = "linux")]
    let (option, offset) = (11, 128);
    #[cfg(not(target_os = "linux"))]
    let (option, offset) = (0x106, 88);
    let mut data = [0u8; 256];
    let mut length = data.len() as u32;
    if unsafe { getsockopt(socket, 6, option, data.as_mut_ptr().cast(), &mut length) } != 0
        || (length as usize) < offset + 8
    {
        return None;
    }
    Some((
        socket,
        u64::from_ne_bytes(data[offset..offset + 8].try_into().ok()?),
    ))
}
unsafe extern "C" fn debug(
    _handle: *mut c_void,
    kind: c_int,
    _data: *mut c_char,
    _length: usize,
    opaque: *mut c_void,
) -> c_int {
    // Count actual outbound HTTP requests without inspecting or logging any
    // header/body contents. Curl may retry a stale cached GET internally.
    if kind == 2 {
        unsafe {
            (*opaque.cast::<Transfer>()).requests += 1;
        }
    }
    0
}
pub struct Session {
    handle: *mut c_void,
    transfer: Box<Transfer>,
    root: String,
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe { curl_easy_cleanup(self.handle) };
    }
}
struct Headers(*mut c_void);
impl Drop for Headers {
    fn drop(&mut self) {
        unsafe { curl_slist_free_all(self.0) };
    }
}
impl Session {
    pub fn new(root: &str) -> Result<Self> {
        let handle = unsafe { curl_easy_init() };
        if handle.is_null() {
            return Err("public transport: curl initialization failed".into());
        }
        let mut session = Self {
            handle,
            transfer: Box::new(Transfer::new(handle)),
            root: root.into(),
        };
        let opaque = (&mut *session.transfer as *mut Transfer).cast::<c_void>();
        unsafe {
            session.set(WRITEDATA, opaque)?;
            session.set(HEADERDATA, opaque)?;
            session.set(WRITEFUNCTION, body as *const c_void)?;
            session.set(HEADERFUNCTION, header as *const c_void)?;
            session.set(XFERINFODATA, opaque)?;
            session.set(XFERINFOFUNCTION, progress as *const c_void)?;
            session.set(DEBUGDATA, opaque)?;
            session.set(DEBUGFUNCTION, debug as *const c_void)?;
            session.set(SOCKOPTDATA, opaque)?;
            session.set(SOCKOPTFUNCTION, socket_open as *const c_void)?;
        }
        for (option, value) in [
            (NOSIGNAL, 1),
            (CONNECTTIMEOUT, 10),
            (MAXREDIRS, 30),
            (MAXCONNECTS, 1),
            (PATH_AS_IS, 1),
            (HTTP_VERSION, 2),
            (NOPROGRESS, 0),
            (VERBOSE, 1),
        ] {
            session.long(option, value)?;
        }
        session.string(USERAGENT, "curl/8.0")?;
        session.string(ACCEPT_ENCODING, "gzip, deflate")?;
        session.string(COOKIEFILE, "")?;
        Ok(session)
    }
    unsafe fn set(&self, option: c_int, value: *const c_void) -> Result<()> {
        if unsafe { curl_easy_setopt(self.handle, option, value) } == 0 {
            Ok(())
        } else {
            Err("public transport: curl configuration failed".into())
        }
    }
    fn long(&self, option: c_int, value: c_long) -> Result<()> {
        if unsafe { curl_easy_setopt(self.handle, option, value) } == 0 {
            Ok(())
        } else {
            Err("public transport: curl configuration failed".into())
        }
    }
    fn string(&self, option: c_int, value: &str) -> Result<()> {
        let value = CString::new(value).map_err(|_| "public transport: invalid request")?;
        unsafe { self.set(option, value.as_ptr().cast()) }
    }
    pub fn fetch(
        &mut self,
        path: &str,
        method: &str,
        data: Option<&str>,
        headers: &[(&str, &str)],
        follow: bool,
    ) -> Result<Response> {
        self.fetch_content_type(path, method, data, headers, follow, "application/json")
    }
    pub fn post_plain(&mut self, path: &str, data: &str) -> Result<Response> {
        self.fetch_content_type(path, "POST", Some(data), &[], true, "text/plain")
    }
    fn fetch_content_type(
        &mut self,
        path: &str,
        method: &str,
        data: Option<&str>,
        headers: &[(&str, &str)],
        follow: bool,
        content_type: &str,
    ) -> Result<Response> {
        let url = self.root.clone() + path;
        let label = path.split('?').next().unwrap_or(path);
        let retry = matches!(method, "GET" | "HEAD");
        let mut list = Headers(ptr::null_mut());
        for (key, value) in headers
            .iter()
            .copied()
            .filter(|(key, _)| data.is_none() || !key.eq_ignore_ascii_case("content-type"))
            .chain(data.map(|_| ("Content-Type", content_type)))
        {
            if key.is_empty()
                || !key.bytes().all(|v| v.is_ascii_alphanumeric() || v == b'-')
                || value.contains(['\r', '\n'])
            {
                return Err(format!("public transport: {method} {label} request failed"));
            }
            let line = CString::new(format!("{key}: {value}"))
                .map_err(|_| format!("public transport: {method} {label} request failed"))?;
            let appended = unsafe { curl_slist_append(list.0, line.as_ptr()) };
            if appended.is_null() {
                return Err("public transport: curl headers allocation failed".into());
            }
            list.0 = appended;
        }
        unsafe {
            self.set(HTTPHEADER, list.0)?;
            self.set(POSTFIELDS, ptr::null())?;
            self.set(CUSTOMREQUEST, ptr::null())?;
        }
        self.long(POSTFIELDSIZE, 0)?;
        self.long(HTTPGET, 1)?;
        self.long(NOBODY, c_long::from(method == "HEAD"))?;
        self.string(URL, &url)?;
        self.long(FOLLOWLOCATION, c_long::from(follow))?;
        if method == "POST" {
            self.long(POST, 1)?;
        } else if !matches!(method, "GET" | "HEAD") {
            self.string(CUSTOMREQUEST, method)?;
        }
        let bytes = data.unwrap_or("").as_bytes();
        if data.is_some() || method == "POST" {
            self.long(
                POSTFIELDSIZE,
                bytes
                    .len()
                    .try_into()
                    .map_err(|_| "public transport: invalid request size")?,
            )?;
            unsafe {
                self.set(POSTFIELDS, bytes.as_ptr().cast())?;
            }
            if method != "POST" {
                self.string(CUSTOMREQUEST, method)?;
            }
        }
        let mut sent = 0;
        let started = Instant::now();
        let mut failure_code = 0;
        let mut attempts = 0;
        for attempt in 0..2 {
            let socket = self.transfer.socket;
            *self.transfer = Transfer::new(self.handle);
            self.transfer.socket = socket;
            self.string(COOKIELIST, "ALL")?;
            // A failed reused GET can have one internal curl reconnect. Never
            // replay a consequential request on a stale pooled connection.
            self.long(FRESH_CONNECT, c_long::from(!retry || attempt > 0))?;
            attempts += 1;
            let code = unsafe { curl_easy_perform(self.handle) };
            failure_code = code;
            let mut redirects: c_long = 0;
            if unsafe { curl_easy_getinfo(self.handle, REDIRECT_COUNT, &mut redirects) } != 0 {
                return Err("public transport: missing redirect count".into());
            }
            // Completed redirect hops do not spend the failed target's read
            // retry. Still count curl's internal stale-connection reconnect.
            sent += self.transfer.requests.saturating_sub(redirects as u32);
            if code == 0 {
                let mut status: c_long = 0;
                if unsafe { curl_easy_getinfo(self.handle, RESPONSE_CODE, &mut status) } != 0 {
                    return Err("public transport: missing HTTP status".into());
                }
                self.transfer.response.status = status
                    .try_into()
                    .map_err(|_| "public transport: invalid HTTP status")?;
                return Ok(std::mem::take(&mut self.transfer.response));
            }
            if [35, 51, 58, 60, 77, 83, 90].contains(&code) {
                return Err(format!(
                    "public transport: {method} {label} TLS validation failed curl_code={code} elapsed_millis={}",
                    started.elapsed().as_millis()
                ));
            }
            // A connection timeout before any HTTP request is safe to retry.
            // Count every redirect hop here: an already submitted POST must
            // never be replayed after its redirect target fails to connect.
            let connection_retry = code == 28 && self.transfer.requests == 0;
            if (!retry && !connection_retry) || sent >= 2 {
                break;
            }
        }
        Err(format!(
            "public transport: {method} {label} failed after {attempts} attempt(s) curl_code={failure_code} elapsed_millis={}",
            started.elapsed().as_millis()
        ))
    }
}
