use std::ffi::OsStr;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use serde::Serialize;
use windows_sys::Win32::Foundation::{CloseHandle, FALSE, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::Security::Authentication::Identity::{GetUserNameExW, NameDisplay};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetDiskFreeSpaceExW, SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_NORMAL,
    FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::{
    PropertyStandardQuery, StorageDeviceSeekPenaltyProperty, DEVICE_SEEK_PENALTY_DESCRIPTOR,
    IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_PROPERTY_QUERY,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
    TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE};
use windows_sys::Win32::UI::Shell::{
    FOLDERID_Downloads, ILCreateFromPathW, ILFree, SHChangeNotify, SHGetKnownFolderPath,
    SHOpenFolderAndSelectItems, ShellExecuteExW, SEE_MASK_NOASYNC, SHCNE_UPDATEITEM, SHCNF_PATHW,
    SHELLEXECUTEINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, SetForegroundWindow, ASFW_ANY, SW_SHOWNORMAL,
};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize)]
pub struct DiskStats {
    pub kind: String,
    pub drive: String,
    pub free: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct NetStats {
    pub connected: bool,
    pub link_bps: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct UserStats {
    pub name: String,
}

pub fn to_wide_str(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

/// Strip `\\?\` prefix for clean UI display and legacy Shell APIs.
pub fn clean_display_path(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\");
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        s
    }
}

/// Prefix `\\?\` on absolute Windows paths so paths > 260 chars work everywhere.
pub fn to_long_path(p: &Path) -> PathBuf {
    let s = p.to_string_lossy().replace('/', "\\");
    if s.starts_with(r"\\?\") {
        return PathBuf::from(s);
    }
    if let Some(unc) = s.strip_prefix(r"\\") {
        return PathBuf::from(format!(r"\\?\UNC\{unc}"));
    }
    if s.len() >= 2 && s.as_bytes()[1] == b':' {
        return PathBuf::from(format!(r"\\?\{s}"));
    }
    PathBuf::from(s)
}

pub fn file_exists(p: &Path) -> bool {
    std::fs::metadata(to_long_path(p)).map(|m| m.is_file()).unwrap_or(false)
}

/// Marks a staging directory (like `.tubing-part`) as hidden on Windows so Explorer stays clean.
pub fn hide_directory(p: &Path) {
    let wide = to_wide_str(&to_long_path(p).to_string_lossy());
    unsafe {
        let _ = SetFileAttributesW(wide.as_ptr(), FILE_ATTRIBUTE_HIDDEN);
    }
}

/// Tells Windows Explorer to refresh its cached thumbnail/metadata for `path`.
pub fn notify_shell_item_updated(p: &Path) {
    let clean = clean_display_path(p);
    let wide = to_wide_str(&clean);
    unsafe {
        SHChangeNotify(SHCNE_UPDATEITEM as i32, SHCNF_PATHW, wide.as_ptr() as *const _, null());
    }
}

pub fn touch_file_now(p: &Path) {
    if let Ok(f) = std::fs::OpenOptions::new().write(true).open(to_long_path(p)) {
        let _ = f.set_times(std::fs::FileTimes::new().set_modified(std::time::SystemTime::now()));
    }
}

/* ---------- Win32 Native Clipboard Sequence & Unicode Text Reader ---------- */
pub fn clipboard_sequence_number() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

pub fn read_clipboard_unicode_text() -> Option<String> {
    const CF_UNICODETEXT_FMT: u32 = 13;
    unsafe {
        if OpenClipboard(null_mut()) == FALSE {
            return None;
        }
        let mut result = None;
        let hdata = GetClipboardData(CF_UNICODETEXT_FMT);
        if !hdata.is_null() {
            let ptr = GlobalLock(hdata) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while len < 8192 && *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                result = Some(String::from_utf16_lossy(slice));
                let _ = GlobalUnlock(hdata);
            }
        }
        let _ = CloseClipboard();
        result
    }
}

/* ---------- Per-download Windows Job Object ---------- */
pub struct JobObject {
    handle: usize,
}

impl JobObject {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let job = CreateJobObjectW(null(), null());
            if job.is_null() {
                return Err("CreateJobObjectW failed".into());
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if ok == FALSE {
                CloseHandle(job);
                return Err("SetInformationJobObject failed".into());
            }
            Ok(Self { handle: job as usize })
        }
    }

    pub fn assign_pid(&self, pid: u32) -> Result<(), String> {
        unsafe {
            let proc = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, FALSE, pid);
            if proc.is_null() {
                return Err(format!("OpenProcess({pid}) failed"));
            }
            let ok = AssignProcessToJobObject(self.handle as HANDLE, proc);
            CloseHandle(proc);
            if ok == FALSE {
                return Err(format!("AssignProcessToJobObject({pid}) failed"));
            }
            Ok(())
        }
    }

    pub fn kill(&self) {
        if self.handle != 0 {
            unsafe {
                TerminateJobObject(self.handle as HANDLE, 1);
            }
        }
    }
}

