use std::{
    env,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

const PACKAGE_MAGIC: &[u8; 8] = b"CTRPKG01";
const FOOTER_SIZE: u64 = 16;
const RUNTIME_VERSION: &str = "60fps-v6";

pub struct RuntimePaths {
    pub emulator_dir: PathBuf,
    pub game_path: PathBuf,
}

pub fn prepare() -> Result<RuntimePaths, String> {
    let executable =
        env::current_exe().map_err(|error| format!("No se pudo localizar CTR Online: {error}"))?;
    let Some((payload_start, payload_length)) = embedded_payload(&executable)? else {
        return Ok(development_paths());
    };

    let base = runtime_base()?;
    let destination = base.join(format!("runtime-{RUNTIME_VERSION}"));
    let marker = destination.join(".ready");
    if !marker.is_file() {
        extract(
            &executable,
            payload_start,
            payload_length,
            &base,
            &destination,
        )?;
    }

    Ok(RuntimePaths {
        emulator_dir: destination.join("emulator"),
        game_path: destination.join("game").join("ctr-60fps.cue"),
    })
}

fn development_paths() -> RuntimePaths {
    let emulator = option_env!("CTR_EMULATOR_DIR").unwrap_or("emulator");
    let game = option_env!("CTR_GAME_PATH").unwrap_or("CTR.cue");
    RuntimePaths {
        emulator_dir: PathBuf::from(emulator),
        game_path: PathBuf::from(game),
    }
}

fn runtime_base() -> Result<PathBuf, String> {
    if let Some(path) = env::var_os("CTR_RUNTIME_ROOT") {
        return Ok(PathBuf::from(path));
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(path) = env::var_os("XDG_DATA_HOME") {
            return Ok(PathBuf::from(path).join("CTR-Online"));
        }
        let home = env::var_os("HOME").ok_or_else(|| "Linux no proporcionó HOME".to_string())?;
        return Ok(PathBuf::from(home).join(".local/share/CTR-Online"));
    }
    #[cfg(target_os = "windows")]
    {
        let local = env::var_os("LOCALAPPDATA")
            .ok_or_else(|| "Windows no proporcionó LOCALAPPDATA".to_string())?;
        Ok(PathBuf::from(local).join("CTR-Online"))
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Err("Este sistema operativo todavía no está soportado".to_string())
    }
}

fn embedded_payload(executable: &Path) -> Result<Option<(u64, u64)>, String> {
    let mut file =
        File::open(executable).map_err(|error| format!("No se pudo leer CTR Online: {error}"))?;
    let size = file
        .metadata()
        .map_err(|error| format!("No se pudo medir CTR Online: {error}"))?
        .len();
    if size < FOOTER_SIZE {
        return Ok(None);
    }
    file.seek(SeekFrom::End(-(FOOTER_SIZE as i64)))
        .map_err(|error| format!("No se pudo leer el paquete: {error}"))?;
    let mut magic = [0_u8; 8];
    file.read_exact(&mut magic)
        .map_err(|error| format!("No se pudo leer el paquete: {error}"))?;
    if &magic != PACKAGE_MAGIC {
        return Ok(None);
    }
    let mut length = [0_u8; 8];
    file.read_exact(&mut length)
        .map_err(|error| format!("No se pudo leer el paquete: {error}"))?;
    let payload_length = u64::from_le_bytes(length);
    if payload_length > size - FOOTER_SIZE {
        return Err("El ejecutable está incompleto o dañado".into());
    }
    Ok(Some((size - FOOTER_SIZE - payload_length, payload_length)))
}

fn extract(
    executable: &Path,
    payload_start: u64,
    payload_length: u64,
    base: &Path,
    destination: &Path,
) -> Result<(), String> {
    fs::create_dir_all(base)
        .map_err(|error| format!("No se pudo crear la caché del juego: {error}"))?;
    let partial = base.join(format!(".runtime-{RUNTIME_VERSION}-{}", std::process::id()));
    if partial.exists() {
        fs::remove_dir_all(&partial)
            .map_err(|error| format!("No se pudo reparar la caché: {error}"))?;
    }
    fs::create_dir_all(&partial)
        .map_err(|error| format!("No se pudo preparar la caché: {error}"))?;

    let reader = EmbeddedReader::new(executable, payload_start, payload_length)
        .map_err(|error| format!("No se pudo abrir el paquete: {error}"))?;
    let mut archive = zip::ZipArchive::new(reader)
        .map_err(|error| format!("El paquete del juego no es válido: {error}"))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("No se pudo leer el paquete: {error}"))?;
        let Some(relative) = entry.enclosed_name() else {
            return Err("El paquete contiene una ruta no válida".into());
        };
        let output = partial.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&output)
                .map_err(|error| format!("No se pudo crear {}: {error}", output.display()))?;
            continue;
        }
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("No se pudo crear {}: {error}", parent.display()))?;
        }
        let mut target = File::create(&output)
            .map_err(|error| format!("No se pudo extraer {}: {error}", output.display()))?;
        io::copy(&mut entry, &mut target)
            .map_err(|error| format!("No se pudo extraer {}: {error}", output.display()))?;
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&output, fs::Permissions::from_mode(mode)).map_err(|error| {
                format!(
                    "No se pudieron restaurar los permisos de {}: {error}",
                    output.display()
                )
            })?;
        }
    }
    fs::write(partial.join(".ready"), RUNTIME_VERSION)
        .map_err(|error| format!("No se pudo finalizar la caché: {error}"))?;

    match fs::rename(&partial, destination) {
        Ok(()) => Ok(()),
        Err(_) if destination.join(".ready").is_file() => {
            let _ = fs::remove_dir_all(&partial);
            Ok(())
        }
        Err(error) => Err(format!("No se pudo activar el juego: {error}")),
    }
}

struct EmbeddedReader {
    file: File,
    start: u64,
    length: u64,
    position: u64,
}

impl EmbeddedReader {
    fn new(path: &Path, start: u64, length: u64) -> io::Result<Self> {
        let mut file = File::open(path)?;
        file.seek(SeekFrom::Start(start))?;
        Ok(Self {
            file,
            start,
            length,
            position: 0,
        })
    }
}

impl Read for EmbeddedReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let remaining = self.length.saturating_sub(self.position);
        if remaining == 0 {
            return Ok(0);
        }
        let allowed = usize::try_from(remaining.min(buffer.len() as u64)).unwrap_or(buffer.len());
        let read = self.file.read(&mut buffer[..allowed])?;
        self.position += read as u64;
        Ok(read)
    }
}

impl Seek for EmbeddedReader {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        let next = match position {
            SeekFrom::Start(offset) => i128::from(offset),
            SeekFrom::Current(offset) => i128::from(self.position) + i128::from(offset),
            SeekFrom::End(offset) => i128::from(self.length) + i128::from(offset),
        };
        if next < 0 || next > i128::from(self.length) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "seek fuera del paquete",
            ));
        }
        self.position = next as u64;
        self.file
            .seek(SeekFrom::Start(self.start + self.position))?;
        Ok(self.position)
    }
}
