//! [`PowerSource`] from the operating system: sysfs on Linux, `pmset` on
//! macOS, `GetSystemPowerStatus` on Windows. Where power cannot be read, it
//! counts as mains.

use picturesque_app::ports::power::PowerSource;

#[derive(Debug, Default, Clone, Copy)]
pub struct SystemPower;

impl PowerSource for SystemPower {
    fn on_battery(&self) -> bool {
        platform::on_battery()
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::path::Path;

    pub(super) fn on_battery() -> bool {
        super::linux_on_battery(Path::new("/sys/class/power_supply"))
    }
}

#[cfg(target_os = "macos")]
mod platform {
    pub(super) fn on_battery() -> bool {
        std::process::Command::new("/usr/bin/pmset")
            .args(["-g", "batt"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .is_some_and(|o| super::pmset_on_battery(&String::from_utf8_lossy(&o.stdout)))
    }
}

#[cfg(windows)]
mod platform {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    /// `ACLineStatus` when the computer is not plugged in.
    const AC_OFFLINE: u8 = 0;

    // The one foreign call in this module: it fills a plain struct we own.
    #[allow(unsafe_code)]
    pub(super) fn on_battery() -> bool {
        let mut status = SYSTEM_POWER_STATUS {
            ACLineStatus: 0,
            BatteryFlag: 0,
            BatteryLifePercent: 0,
            SystemStatusFlag: 0,
            BatteryLifeTime: 0,
            BatteryFullLifeTime: 0,
        };
        // SAFETY: `status` is a valid, writable SYSTEM_POWER_STATUS.
        let ok = unsafe { GetSystemPowerStatus(&mut status) } != 0;
        ok && status.ACLineStatus == AC_OFFLINE
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod platform {
    pub(super) fn on_battery() -> bool {
        false
    }
}

/// On battery when a battery is discharging and no mains supply is online.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn linux_on_battery(supplies: &std::path::Path) -> bool {
    let Ok(entries) = std::fs::read_dir(supplies) else {
        return false;
    };
    let read = |dir: &std::path::Path, name: &str| {
        std::fs::read_to_string(dir.join(name))
            .map(|s| s.trim().to_owned())
            .unwrap_or_default()
    };
    let mut discharging = false;
    for entry in entries.flatten() {
        let dir = entry.path();
        match read(&dir, "type").as_str() {
            "Mains" if read(&dir, "online") == "1" => return false,
            "Battery" if read(&dir, "status") == "Discharging" => discharging = true,
            _ => {}
        }
    }
    discharging
}

/// `pmset -g batt` starts with "Now drawing from 'Battery Power'" or
/// "'AC Power'" (or "'UPS Power'").
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn pmset_on_battery(output: &str) -> bool {
    output
        .lines()
        .next()
        .is_some_and(|line| line.contains("'Battery Power'"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn supply(root: &Path, name: &str, files: &[(&str, &str)]) {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        for (file, value) in files {
            std::fs::write(dir.join(file), format!("{value}\n")).unwrap();
        }
    }

    #[test]
    fn reads_linux_batteries_and_mains() {
        let root = tempfile::tempdir().unwrap();
        // A desktop: no supplies at all.
        assert!(!linux_on_battery(root.path()));
        supply(
            root.path(),
            "BAT0",
            &[("type", "Battery"), ("status", "Discharging")],
        );
        supply(root.path(), "AC", &[("type", "Mains"), ("online", "0")]);
        assert!(linux_on_battery(root.path()));
        supply(root.path(), "AC", &[("type", "Mains"), ("online", "1")]);
        assert!(!linux_on_battery(root.path()));
        assert!(!linux_on_battery(&root.path().join("missing")));
    }

    #[test]
    fn reads_pmset_output() {
        let cases = [
            (
                "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=1)\t80%; discharging; 4:10 remaining present: true\n",
                true,
            ),
            (
                "Now drawing from 'AC Power'\n -InternalBattery-0 (id=1)\t100%; charged; 0:00 remaining present: true\n",
                false,
            ),
            ("Now drawing from 'UPS Power'\n", false),
            // A Mac mini: no battery listed.
            ("Now drawing from 'AC Power'\n", false),
            ("", false),
        ];
        for (output, expected) in cases {
            assert_eq!(pmset_on_battery(output), expected, "{output:?}");
        }
    }
}
