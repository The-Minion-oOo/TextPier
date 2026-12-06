use std::io;

#[cfg(windows)]
use std::ffi::OsString;
#[cfg(windows)]
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_SET_VALUE},
};

#[cfg(windows)]
use crate::START_HIDDEN;

#[cfg(windows)]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const VALUE_NAME: &str = "TextPier";

#[cfg(windows)]
pub fn is_enabled(app: &tauri::AppHandle) -> io::Result<bool> {
    let value = current_value()?;
    if crate::storage::is_portable(app) {
        return launch_command().map(|command| value.as_ref() == Some(&command));
    }
    Ok(value.is_some())
}

#[cfg(windows)]
fn launch_command() -> io::Result<OsString> {
    let mut command = OsString::from("\"");
    command.push(std::env::current_exe()?);
    command.push(format!("\" {START_HIDDEN}"));
    Ok(command)
}

#[cfg(windows)]
fn current_value() -> io::Result<Option<OsString>> {
    match RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN_KEY)
        .and_then(|key| key.get_value(VALUE_NAME))
    {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(windows)]
pub fn set_enabled(enabled: bool) -> io::Result<()> {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    if enabled {
        user.create_subkey(RUN_KEY)?
            .0
            .set_value(VALUE_NAME, &launch_command()?)
    } else {
        match user
            .open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)
            .and_then(|key| key.delete_value(VALUE_NAME))
        {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }
}

#[cfg(windows)]
pub fn quote_existing_entry() -> io::Result<()> {
    let mut legacy = std::env::current_exe()?.into_os_string();
    legacy.push(format!(" {START_HIDDEN}"));
    if current_value()?.as_ref() == Some(&legacy) {
        set_enabled(true)?;
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn is_enabled(_: &tauri::AppHandle) -> io::Result<bool> {
    Ok(false)
}

#[cfg(not(windows))]
pub fn set_enabled(_: bool) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Start at login is only available on Windows.",
    ))
}
