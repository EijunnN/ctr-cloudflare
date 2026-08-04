use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{api::Session, runtime};
const HOST_GAME_PORT: u16 = 31200;
const PROXY_PORT_BASE: u16 = 31201;

pub fn launch(session: &Session) -> Result<(), String> {
    let paths = runtime::prepare()?;
    let directory = paths.emulator_dir.as_path();
    #[cfg(target_os = "windows")]
    let executable_name = if session.slot == 0 {
        "ctr-host.exe"
    } else {
        "ctr-guest.exe"
    };
    #[cfg(target_os = "linux")]
    let executable_name = if session.slot == 0 {
        "usr/bin/ctr-host"
    } else {
        "usr/bin/ctr-guest"
    };
    let executable = directory.join(executable_name);
    if !executable.is_file() {
        return Err(format!(
            "No se encontró el motor de juego: {}",
            executable.display()
        ));
    }

    let bootstrap = bootstrap_config(session, &paths.game_path);
    let bootstrap_path = PathBuf::from(format!("{}.netplay", executable.display()));
    fs::write(bootstrap_path, bootstrap)
        .map_err(|error| format!("No se pudo preparar el juego: {error}"))?;
    Command::new(&executable)
        .current_dir(directory)
        .spawn()
        .map_err(|error| format!("No se pudo iniciar CTR: {error}"))?;
    Ok(())
}

fn bootstrap_config(session: &Session, game_path: &Path) -> String {
    if session.slot == 0 {
        format!(
            "role=host\ngame={}\nnickname={}\nport={HOST_GAME_PORT}\n",
            game_path.display(),
            session.nickname
        )
    } else {
        let proxy_port = PROXY_PORT_BASE + u16::from(session.slot);
        format!(
            "role=guest\ngame={}\nnickname={}\nremote=127.0.0.1\nport={proxy_port}\n",
            game_path.display(),
            session.nickname
        )
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::bootstrap_config;
    use crate::api::Session;

    fn session(slot: u8) -> Session {
        Session {
            room_code: "ABCDEFGH".into(),
            token: "token".into(),
            slot,
            nickname: "Crash".into(),
        }
    }

    #[test]
    fn host_binds_the_private_game_port() {
        let config = bootstrap_config(&session(0), Path::new("CTR.cue"));
        assert!(config.contains("role=host"));
        assert!(config.contains("port=31200"));
    }

    #[test]
    fn guest_connects_to_its_local_proxy() {
        let config = bootstrap_config(&session(1), Path::new("CTR.cue"));
        assert!(config.contains("role=guest"));
        assert!(config.contains("remote=127.0.0.1"));
        assert!(config.contains("port=31202"));
    }
}
