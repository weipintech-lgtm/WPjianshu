use tracing::{info, warn};

/// Triggers an OS-native screen lock.
pub fn lock_local_screen() {
    info!("Executing synchronized screen lock");
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("pmset")
            .arg("displaysleepnow")
            .spawn();
    }
    #[cfg(target_os = "windows")]
    {
        unsafe {
            windows_sys::Win32::System::Shutdown::LockWorkStation();
        }
    }
}

/// Triggers an OS-native system sleep.
pub fn sleep_local_machine() {
    info!("Executing synchronized system sleep");
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("pmset")
            .arg("sleepnow")
            .spawn();
    }
    #[cfg(target_os = "windows")]
    {
        unsafe {
            windows_sys::Win32::System::Power::SetSuspendState(0, 0, 0);
        }
    }
}

/// Non-intrusive Monitor Dimming controller (ShareMouse Pro feature).
/// Uses OS display gamma transfer curves so inactive screens dim smoothly without
/// blocking clicks or requiring overlay windows. Automatically restores on Drop.
pub struct MonitorDimmer {
    currently_dimmed: bool,
}

impl MonitorDimmer {
    pub fn new() -> Self {
        Self {
            currently_dimmed: false,
        }
    }

    pub fn is_dimmed(&self) -> bool {
        self.currently_dimmed
    }

    pub fn set_dimmed(&mut self, dimmed: bool, opacity: f32) {
        if dimmed == self.currently_dimmed && !dimmed {
            return;
        }
        let clamped_opacity = opacity.clamp(0.0, 0.75);
        if dimmed {
            let brightness = (1.0 - clamped_opacity).clamp(0.25, 1.0);
            platform_dim::apply_brightness(brightness);
            self.currently_dimmed = true;
        } else {
            platform_dim::restore_brightness();
            self.currently_dimmed = false;
        }
    }
}

impl Drop for MonitorDimmer {
    fn drop(&mut self) {
        if self.currently_dimmed {
            platform_dim::restore_brightness();
        }
    }
}

#[cfg(target_os = "macos")]
mod platform_dim {
    use super::*;

    extern "C" {
        fn CGGetOnlineDisplayList(
            max_displays: u32,
            online_displays: *mut u32,
            display_count: *mut u32,
        ) -> i32;
        fn CGSetDisplayTransferByFormula(
            display: u32,
            red_min: f32,
            red_max: f32,
            red_gamma: f32,
            green_min: f32,
            green_max: f32,
            green_gamma: f32,
            blue_min: f32,
            blue_max: f32,
            blue_gamma: f32,
        ) -> i32;
        fn CGDisplayRestoreColorSyncSettings();
    }

    pub fn apply_brightness(scale: f32) {
        unsafe {
            let mut displays = [0u32; 16];
            let mut count = 0u32;
            if CGGetOnlineDisplayList(16, displays.as_mut_ptr(), &mut count) == 0 {
                for &d in &displays[..count as usize] {
                    let err = CGSetDisplayTransferByFormula(
                        d, 0.0, scale, 1.0, 0.0, scale, 1.0, 0.0, scale, 1.0,
                    );
                    if err != 0 {
                        warn!("CGSetDisplayTransferByFormula returned error {err}");
                    }
                }
            }
        }
    }

    pub fn restore_brightness() {
        unsafe {
            CGDisplayRestoreColorSyncSettings();
        }
    }
}

#[cfg(target_os = "windows")]
mod platform_dim {
    use windows_sys::Win32::Graphics::Gdi::{GetDC, ReleaseDC};
    use windows_sys::Win32::UI::ColorSystem::SetDeviceGammaRamp;

    pub fn apply_brightness(scale: f32) {
        let mut ramp = [[0u16; 256]; 3];
        for i in 0..256 {
            let val = ((i as f32 * 256.0) * scale).clamp(0.0, 65535.0) as u16;
            ramp[0][i] = val;
            ramp[1][i] = val;
            ramp[2][i] = val;
        }
        unsafe {
            let hdc = GetDC(std::ptr::null_mut());
            if !hdc.is_null() {
                SetDeviceGammaRamp(hdc, ramp.as_ptr() as *const _);
                ReleaseDC(std::ptr::null_mut(), hdc);
            }
        }
    }

    pub fn restore_brightness() {
        apply_brightness(1.0);
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform_dim {
    pub fn apply_brightness(_scale: f32) {}
    pub fn restore_brightness() {}
}
