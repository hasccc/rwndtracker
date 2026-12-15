use crate::ffi;

pub struct InstanceGuard {
    handle: ffi::HANDLE,
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                ffi::CloseHandle(self.handle);
            }
        }
    }
}

pub fn try_acquire_instance(name: &str) -> Option<InstanceGuard> {
    let wide = ffi::to_wide(name);
    let handle = unsafe { ffi::CreateMutexW(std::ptr::null_mut(), 0, wide.as_ptr()) };
    if handle.is_null() {
        let err = unsafe { ffi::GetLastError() };
        tracing::warn!("[instance] CreateMutexW falló (err={err})");
        return None;
    }
    let already = unsafe { ffi::GetLastError() } == ffi::ERROR_ALREADY_EXISTS;
    if already {
        unsafe {
            ffi::CloseHandle(handle);
        }
        return None;
    }
    Some(InstanceGuard { handle })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_acquire_fails_while_first_holds() {
        let a = try_acquire_instance("Local\\RWNDTrackerTestDouble");
        assert!(a.is_some(), "primera adquisición debe funcionar");
        let b = try_acquire_instance("Local\\RWNDTrackerTestDouble");
        assert!(
            b.is_none(),
            "segunda adquisición debe fallar con el guard vivo"
        );
        drop(a);
        let c = try_acquire_instance("Local\\RWNDTrackerTestDouble");
        assert!(c.is_some(), "tras soltar el guard debe re-adquirirse");
        drop(c);
    }
}
