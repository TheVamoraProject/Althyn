//! Just enough libpam to check the current user's password.

use std::ffi::{CStr, CString, c_char, c_int, c_void};

#[repr(C)]
struct Message {
    style: c_int,
    text: *const c_char,
}

#[repr(C)]
struct Response {
    text: *mut c_char,
    retcode: c_int,
}

#[repr(C)]
struct Conv {
    conv: extern "C" fn(c_int, *const *const Message, *mut *mut Response, *mut c_void) -> c_int,
    data: *mut c_void,
}

#[repr(C)]
struct Passwd {
    name: *const c_char,
    passwd: *const c_char,
    uid: u32,
    gid: u32,
    gecos: *const c_char,
    // the other fields are not read
}

unsafe extern "C" {
    fn pam_start(service: *const c_char, user: *const c_char, conv: *const Conv, handle: *mut *mut c_void) -> c_int;
    fn pam_authenticate(handle: *mut c_void, flags: c_int) -> c_int;
    fn pam_acct_mgmt(handle: *mut c_void, flags: c_int) -> c_int;
    fn pam_end(handle: *mut c_void, status: c_int) -> c_int;
    fn calloc(n: usize, size: usize) -> *mut c_void;
    fn strdup(s: *const c_char) -> *mut c_char;
    fn getuid() -> u32;
    fn getpwuid(uid: u32) -> *const Passwd;
}

/// Answers every hidden prompt with the password.
extern "C" fn converse(n: c_int, messages: *const *const Message, responses: *mut *mut Response, data: *mut c_void) -> c_int {
    const PROMPT_ECHO_OFF: c_int = 1;
    const BUF_ERR: c_int = 5;
    // SAFETY: PAM passes `n` messages and frees the malloc'd replies itself.
    unsafe {
        let replies = calloc(n as usize, size_of::<Response>()).cast::<Response>();
        if replies.is_null() {
            return BUF_ERR;
        }
        for i in 0..n as usize {
            if (**messages.add(i)).style == PROMPT_ECHO_OFF {
                (*replies.add(i)).text = strdup(data.cast());
            }
        }
        *responses = replies;
    }
    0
}

pub fn user() -> String {
    // SAFETY: the returned entry is read at once, before any other lookup.
    unsafe {
        let entry = getpwuid(getuid());
        if entry.is_null() {
            return String::new();
        }
        CStr::from_ptr((*entry).name).to_string_lossy().into_owned()
    }
}

/// Howdy alone, written by install.sh when Howdy is set up.
const FACE: &str = "althyn-lock-face";

pub fn has_face() -> bool {
    std::path::Path::new("/etc/pam.d").join(FACE).exists()
}

pub fn check_face() -> bool {
    has_face() && run(FACE, "")
}

/// fprintd alone, written by install.sh when it is installed.
const FINGER: &str = "althyn-lock-finger";

pub fn has_finger() -> bool {
    std::path::Path::new("/etc/pam.d").join(FINGER).exists()
}

/// Blocks until a finger matches, fails too often or times out.
pub fn check_finger() -> bool {
    has_finger() && run(FINGER, "")
}

/// The name from the account's GECOS field, else the login name.
pub fn full_name() -> String {
    // SAFETY: as in `user`.
    let name = unsafe {
        let entry = getpwuid(getuid());
        if entry.is_null() || (*entry).gecos.is_null() {
            String::new()
        } else {
            let gecos = CStr::from_ptr((*entry).gecos).to_string_lossy();
            gecos.split(',').next().unwrap_or_default().trim().to_string()
        }
    };
    if name.is_empty() { user() } else { name }
}

pub fn check(password: &str) -> bool {
    let service = if std::path::Path::new("/etc/pam.d/althyn-lock").exists() { "althyn-lock" } else { "login" };
    !password.is_empty() && run(service, password)
}

fn run(service: &str, password: &str) -> bool {
    let (Ok(service), Ok(user), Ok(password)) = (CString::new(service), CString::new(user()), CString::new(password)) else {
        return false;
    };
    let conv = Conv { conv: converse, data: password.as_ptr() as *mut c_void };
    let mut handle = std::ptr::null_mut();
    // SAFETY: every pointer outlives the transaction, which ends here.
    unsafe {
        if pam_start(service.as_ptr(), user.as_ptr(), &conv, &mut handle) != 0 {
            return false;
        }
        let mut status = pam_authenticate(handle, 0);
        if status == 0 {
            status = pam_acct_mgmt(handle, 0);
        }
        pam_end(handle, status);
        status == 0
    }
}