impl Drop for JobObject {
    fn drop(&mut self) {
        if self.handle != 0 {
            unsafe {
                TerminateJobObject(self.handle as HANDLE, 1);
                CloseHandle(self.handle as HANDLE);
            }
            self.handle = 0;
        }
    }
}

/* ---------- Default Windows Downloads\Tubing folder ---------- */
pub fn default_downloads_folder() -> PathBuf {
    unsafe {
        let mut pwstr: *mut u16 = null_mut();
        let hr = SHGetKnownFolderPath(&FOLDERID_Downloads, 0, null_mut(), &mut pwstr);
        if hr == 0 && !pwstr.is_null() {
            let mut len = 0usize;
            while *pwstr.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(pwstr, len);
            let base = PathBuf::from(std::ffi::OsString::from_wide(slice));
            CoTaskMemFree(pwstr as *const _);
            return base.join("Tubing");
        }
    }
    let profile = std::env::var("USERPROFILE").unwrap_or_else(|_| r"C:\Users\Public".into());
    PathBuf::from(profile).join("Downloads").join("Tubing")
}

/* ---------- Disk free/total + SSD/HDD detection ---------- */
pub fn disk_info(folder: &Path) -> DiskStats {
    let clean = clean_display_path(folder);
    let drive = if clean.len() >= 2 && clean.as_bytes()[1] == b':' {
        clean[..2].to_uppercase()
    } else {
        "C:".to_string()
    };
    let root_wide = to_wide_str(&format!("{drive}\\"));
    let mut free_avail: u64 = 0;
    let mut total: u64 = 0;
    let mut total_free: u64 = 0;
    unsafe {
        GetDiskFreeSpaceExW(
            root_wide.as_ptr(),
            &mut free_avail,
            &mut total,
            &mut total_free,
        );
    }
    let kind = detect_drive_kind(&drive);
    DiskStats {
        kind,
        drive,
        free: free_avail,
        total: total.max(1),
    }
}

fn detect_drive_kind(drive: &str) -> String {
    let vol = to_wide_str(&format!(r"\\.\{drive}"));
    unsafe {
        let h = CreateFileW(
            vol.as_ptr(),
            0, // metadata-only query: no admin rights required
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            null_mut(),
        );
        if h == INVALID_HANDLE_VALUE || h.is_null() {
            return "SSD".into();
        }
        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceSeekPenaltyProperty,
            QueryType: PropertyStandardQuery,
            AdditionalParameters: [0],
        };
        let mut desc: DEVICE_SEEK_PENALTY_DESCRIPTOR = std::mem::zeroed();
        let mut bytes: u32 = 0;
        let ok = DeviceIoControl(
            h,
            IOCTL_STORAGE_QUERY_PROPERTY,
            &query as *const _ as *const _,
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            &mut desc as *mut _ as *mut _,
            std::mem::size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32,
            &mut bytes,
            null_mut(),
        );
        CloseHandle(h);
        if ok != FALSE && bytes as usize >= std::mem::size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() {
            if desc.IncursSeekPenalty != 0 {
                "HDD".into()
            } else {
                "SSD".into()
            }
        } else {
            "SSD".into()
        }
    }
}

/* ---------- Network status + link speed via GetIfTable2 ---------- */
pub fn net_info() -> NetStats {
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = null_mut();
        if GetIfTable2(&mut table) != 0 || table.is_null() {
            return NetStats { connected: false, link_bps: 0 };
        }
        let count = (*table).NumEntries as usize;
        let rows_ptr = (*table).Table.as_ptr();
        let rows: &[MIB_IF_ROW2] = std::slice::from_raw_parts(rows_ptr, count);

        let mut connected = false;
        let mut best_speed: u64 = 0;
        for r in rows {
            // Skip software loopback (24) and tunnel (131) adapters
            if r.Type == 24 || r.Type == 131 {
                continue;
            }
            if r.OperStatus == IfOperStatusUp {
                let rx = if r.ReceiveLinkSpeed < 1_000_000_000_000 { r.ReceiveLinkSpeed } else { 0 };
                let tx = if r.TransmitLinkSpeed < 1_000_000_000_000 { r.TransmitLinkSpeed } else { 0 };
                let spd = rx.max(tx);
                if spd > 0 {
                    connected = true;
                    // Prefer hardware NICs over virtual switches when possible
                    let is_physical = r.InterfaceAndOperStatusFlags._bitfield & 0x1 != 0; // HardwareInterface bit 0
                    if is_physical && spd >= 10_000_000 {
                        best_speed = best_speed.max(spd);
                    } else if best_speed == 0 {
                        best_speed = spd;
                    }
                }
            }
        }
        FreeMibTable(table as *const _);
        NetStats {
            connected,
            link_bps: best_speed,
        }
    }
}

