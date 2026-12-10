//! Start the bundled RustyWX desktop runtime without changing the HATOS base.

use std::{env, io, os::unix::process::CommandExt, path::Path, process::Command};

fn main() -> io::Result<()> {
    let executable = env::current_exe()?;
    let payload = executable
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "RustyWX package directory"))?;
    let runtime = payload.join("runtime");
    let mut command = Command::new(runtime.join("ld-linux-x86-64.so.2"));
    command
        .arg("--library-path")
        .arg(&runtime)
        .arg(payload.join("bin/rustywx"))
        .args(env::args_os().skip(1))
        .env("ICED_BACKEND", "tiny-skia");
    if env::var_os("XKB_CONFIG_ROOT").is_none() {
        command.env("XKB_CONFIG_ROOT", runtime.join("xkb"));
    }
    if env::var_os("SSL_CERT_FILE").is_none() {
        command.env("SSL_CERT_FILE", runtime.join("ca-certificates.crt"));
    }
    if let Some(data) = env::var_os("HATOS_APP_DATA_DIR") {
        let data = Path::new(&data);
        command
            .env("XDG_DATA_HOME", data.join("share"))
            .env("XDG_CONFIG_HOME", data.join("config"))
            .env("XDG_CACHE_HOME", data.join("cache"));
    }
    Err(command.exec())
}
