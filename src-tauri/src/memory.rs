#[cfg(any(windows, test))]
struct Process {
    id: u32,
    parent: u32,
    webview: bool,
}

#[cfg(any(windows, test))]
fn process_tree(root: u32, processes: &[Process]) -> Vec<u32> {
    use std::collections::{HashMap, HashSet};

    let mut children = HashMap::<u32, Vec<&Process>>::new();
    for process in processes {
        children.entry(process.parent).or_default().push(process);
    }
    let mut included = vec![root];
    let mut seen = HashSet::from([root]);
    let mut pending = vec![root];
    while let Some(parent) = pending.pop() {
        for process in children.get(&parent).into_iter().flatten() {
            if seen.insert(process.id) {
                pending.push(process.id);
                if process.webview {
                    included.push(process.id);
                }
            }
        }
    }
    included
}

pub fn megabytes(bytes: u64) -> String {
    format!("{} MB", (bytes as f64 / 1_000_000.0).round())
}

#[cfg(windows)]
pub fn private_working_set() -> Option<u64> {
    use std::mem::size_of;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE},
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2},
            Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    };

    struct OwnedHandle(HANDLE);
    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            // Only successfully opened handles enter this wrapper.
            unsafe { CloseHandle(self.0) };
        }
    }

    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return None;
    }
    let snapshot = OwnedHandle(snapshot);
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    if unsafe { Process32FirstW(snapshot.0, &mut entry) } == 0 {
        return None;
    }
    let mut processes = Vec::new();
    loop {
        let end = entry.szExeFile.iter().position(|&ch| ch == 0)?;
        let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
        processes.push(Process {
            id: entry.th32ProcessID,
            parent: entry.th32ParentProcessID,
            webview: name.eq_ignore_ascii_case("msedgewebview2.exe"),
        });
        if unsafe { Process32NextW(snapshot.0, &mut entry) } == 0 {
            break;
        }
    }

    process_tree(std::process::id(), &processes)
        .into_iter()
        .try_fold(0_u64, |sum, id| {
            let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id) };
            if process.is_null() {
                return None;
            }
            let process = OwnedHandle(process);
            let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
            let mut counters = PROCESS_MEMORY_COUNTERS_EX2 {
                cb: size,
                ..Default::default()
            };
            // The buffer and size request the private working set field on supported Windows builds.
            if unsafe { K32GetProcessMemoryInfo(process.0, (&raw mut counters).cast(), size) } == 0
            {
                return None;
            }
            sum.checked_add(counters.PrivateWorkingSetSize as u64)
        })
        .filter(|sum| *sum > 0)
}

#[cfg(not(windows))]
pub fn private_working_set() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_both_webview_trees_and_excludes_unrelated_processes() {
        let data = [
            (2, 1, true),
            (3, 2, true),
            (4, 1, false),
            (5, 4, true),
            (6, 2, false),
            (7, 99, true),
            (1, 5, false),
        ];
        let processes: Vec<_> = data
            .into_iter()
            .map(|(id, parent, webview)| Process {
                id,
                parent,
                webview,
            })
            .collect();
        let mut tree = process_tree(1, &processes);
        tree.sort_unstable();
        assert_eq!(tree, [1, 2, 3, 5]);
    }

    #[test]
    fn formats_decimal_megabytes_to_the_nearest_whole_number() {
        assert_eq!(megabytes(0), "0 MB");
        assert_eq!(megabytes(181_499_999), "181 MB");
        assert_eq!(megabytes(181_500_000), "182 MB");
    }
}