/* ---------- Windows display / account name ---------- */
pub fn user_info() -> UserStats {
    unsafe {
        let mut buf = vec![0u16; 256];
        let mut size = buf.len() as u32;
        if GetUserNameExW(NameDisplay, buf.as_mut_ptr(), &mut size) != 0 && size > 0 {
            let s = String::from_utf16_lossy(&buf[..size as usize]).trim().to_string();
            if !s.is_empty() {
                // Use first name or concise display name if reasonable
                return UserStats { name: s };
            }
        }
    }
    let fallback = std::env::var("USERNAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "User".into());
    UserStats { name: fallback }
}

/* ---------- Open File & Show in Folder with foreground handoff ---------- */
pub fn open_file_foreground(path: &Path) -> Result<(), String> {
    if !file_exists(path) {
        return Err("FILE_NOT_FOUND".into());
    }
    let clean = clean_display_path(path);
    let target = if clean.encode_utf16().count() >= 250 {
        to_long_path(path).to_string_lossy().to_string()
    } else {
        clean
    };
    let verb = to_wide_str("open");
    let file = to_wide_str(&target);

    unsafe {
        AllowSetForegroundWindow(ASFW_ANY);
        let mut sei: SHELLEXECUTEINFOW = std::mem::zeroed();
        sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.fMask = SEE_MASK_NOASYNC;
        sei.lpVerb = verb.as_ptr();
        sei.lpFile = file.as_ptr();
        sei.nShow = SW_SHOWNORMAL;
        if ShellExecuteExW(&mut sei) == FALSE {
            return Err("Failed to open file in default application.".into());
        }
    }
    Ok(())
}

pub fn show_in_folder_foreground(path: &Path) -> Result<(), String> {
    if !file_exists(path) {
        return Err("FILE_NOT_FOUND".into());
    }
    let clean = clean_display_path(path);

    unsafe {
        AllowSetForegroundWindow(ASFW_ANY);
        let _ = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);

        let wide = to_wide_str(&clean);
        let pidl = ILCreateFromPathW(wide.as_ptr());
        if !pidl.is_null() {
            let hr = SHOpenFolderAndSelectItems(pidl, 0, null(), 0);
            ILFree(pidl);
            if hr == 0 {
                nudge_explorer_foreground();
                return Ok(());
            }
        }

        // Fallback for >260-char paths where ILCreateFromPathW returns null
        let explorer = to_wide_str("explorer.exe");
        let verb = to_wide_str("open");
        let long_str = to_long_path(path).to_string_lossy().to_string();
        let params = to_wide_str(&format!("/select,\"{long_str}\""));
        let mut sei: SHELLEXECUTEINFOW = std::mem::zeroed();
        sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.fMask = SEE_MASK_NOASYNC;
        sei.lpVerb = verb.as_ptr();
        sei.lpFile = explorer.as_ptr();
        sei.lpParameters = params.as_ptr();
        sei.nShow = SW_SHOWNORMAL;
        if ShellExecuteExW(&mut sei) == FALSE {
            return Err("Failed to open File Explorer.".into());
        }
        nudge_explorer_foreground();
    }
    Ok(())
}

unsafe fn nudge_explorer_foreground() {
    let cls = to_wide_str("CabinetWClass");
    let hwnd = unsafe { FindWindowW(cls.as_ptr(), null()) };
    if !hwnd.is_null() {
        unsafe {
            SetForegroundWindow(hwnd);
        }
    }
}

/* ---------- YYYYMMDD upload_date -> file modified time ---------- */
pub fn apply_upload_date_mtime(path: &Path, yyyymmdd: &str) -> Result<(), String> {
    let s = yyyymmdd.trim();
    if s.len() != 8 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(());
    }
    let y: i64 = s[0..4].parse().map_err(|_| "bad year")?;
    let m: i64 = s[4..6].parse().map_err(|_| "bad month")?;
    let d: i64 = s[6..8].parse().map_err(|_| "bad day")?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return Ok(());
    }
    let days = days_from_civil(y, m, d);
    // 12:00:00 UTC so the calendar date stays identical across user timezones
    let unix_secs = days * 86_400 + 12 * 3_600;
    let mtime = if unix_secs >= 0 {
        std::time::UNIX_EPOCH + std::time::Duration::from_secs(unix_secs as u64)
    } else {
        std::time::UNIX_EPOCH - std::time::Duration::from_secs((-unix_secs) as u64)
    };
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(to_long_path(path))
        .map_err(|e| e.to_string())?;
    f.set_times(std::fs::FileTimes::new().set_modified(mtime))
        .map_err(|e| e.to_string())
}

/// Howard Hinnant's civil-from/to-days algorithm (days since 1970-01-01).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
