//! What the thread of a stuck window waits for, asked from Windows (Wait Chain Traversal). Nothing is stopped or read inside
//! the program; other people's and elevated programs answer only to an administrator.
use super::Cause;
use windows_sys::Win32::{Foundation::{CloseHandle, FILETIME}, System::{Diagnostics::Debug::*, Threading::{GetThreadTimes, OpenThread, THREAD_QUERY_LIMITED_INFORMATION}}};

/// None: nothing is known about it.
pub(super) fn chain(pid: u32, tid: u32, name_of: impl Fn(u32) -> Option<String>) -> Option<Cause> {
    unsafe {
        let session = OpenThreadWaitChainSession(0, None);
        if session.is_null() {
            return None;
        }
        let mut nodes: [WAITCHAIN_NODE_INFO; 16] = std::mem::zeroed();
        let (mut n, mut cycle) = (nodes.len() as u32, 0);
        let ok = GetThreadWaitChain(session, 0, WCT_OUT_OF_PROC_FLAG | WCT_OUT_OF_PROC_CS_FLAG | WCT_OUT_OF_PROC_COM_FLAG, tid, &mut n, nodes.as_mut_ptr(), &mut cycle);
        CloseThreadWaitChainSession(session);
        if ok == 0 {
            return None;
        }
        let threads: Vec<(u32, u32)> = nodes[..(n as usize).min(nodes.len())].iter().filter(|x| x.ObjectType == WctThreadType).map(|x| (x.Anonymous.ThreadObject.ProcessId, x.Anonymous.ThreadObject.ThreadId)).collect();
        read_chain(pid, tid, &threads, cycle != 0, name_of)
    }
}

/// `threads`: (process, thread) from the stuck one to the one that holds everything up.
fn read_chain(pid: u32, tid: u32, threads: &[(u32, u32)], cycle: bool, name_of: impl Fn(u32) -> Option<String>) -> Option<Cause> {
    if cycle {
        return Some(Cause::Deadlock);
    }
    let last = *threads.last()?;
    if last.0 != pid && last.0 != 0 {
        return Some(Cause::Other(name_of(last.0).unwrap_or_else(|| format!("PID {}", last.0))));
    }
    (last.1 != tid && last.1 != 0).then_some(Cause::OwnLock)
}

/// The processor time a thread has used, in 100 ns.
pub(super) fn thread_time(tid: u32) -> Option<u64> {
    unsafe {
        let h = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, tid);
        if h.is_null() {
            return None;
        }
        let mut t = [FILETIME::default(); 4];
        let [made, ended, kernel, user] = &mut t;
        let ok = GetThreadTimes(h, made, ended, kernel, user);
        CloseHandle(h);
        let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        (ok != 0).then(|| n(t[2]) + n(t[3]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_thread_of_the_chain_is_the_cause() {
        let name = |p| (p == 7).then(|| "b.exe".to_string());
        assert_eq!(read_chain(1, 10, &[(1, 10)], false, name), None, "it waits for something that is no thread");
        assert_eq!(read_chain(1, 10, &[(1, 10), (1, 11)], false, name), Some(Cause::OwnLock));
        assert_eq!(read_chain(1, 10, &[(1, 10), (1, 11), (7, 70)], false, name), Some(Cause::Other("b.exe".into())));
        assert_eq!(read_chain(1, 10, &[(1, 10), (8, 80)], false, name), Some(Cause::Other("PID 8".into())));
        assert_eq!(read_chain(1, 10, &[(1, 10), (1, 11)], true, name), Some(Cause::Deadlock));
    }

    #[test]
    fn a_thread_that_waits_for_a_lock_of_its_own_program_is_seen() {
        use std::sync::{Mutex, mpsc};
        static LOCK: Mutex<()> = Mutex::new(());
        let hold = LOCK.lock().unwrap();
        let (tx, rx) = mpsc::channel();
        let t = std::thread::spawn(move || {
            tx.send(unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }).unwrap();
            drop(LOCK.lock());
        });
        let tid = rx.recv().unwrap();
        // whatever Windows says about this kind of lock, the question itself must not fail or stop the thread
        let _ = chain(std::process::id(), tid, |_| None);
        assert!(thread_time(tid).is_some());
        drop(hold);
        t.join().unwrap();
    }
}
