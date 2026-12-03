use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{BufRead, BufReader, Cursor, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, State};
use zip::ZipArchive;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VersionManifest {
    versions: Vec<VersionManifestEntry>,
}

#[derive(Debug, Deserialize)]
struct VersionManifestEntry {
    id: String,
    url: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceRuntime {
    pub instance_name: String,
    pub status: String,
    pub pid: Option<u32>,
    pub exit_code: Option<i32>,
    pub logs: Vec<String>,
}

struct ManagedGame {
    child: Arc<Mutex<std::process::Child>>,
    runtime: Arc<Mutex<InstanceRuntime>>,
}

#[derive(Default)]
pub struct GameSupervisor {
    games: Mutex<HashMap<String, ManagedGame>>,
}

#[derive(Debug, Deserialize)]
struct AssetIndex {
    objects: HashMap<String, AssetObject>,
}

#[derive(Debug, Deserialize)]
struct AssetObject {
    hash: String,
    size: u64,
}

fn find_on_path(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path).find_map(|directory| {
            let candidate = directory.join(name);
            candidate.is_file().then_some(candidate)
        })
    })
}

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn java_major_from_output(output: &str) -> Option<u64> {
    let version = output
        .lines()
        .find(|line| line.to_ascii_lowercase().contains("version"))?
        .split('"')
        .nth(1)?;
    let mut parts = version.split('.');
    let first = parts.next()?.parse::<u64>().ok()?;
    if first == 1 {
        parts.next()?.parse().ok()
    } else {
        Some(first)
    }
}

fn java_major(java: &Path) -> Option<u64> {
    let mut command = Command::new(java);
    command
        .arg("-version")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().ok()?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    java_major_from_output(&text)
}

fn add_java_candidates(directory: &Path, candidates: &mut Vec<PathBuf>) {
    for executable in ["java.exe", "javaw.exe"] {
        let candidate = directory.join("bin").join(executable);
        if candidate.is_file() {
            candidates.push(candidate);
        }
    }
}

fn find_java(required_major: u64) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(java_home) = std::env::var("JAVA_HOME") {
        add_java_candidates(Path::new(&java_home), &mut candidates);
    }

    let executables = if cfg!(windows) {
        vec!["java.exe", "javaw.exe"]
    } else {
        vec!["java"]
    };
    for executable in executables {
        if let Some(java) = find_on_path(executable) {
            candidates.push(java);
        }
    }

    #[cfg(windows)]
    for root in [
        r"C:\Program Files\Java",
        r"C:\Program Files\Eclipse Adoptium",
        r"C:\Program Files\Microsoft",
    ] {
        if let Ok(entries) = fs::read_dir(root) {
            for entry in entries.flatten() {
                add_java_candidates(&entry.path(), &mut candidates);
            }
        }
    }

    candidates.dedup();
    candidates
        .into_iter()
        .find(|candidate| java_major(candidate) == Some(required_major))
}

fn required_java_major(version_json: &Value, minecraft_version: &str) -> u64 {
    if let Some(major) = version_json
        .get("javaVersion")
        .and_then(|value| value.get("majorVersion"))
        .and_then(Value::as_u64)
    {
        return major;
    }

    let mut parts = minecraft_version
        .split('.')
        .filter_map(|part| part.parse::<u64>().ok());
    let major = parts.next().unwrap_or(1);
    let minor = parts.next().unwrap_or(21);
    if major != 1 || minor >= 21 {
        21
    } else if minor >= 18 {
        17
    } else if minor == 17 {
        16
    } else {
        8
    }
}

fn find_runtime_java(directory: &Path) -> Option<PathBuf> {
    let direct = directory.join("bin").join("java.exe");
    if direct.is_file() {
        return Some(direct);
    }
    fs::read_dir(directory)
        .ok()?
        .flatten()
        .map(|entry| entry.path().join("bin").join("java.exe"))
        .find(|candidate| candidate.is_file())
}

async fn ensure_java(
    client: &Client,
    required_major: u64,
    data_root: &Path,
) -> Result<PathBuf, String> {
    if let Some(java) = find_java(required_major) {
        return Ok(java);
    }

    let runtime_dir = data_root
        .join("runtimes")
        .join(format!("java-{required_major}"));
    if runtime_dir.exists() {
        let java = find_runtime_java(&runtime_dir)
            .filter(|candidate| java_major(candidate) == Some(required_major))
            .ok_or_else(|| {
                format!(
                    "O runtime Java {required_major} existente está incompleto em {}.",
                    runtime_dir.display()
                )
            })?;
        return Ok(java);
    }

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("Não foi possível preparar o runtime Java: {error}"))?
        .as_nanos();
    let staging = data_root.join("runtimes").join(format!(
        ".java-{required_major}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir(&staging)
        .map_err(|error| format!("Não foi possível criar o runtime Java: {error}"))?;

    let result = async {
        let url = format!(
            "https://api.adoptium.net/v3/binary/latest/{required_major}/ga/windows/x64/jre/hotspot/normal/eclipse"
        );
        let bytes = client
            .get(url)
            .send()
            .await
            .map_err(|error| format!("Não foi possível baixar o Java {required_major}: {error}"))?
            .error_for_status()
            .map_err(|error| format!("O servidor recusou o Java {required_major}: {error}"))?
            .bytes()
            .await
            .map_err(|error| format!("Não foi possível ler o Java {required_major}: {error}"))?;
        let mut archive = ZipArchive::new(Cursor::new(bytes))
            .map_err(|error| format!("O arquivo do Java {required_major} é inválido: {error}"))?;
        let mut extracted_bytes = 0_u64;
        for index in 0..archive.len() {
            let mut entry = archive
                .by_index(index)
                .map_err(|error| format!("Não foi possível ler o arquivo do Java: {error}"))?;
            extracted_bytes = extracted_bytes.saturating_add(entry.size());
            if extracted_bytes > 1024 * 1024 * 1024 {
                return Err("O runtime Java excede o limite de extração de 1 GB.".to_string());
            }
            let Some(relative_path) = entry.enclosed_name() else {
                return Err("O arquivo do runtime Java contém um caminho inválido.".to_string());
            };
            let output_path = staging.join(relative_path);
            if entry.is_dir() {
                fs::create_dir_all(&output_path).map_err(|error| {
                    format!("Não foi possível criar {}: {error}", output_path.display())
                })?;
            } else {
                if let Some(parent) = output_path.parent() {
                    fs::create_dir_all(parent).map_err(|error| {
                        format!("Não foi possível criar {}: {error}", parent.display())
                    })?;
                }
                let mut output = File::create(&output_path).map_err(|error| {
                    format!("Não foi possível criar {}: {error}", output_path.display())
                })?;
                std::io::copy(&mut entry, &mut output).map_err(|error| {
                    format!("Não foi possível extrair {}: {error}", output_path.display())
                })?;
            }
        }

        if find_runtime_java(&staging).is_none() {
            return Err(format!("O arquivo baixado não contém o Java {required_major}."));
        }
        fs::rename(&staging, &runtime_dir)
            .map_err(|error| format!("Não foi possível instalar o Java {required_major}: {error}"))?;
        find_runtime_java(&runtime_dir)
            .filter(|candidate| java_major(candidate) == Some(required_major))
            .ok_or_else(|| format!("O Java {required_major} instalado não pôde ser verificado."))
    }
    .await;

    if result.is_err() {
        if let Err(error) = fs::remove_dir_all(&staging) {
            eprintln!("Não foi possível limpar o runtime Java temporário: {error}");
        }
    }
    result
}

async fn download_file(client: &Client, url: &str, destination: &Path) -> Result<(), String> {
    if destination.is_file() {
        return Ok(());
    }
    fs::create_dir_all(destination.parent().unwrap_or_else(|| Path::new(".")))
        .map_err(|error| format!("Não foi possível criar o diretório de download: {error}"))?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|error| format!("Não foi possível baixar {url}: {error}"))?
        .error_for_status()
        .map_err(|error| format!("O servidor recusou o download {url}: {error}"))?;
    let bytes = response
        .bytes()
        .await
        .map_err(|error| format!("Não foi possível ler o download {url}: {error}"))?;
    let mut file = File::create(destination)
        .map_err(|error| format!("Não foi possível criar {}: {error}", destination.display()))?;
    file.write_all(&bytes)
        .map_err(|error| format!("Não foi possível salvar {}: {error}", destination.display()))
}

async fn prepare_assets(
    client: &Client,
    version_json: &Value,
    data_root: &Path,
) -> Result<String, String> {
    let asset_index = version_json
        .get("assetIndex")
        .ok_or_else(|| "O perfil do Minecraft não define o índice de assets.".to_string())?;
    let index_id = asset_index
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| "O índice de assets do Minecraft não tem um identificador.".to_string())?;
    let index_url = asset_index
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| "O índice de assets do Minecraft não tem um endereço.".to_string())?;
    if !index_url.starts_with("https://") {
        return Err("O endereço do índice de assets não é HTTPS.".to_string());
    }

    let assets_dir = data_root.join("assets");
    let index_path = assets_dir.join("indexes").join(format!("{index_id}.json"));
    download_file(client, index_url, &index_path).await?;
    let index_bytes = fs::read(&index_path)
        .map_err(|error| format!("Não foi possível ler {}: {error}", index_path.display()))?;
    let index: AssetIndex = serde_json::from_slice(&index_bytes)
        .map_err(|error| format!("O índice de assets é inválido: {error}"))?;

    for object in index.objects.values() {
        if object.hash.len() != 40 || !object.hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("O índice de assets contém um hash inválido.".to_string());
        }
        let destination = assets_dir
            .join("objects")
            .join(&object.hash[..2])
            .join(&object.hash);
        if destination.is_file() {
            continue;
        }
        let url = format!(
            "https://resources.download.minecraft.net/{}/{}",
            &object.hash[..2],
            object.hash
        );
        download_file(client, &url, &destination).await?;
        let downloaded_size = fs::metadata(&destination)
            .map_err(|error| format!("Não foi possível verificar um asset baixado: {error}"))?
            .len();
        if downloaded_size != object.size {
            return Err(format!(
                "Um asset do Minecraft foi baixado com tamanho inválido: {}",
                object.hash
            ));
        }
    }

    Ok(index_id.to_string())
}

fn library_allowed(library: &Value) -> bool {
    let Some(rules) = library.get("rules").and_then(Value::as_array) else {
        return true;
    };
    let mut allowed = false;
    for rule in rules {
        let current_os = match std::env::consts::OS {
            "windows" => "windows",
            "macos" => "osx",
            other => other,
        };
        let applies = rule
            .get("os")
            .and_then(|os| os.get("name"))
            .and_then(Value::as_str)
            .map(|name| name == current_os)
            .unwrap_or(true);
        if applies {
            allowed = rule.get("action").and_then(Value::as_str) == Some("allow");
        }
    }
    allowed
}

fn native_classifier(library: &Value) -> Option<String> {
    let os = match std::env::consts::OS {
        "windows" => "windows",
        "macos" => "osx",
        other => other,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "64",
        "aarch64" => "arm64",
        _ => "32",
    };
    library
        .get("natives")
        .and_then(|natives| natives.get(os))
        .and_then(Value::as_str)
        .map(|classifier| classifier.replace("${arch}", arch))
        .or_else(|| {
            ["64", "-64", ""]
                .iter()
                .map(|suffix| {
                    if suffix.starts_with('-') {
                        format!("natives-{os}{suffix}")
                    } else {
                        format!("natives-{os}{suffix}")
                    }
                })
                .find(|classifier| {
                    library
                        .get("downloads")
                        .and_then(|downloads| downloads.get("classifiers"))
                        .and_then(|classifiers| classifiers.get(classifier))
                        .is_some()
                })
        })
}

fn append_argument_value(value: &Value, arguments: &mut Vec<String>) {
    match value {
        Value::String(value) => arguments.push(value.clone()),
        Value::Array(values) => {
            for value in values {
                append_argument_value(value, arguments);
            }
        }
        _ => {}
    }
}

fn argument_allowed(argument: &Value, features: &HashMap<&str, bool>) -> bool {
    let Some(rules) = argument.get("rules").and_then(Value::as_array) else {
        return true;
    };
    let mut allowed = false;
    for rule in rules {
        let current_os = match std::env::consts::OS {
            "windows" => "windows",
            "macos" => "osx",
            other => other,
        };
        let os_matches = rule
            .get("os")
            .map(|os| {
                os.get("name")
                    .and_then(Value::as_str)
                    .map(|name| name == current_os)
                    .unwrap_or(true)
                    && os
                        .get("arch")
                        .and_then(Value::as_str)
                        .map(|arch| arch == std::env::consts::ARCH)
                        .unwrap_or(true)
            })
            .unwrap_or(true);
        let features_match = rule
            .get("features")
            .and_then(Value::as_object)
            .map(|required| {
                required.iter().all(|(feature, expected)| {
                    let expected = expected.as_bool().unwrap_or(false);
                    features.get(feature.as_str()).copied().unwrap_or(false) == expected
                })
            })
            .unwrap_or(true);
        if os_matches && features_match {
            allowed = rule.get("action").and_then(Value::as_str) == Some("allow");
        }
    }
    allowed
}

fn version_arguments(
    version_json: &Value,
    category: &str,
    replacements: &HashMap<&str, String>,
    features: &HashMap<&str, bool>,
) -> Vec<String> {
    let mut arguments = Vec::new();
    if let Some(values) = version_json
        .get("arguments")
        .and_then(|arguments| arguments.get(category))
        .and_then(Value::as_array)
    {
        for value in values {
            if let Some(value) = value.as_str() {
                arguments.push(value.to_string());
            } else if argument_allowed(value, features) {
                if let Some(value) = value.get("value") {
                    append_argument_value(value, &mut arguments);
                }
            }
        }
    }

    for argument in &mut arguments {
        for (placeholder, value) in replacements {
            *argument = argument.replace(&format!("${{{placeholder}}}"), value);
        }
    }
    arguments
}

fn game_arguments(
    version_json: &Value,
    replacements: &HashMap<&str, String>,
    features: &HashMap<&str, bool>,
) -> Vec<String> {
    let mut arguments = version_arguments(version_json, "game", replacements, features);
    if arguments.is_empty() {
        if let Some(legacy) = version_json
            .get("minecraftArguments")
            .and_then(Value::as_str)
        {
            arguments.extend(legacy.split_whitespace().map(str::to_string));
            for argument in &mut arguments {
                for (placeholder, value) in replacements {
                    *argument = argument.replace(&format!("${{{placeholder}}}"), value);
                }
            }
        }
    }
    arguments
}

fn merge_fabric_profile(
    base_profile: &Value,
    fabric_profile: &mut Value,
    expected_base: &str,
) -> Result<(), String> {
    let inherited_from = fabric_profile
        .get("inheritsFrom")
        .and_then(Value::as_str)
        .unwrap_or(expected_base);
    if inherited_from != expected_base {
        return Err(format!(
            "O perfil Fabric herda de {inherited_from}, mas a versão selecionada é {expected_base}."
        ));
    }

    let mut merged_libraries = fabric_profile
        .get("libraries")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if let Some(base_libraries) = base_profile.get("libraries").and_then(Value::as_array) {
        merged_libraries.extend(base_libraries.iter().cloned());
    }

    let mut merged_arguments = base_profile
        .get("arguments")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(fabric_arguments) = fabric_profile.get("arguments").and_then(Value::as_object) {
        for (category, fabric_values) in fabric_arguments {
            if category == "jvm" || category == "game" {
                let mut values = merged_arguments
                    .get(category)
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if let Some(fabric_values) = fabric_values.as_array() {
                    values.extend(fabric_values.iter().cloned());
                    merged_arguments.insert(category.clone(), Value::Array(values));
                } else {
                    merged_arguments.insert(category.clone(), fabric_values.clone());
                }
            } else {
                merged_arguments.insert(category.clone(), fabric_values.clone());
            }
        }
    }

    let profile = fabric_profile
        .as_object_mut()
        .ok_or_else(|| "O perfil Fabric não é um objeto JSON válido.".to_string())?;
    profile.insert(
        "inheritsFrom".to_string(),
        Value::String(expected_base.to_string()),
    );
    profile.insert("libraries".to_string(), Value::Array(merged_libraries));
    if !merged_arguments.is_empty() {
        profile.insert("arguments".to_string(), Value::Object(merged_arguments));
    }
    if profile.get("mainClass").and_then(Value::as_str).is_none() {
        if let Some(main_class) = base_profile.get("mainClass") {
            profile.insert("mainClass".to_string(), main_class.clone());
        }
    }
    for key in ["downloads", "assetIndex", "minecraftArguments"] {
        if profile.get(key).is_none() {
            if let Some(value) = base_profile.get(key) {
                profile.insert(key.to_string(), value.clone());
            }
        }
    }
    Ok(())
}

fn library_artifact(library: &Value, libraries_dir: &Path) -> Option<(PathBuf, Option<String>)> {
    let name = library.get("name").and_then(Value::as_str)?;
    let (coordinates, extension) = name.split_once('@').unwrap_or((name, "jar"));
    if extension.is_empty() || !extension.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return None;
    }
    let parts: Vec<&str> = coordinates.split(':').collect();
    if !(3..=4).contains(&parts.len())
        || parts
            .iter()
            .any(|part| part.is_empty() || part.contains('/') || part.contains('\\'))
    {
        return None;
    }
    let group_path = parts[0].split('.').collect::<Vec<_>>();
    if group_path.iter().any(|part| part.is_empty()) {
        return None;
    }
    let classifier = parts
        .get(3)
        .map(|classifier| format!("-{classifier}"))
        .unwrap_or_default();
    let relative_path = format!(
        "{}/{}/{}/{}-{}{}.{}",
        group_path.join("/"),
        parts[1],
        parts[2],
        parts[1],
        parts[2],
        classifier,
        extension
    );
    let artifact = library
        .get("downloads")
        .and_then(|downloads| downloads.get("artifact"));
    let relative_path = artifact
        .and_then(|artifact| artifact.get("path"))
        .and_then(Value::as_str)
        .unwrap_or(&relative_path);
    if relative_path.contains('\\')
        || Path::new(relative_path).is_absolute()
        || Path::new(relative_path)
            .components()
            .any(|component| !matches!(component, std::path::Component::Normal(_)))
    {
        return None;
    }
    let path = libraries_dir.join(relative_path);
    let download_url = artifact
        .and_then(|artifact| artifact.get("url"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| {
            library
                .get("url")
                .and_then(Value::as_str)
                .filter(|url| url.starts_with("https://"))
                .map(|base_url| {
                    format!(
                        "{}/{}",
                        base_url.trim_end_matches('/'),
                        relative_path.replace('\\', "/")
                    )
                })
        });
    Some((path, download_url))
}

fn redacted_command_line(java: &Path, arguments: &[String]) -> String {
    let mut redacted = Vec::with_capacity(arguments.len());
    let mut redact_next = false;
    for argument in arguments {
        if redact_next {
            redacted.push("<redacted>".to_string());
            redact_next = false;
        } else if argument.eq_ignore_ascii_case("--accessToken") {
            redacted.push(argument.clone());
            redact_next = true;
        } else if let Some((flag, _)) = argument.split_once('=') {
            if flag.eq_ignore_ascii_case("--accessToken") {
                redacted.push(format!("{flag}=<redacted>"));
            } else {
                redacted.push(argument.clone());
            }
        } else {
            redacted.push(argument.clone());
        }
    }
    format!("Java: {:?} {:?}", java.to_string_lossy(), redacted)
}

fn append_log_line(log: &Arc<Mutex<File>>, runtime: &Arc<Mutex<InstanceRuntime>>, line: String) {
    let write_error = match log.lock() {
        Ok(mut file) => writeln!(file, "{line}")
            .and_then(|_| file.flush())
            .err()
            .map(|error| error.to_string()),
        Err(error) => Some(error.to_string()),
    };
    if let Ok(mut runtime) = runtime.lock() {
        if let Some(error) = write_error {
            runtime.logs.push(format!(
                "[launcher] Não foi possível salvar um log: {error}"
            ));
        }
        runtime.logs.push(line);
        let overflow = runtime.logs.len().saturating_sub(500);
        runtime.logs.drain(..overflow);
    }
}

fn capture_output(
    output: impl std::io::Read + Send + 'static,
    label: &'static str,
    log: Arc<Mutex<File>>,
    runtime: Arc<Mutex<InstanceRuntime>>,
) {
    thread::spawn(move || {
        let mut reader = BufReader::new(output);
        if let Err(error) = read_output_lines(&mut reader, |line| {
            append_log_line(&log, &runtime, format!("[{label}] {line}"));
        }) {
            append_log_line(
                &log,
                &runtime,
                format!("[launcher] Não foi possível ler {label}: {error}"),
            );
        }
    });
}

fn read_output_lines(
    reader: &mut impl BufRead,
    mut on_line: impl FnMut(String),
) -> std::io::Result<()> {
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        if reader.read_until(b'\n', &mut bytes)? == 0 {
            return Ok(());
        }
        let line = String::from_utf8_lossy(&bytes);
        on_line(
            line.trim_end_matches(|character| character == '\r' || character == '\n')
                .to_string(),
        );
    }
}

fn read_log_tail(path: &Path) -> Result<Vec<String>, String> {
    match fs::read(path) {
        Ok(contents) => Ok(String::from_utf8_lossy(&contents)
            .lines()
            .rev()
            .take(500)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(str::to_string)
            .collect()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(format!("Não foi possível ler {}: {error}", path.display())),
    }
}

#[tauri::command]
pub async fn launch_minecraft(
    app: AppHandle,
    supervisor: State<'_, GameSupervisor>,
    instance_name: String,
    minecraft_version: String,
    loader: String,
    storage_mode: String,
    account_uuid: String,
    memory_gb: u32,
    server_address: Option<String>,
    window_width: Option<u32>,
    window_height: Option<u32>,
) -> Result<InstanceRuntime, String> {
    if minecraft_version.trim().is_empty() {
        return Err("Selecione uma versão do Minecraft.".to_string());
    }
    let launch_account =
        crate::accounts::prepare_minecraft_launch_account(&app, &account_uuid).await?;
    let username = launch_account.username.clone();
    let uuid = launch_account.uuid.clone();

    let data_root = crate::paths::data_root(&app)?;
    let instance_safe = crate::paths::instance_component(&instance_name)?;
    if let Some(game) = supervisor
        .games
        .lock()
        .map_err(|error| format!("Não foi possível consultar os jogos ativos: {error}"))?
        .get(&instance_safe)
    {
        let runtime = game
            .runtime
            .lock()
            .map_err(|error| format!("Não foi possível consultar a instância: {error}"))?;
        if runtime.status == "running" {
            return Err("Esta instância já está em execução.".to_string());
        }
    }
    let game_dir = crate::paths::instance_path(&data_root, &instance_name, &storage_mode)?;
    fs::create_dir_all(&game_dir)
        .map_err(|error| format!("Não foi possível criar a instância: {error}"))?;

    let client = Client::builder()
        .user_agent("Starply/0.1.0")
        .build()
        .map_err(|error| format!("Não foi possível preparar o launcher: {error}"))?;

    let manifest: VersionManifest = client
        .get("https://launchermeta.mojang.com/mc/game/version_manifest_v2.json")
        .send()
        .await
        .map_err(|error| format!("Não foi possível consultar as versões do Minecraft: {error}"))?
        .error_for_status()
        .map_err(|error| format!("A Mojang recusou a consulta: {error}"))?
        .json()
        .await
        .map_err(|error| {
            format!("Não foi possível interpretar as versões do Minecraft: {error}")
        })?;
    let entry = manifest
        .versions
        .iter()
        .find(|entry| entry.id == minecraft_version)
        .ok_or_else(|| format!("A versão {minecraft_version} não está disponível na Mojang."))?;

    let mut version_json: Value = client
        .get(&entry.url)
        .send()
        .await
        .map_err(|error| format!("Não foi possível consultar o perfil da versão: {error}"))?
        .error_for_status()
        .map_err(|error| format!("A Mojang recusou o perfil da versão: {error}"))?
        .json()
        .await
        .map_err(|error| format!("Não foi possível interpretar o perfil da versão: {error}"))?;
    let java_version = required_java_major(&version_json, &minecraft_version);
    let java = ensure_java(&client, java_version, &data_root).await?;

    if loader.eq_ignore_ascii_case("fabric") {
        let profile_url =
            format!("https://meta.fabricmc.net/v2/versions/loader/{minecraft_version}");
        let profiles: Vec<Value> = client
            .get(profile_url)
            .send()
            .await
            .map_err(|error| format!("Não foi possível consultar Fabric: {error}"))?
            .error_for_status()
            .map_err(|error| format!("A meta do Fabric recusou a consulta: {error}"))?
            .json()
            .await
            .map_err(|error| format!("Não foi possível interpretar Fabric: {error}"))?;
        let Some(profile) = profiles.first() else {
            return Err("Nenhum loader Fabric foi encontrado para esta versão.".to_string());
        };
        let loader_version = profile
            .get("loader")
            .and_then(|value| value.get("version"))
            .and_then(Value::as_str)
            .ok_or_else(|| "Fabric não publicou uma versão válida do loader.".to_string())?;
        let profile_url = format!(
            "https://meta.fabricmc.net/v2/versions/loader/{minecraft_version}/{loader_version}/profile/json"
        );
        let fabric_profile: Value = client
            .get(profile_url)
            .send()
            .await
            .map_err(|error| format!("Não foi possível baixar o perfil Fabric: {error}"))?
            .error_for_status()
            .map_err(|error| format!("A meta do Fabric recusou o perfil: {error}"))?
            .json()
            .await
            .map_err(|error| format!("Não foi possível interpretar o perfil Fabric: {error}"))?;
        let mut fabric_profile = fabric_profile;
        merge_fabric_profile(&version_json, &mut fabric_profile, &minecraft_version)?;
        version_json = fabric_profile;
    }

    let main_class = version_json
        .get("mainClass")
        .and_then(Value::as_str)
        .ok_or_else(|| "O perfil do Minecraft não define a classe principal.".to_string())?
        .to_string();
    let asset_index_id = prepare_assets(&client, &version_json, &data_root).await?;
    let versions_dir = data_root
        .join("versions")
        .join(format!("{minecraft_version}-starply"));
    fs::create_dir_all(&versions_dir)
        .map_err(|error| format!("Não foi possível preparar o diretório da versão: {error}"))?;

    let client_download = version_json
        .get("downloads")
        .and_then(|downloads| downloads.get("client"))
        .and_then(|client| client.get("url"))
        .and_then(Value::as_str);
    let client_jar = versions_dir.join("client.jar");
    if let Some(url) = client_download {
        download_file(&client, url, &client_jar).await?;
    } else {
        let vanilla_jar = data_root
            .join("versions")
            .join(&minecraft_version)
            .join(format!("{minecraft_version}.jar"));
        if !vanilla_jar.is_file() {
            let _ = (main_class.as_str(), &vanilla_jar);
            return Err("O Minecraft não possui o arquivo client.jar necessário.".to_string());
        }
        fs::copy(&vanilla_jar, &client_jar)
            .map_err(|error| format!("Não foi possível preparar o client.jar: {error}"))?;
    }

    let mut classpath = vec![client_jar.display().to_string()];
    let libraries_dir = data_root.join("libraries");
    let natives_dir = game_dir.join("natives");
    fs::create_dir_all(&natives_dir)
        .map_err(|error| format!("Não foi possível preparar as bibliotecas nativas: {error}"))?;
    if let Some(libraries) = version_json.get("libraries").and_then(Value::as_array) {
        for library in libraries {
            if !library_allowed(library) {
                continue;
            }
            let Some(name) = library.get("name").and_then(Value::as_str) else {
                continue;
            };
            let parts: Vec<&str> = name.split(':').collect();
            if parts.len() < 3 {
                continue;
            }
            let Some((jar, download_url)) = library_artifact(library, &libraries_dir) else {
                continue;
            };
            if !jar.is_file() {
                if let Some(url) = download_url {
                    download_file(&client, &url, &jar).await?;
                }
            }
            classpath.push(jar.display().to_string());
            if let Some(classifier) = native_classifier(library) {
                if let Some(native) = library
                    .get("downloads")
                    .and_then(|downloads| downloads.get("classifiers"))
                    .and_then(|classifiers| classifiers.get(&classifier))
                {
                    let url = native.get("url").and_then(Value::as_str).ok_or_else(|| {
                        format!("A biblioteca nativa {name} não tem um endereço.")
                    })?;
                    let native_jar = native
                        .get("path")
                        .and_then(Value::as_str)
                        .map(|path| libraries_dir.join(path))
                        .unwrap_or_else(|| natives_dir.join(format!("native-{}.jar", parts[2])));
                    download_file(&client, url, &native_jar).await?;
                    let mut file = File::open(&native_jar).map_err(|error| {
                        format!("Não foi possível abrir {}: {error}", native_jar.display())
                    })?;
                    let mut bytes = Vec::new();
                    file.read_to_end(&mut bytes).map_err(|error| {
                        format!("Não foi possível ler {}: {error}", native_jar.display())
                    })?;
                    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|error| {
                        format!(
                            "A biblioteca nativa {} é inválida: {error}",
                            native_jar.display()
                        )
                    })?;
                    for index in 0..archive.len() {
                        let mut entry = archive.by_index(index).map_err(|error| {
                            format!("Não foi possível ler uma biblioteca nativa: {error}")
                        })?;
                        if !entry.is_dir() {
                            let entry_name = entry.name().to_string();
                            if let Some(filename) = Path::new(&entry_name).file_name() {
                                if !filename.to_string_lossy().starts_with("META-INF") {
                                    let mut contents = Vec::new();
                                    entry.read_to_end(&mut contents).map_err(|error| {
                                        format!("Não foi possível extrair {entry_name}: {error}")
                                    })?;
                                    fs::write(natives_dir.join(filename), contents).map_err(
                                        |error| {
                                            format!(
                                                "Não foi possível salvar a biblioteca nativa: {error}"
                                            )
                                        },
                                    )?;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let mut replacements = HashMap::new();
    replacements.insert("auth_player_name", username.clone());
    replacements.insert("version_name", minecraft_version.clone());
    replacements.insert("game_directory", game_dir.display().to_string());
    replacements.insert(
        "assets_root",
        data_root.join("assets").display().to_string(),
    );
    replacements.insert("assets_index_name", asset_index_id);
    replacements.insert("auth_uuid", uuid.clone());
    replacements.insert("auth_access_token", launch_account.access_token.clone());
    replacements.insert("user_type", launch_account.user_type.clone());
    replacements.insert("version_type", "release".to_string());
    replacements.insert("user_properties", launch_account.user_properties.clone());
    replacements.insert("clientid", launch_account.client_id.clone());
    replacements.insert("auth_xuid", launch_account.xuid.clone());
    replacements.insert("natives_directory", natives_dir.display().to_string());
    replacements.insert(
        "classpath",
        classpath.join(if cfg!(windows) { ";" } else { ":" }),
    );
    replacements.insert(
        "classpath_separator",
        if cfg!(windows) {
            ";".to_string()
        } else {
            ":".to_string()
        },
    );
    replacements.insert("launcher_name", "Starply".to_string());
    replacements.insert("launcher_version", "0.1.0".to_string());
    let custom_resolution = matches!((window_width, window_height), (Some(width), Some(height))
        if (320..=7680).contains(&width) && (240..=4320).contains(&height));
    if custom_resolution {
        replacements.insert(
            "resolution_width",
            window_width.unwrap_or_default().to_string(),
        );
        replacements.insert(
            "resolution_height",
            window_height.unwrap_or_default().to_string(),
        );
    }

    let mut arguments = version_arguments(&version_json, "jvm", &replacements, &HashMap::new());
    arguments.insert(0, format!("-Xmx{}G", memory_gb.max(1)));
    if !arguments
        .iter()
        .any(|argument| argument == "-Djava.net.preferIPv4Stack=true")
    {
        arguments.push("-Djava.net.preferIPv4Stack=true".to_string());
    }
    if !arguments
        .iter()
        .any(|argument| argument.starts_with("-Djava.library.path="))
    {
        arguments.push(format!("-Djava.library.path={}", natives_dir.display()));
    }
    if !arguments
        .iter()
        .any(|argument| argument == "-cp" || argument == "-classpath")
    {
        arguments.push("-cp".to_string());
        arguments.push(replacements["classpath"].clone());
    }
    arguments.push(main_class);
    let mut game_features = HashMap::new();
    game_features.insert("has_custom_resolution", custom_resolution);
    let mut game_args = game_arguments(&version_json, &replacements, &game_features);
    if game_args.is_empty() {
        game_args = vec![
            "--username".to_string(),
            username,
            "--version".to_string(),
            minecraft_version.clone(),
            "--gameDir".to_string(),
            game_dir.display().to_string(),
            "--assetsDir".to_string(),
            data_root.join("assets").display().to_string(),
            "--assetIndex".to_string(),
            replacements["assets_index_name"].clone(),
            "--uuid".to_string(),
            uuid,
            "--accessToken".to_string(),
            launch_account.access_token.clone(),
            "--userType".to_string(),
            launch_account.user_type.clone(),
        ];
    }
    if custom_resolution && !game_args.iter().any(|argument| argument == "--width") {
        if let (Some(width), Some(height)) = (window_width, window_height) {
            game_args.extend([
                "--width".to_string(),
                width.to_string(),
                "--height".to_string(),
                height.to_string(),
            ]);
        }
    }
    arguments.extend(game_args);
    if let Some(server) = server_address.filter(|address| !address.trim().is_empty()) {
        let server = server.trim();
        if let Some((host, port)) = server.rsplit_once(':') {
            if port.parse::<u16>().is_ok() {
                arguments.push("--server".to_string());
                arguments.push(host.to_string());
                arguments.push("--port".to_string());
                arguments.push(port.to_string());
            } else {
                arguments.push("--server".to_string());
                arguments.push(server.to_string());
            }
        } else {
            arguments.push("--server".to_string());
            arguments.push(server.to_string());
        }
    }

    let log_path = data_root.join("logs").join(format!("{instance_safe}.log"));
    let log_file = Arc::new(Mutex::new(
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .map_err(|error| format!("Não foi possível abrir {}: {error}", log_path.display()))?,
    ));
    let runtime = Arc::new(Mutex::new(InstanceRuntime {
        instance_name: instance_name.clone(),
        status: "preparing".to_string(),
        pid: None,
        exit_code: None,
        logs: Vec::new(),
    }));
    append_log_line(
        &log_file,
        &runtime,
        "[launcher] Classpath completo:".to_string(),
    );
    for path in &classpath {
        append_log_line(&log_file, &runtime, format!("[launcher]   {path}"));
        if !Path::new(path).is_file() {
            append_log_line(
                &log_file,
                &runtime,
                format!("[launcher] AVISO: arquivo do classpath não existe: {path}"),
            );
        }
    }
    append_log_line(
        &log_file,
        &runtime,
        format!("[launcher] {}", redacted_command_line(&java, &arguments)),
    );

    let mut command = Command::new(java);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
        .args(arguments)
        .current_dir(&game_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            let message = format!("Não foi possível iniciar o Minecraft: {error}");
            append_log_line(&log_file, &runtime, format!("[launcher] {message}"));
            return Err(message);
        }
    };
    let pid = child.id();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    if let Ok(mut runtime) = runtime.lock() {
        runtime.status = "running".to_string();
        runtime.pid = Some(pid);
    }
    let child = Arc::new(Mutex::new(child));
    if let Some(stdout) = stdout {
        capture_output(stdout, "stdout", log_file.clone(), runtime.clone());
    }
    if let Some(stderr) = stderr {
        capture_output(stderr, "stderr", log_file, runtime.clone());
    }
    supervisor
        .games
        .lock()
        .map_err(|error| format!("Não foi possível registrar a instância: {error}"))?
        .insert(
            instance_safe.clone(),
            ManagedGame {
                child: child.clone(),
                runtime: runtime.clone(),
            },
        );

    let watched_runtime = runtime.clone();
    thread::spawn(move || loop {
        let result = child
            .lock()
            .map_err(|error| error.to_string())
            .and_then(|mut child| child.try_wait().map_err(|error| error.to_string()));
        match result {
            Ok(Some(status)) => {
                if let Ok(mut runtime) = watched_runtime.lock() {
                    runtime.status = if status.success() {
                        "stopped".to_string()
                    } else {
                        "crashed".to_string()
                    };
                    runtime.exit_code = status.code();
                }
                break;
            }
            Ok(None) => thread::sleep(Duration::from_millis(500)),
            Err(error) => {
                if let Ok(mut runtime) = watched_runtime.lock() {
                    runtime.status = "error".to_string();
                    runtime.logs.push(error);
                }
                break;
            }
        }
    });

    runtime
        .lock()
        .map(|runtime| runtime.clone())
        .map_err(|error| format!("Não foi possível consultar o estado do jogo: {error}"))
}

#[tauri::command]
pub fn get_minecraft_runtime(
    app: AppHandle,
    supervisor: State<'_, GameSupervisor>,
    instance_name: String,
) -> Result<InstanceRuntime, String> {
    let instance_safe = crate::paths::instance_component(&instance_name)?;
    let log_path = crate::paths::data_root(&app)?
        .join("logs")
        .join(format!("{instance_safe}.log"));
    if let Some(game) = supervisor
        .games
        .lock()
        .map_err(|error| format!("Não foi possível consultar as instâncias: {error}"))?
        .get(&instance_safe)
    {
        let mut runtime = game
            .runtime
            .lock()
            .map_err(|error| format!("Não foi possível consultar a instância: {error}"))?
            .clone();
        runtime.logs = read_log_tail(&log_path)?;
        return Ok(runtime);
    }

    Ok(InstanceRuntime {
        instance_name,
        status: "stopped".to_string(),
        pid: None,
        exit_code: None,
        logs: read_log_tail(&log_path)?,
    })
}

#[tauri::command]
pub fn stop_minecraft(
    supervisor: State<'_, GameSupervisor>,
    instance_name: String,
) -> Result<InstanceRuntime, String> {
    let instance_safe = crate::paths::instance_component(&instance_name)?;
    let games = supervisor
        .games
        .lock()
        .map_err(|error| format!("Não foi possível consultar as instâncias: {error}"))?;
    let game = games
        .get(&instance_safe)
        .ok_or_else(|| "Esta instância não está em execução.".to_string())?;
    let mut runtime = game
        .runtime
        .lock()
        .map_err(|error| format!("Não foi possível consultar a instância: {error}"))?;
    if runtime.status == "running" {
        game.child
            .lock()
            .map_err(|error| format!("Não foi possível acessar o processo: {error}"))?
            .kill()
            .map_err(|error| format!("Não foi possível parar o Minecraft: {error}"))?;
        runtime.status = "stopping".to_string();
    }
    Ok(runtime.clone())
}

#[tauri::command]
pub fn open_instance_folder(
    app: AppHandle,
    instance_name: String,
    storage_mode: String,
    folder: String,
) -> Result<(), String> {
    if !matches!(folder.as_str(), "mods" | "resourcepacks") {
        return Err("A pasta de conteúdo selecionada é inválida.".to_string());
    }
    let path = crate::paths::instance_dir(&app, &instance_name, &storage_mode)?.join(folder);
    fs::create_dir_all(&path)
        .map_err(|error| format!("Não foi possível criar {}: {error}", path.display()))?;
    #[cfg(target_os = "windows")]
    let result = Command::new("explorer.exe").arg(&path).spawn();
    #[cfg(target_os = "macos")]
    let result = Command::new("open").arg(&path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let result = Command::new("xdg-open").arg(&path).spawn();
    result
        .map(|_| ())
        .map_err(|error| format!("Não foi possível abrir {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::{
        java_major_from_output, library_artifact, merge_fabric_profile, read_output_lines,
        redacted_command_line, required_java_major, InstanceRuntime,
    };
    use serde_json::json;
    use std::{
        io::{BufReader, Cursor},
        path::Path,
        sync::{Arc, Mutex},
    };

    #[test]
    fn invalid_utf8_is_replaced_and_later_output_is_still_read() {
        let output = b"antes\xffdepois\nlinha seguinte\n";
        let mut reader = BufReader::new(Cursor::new(output));
        let mut lines = Vec::new();

        read_output_lines(&mut reader, |line| lines.push(line)).unwrap();

        assert_eq!(
            lines,
            vec![
                "antes\u{fffd}depois".to_string(),
                "linha seguinte".to_string()
            ]
        );
    }

    #[test]
    fn java_requirement_uses_the_mojang_profile_and_parses_legacy_versions() {
        assert_eq!(
            required_java_major(&json!({"javaVersion": {"majorVersion": 17}}), "1.21.1"),
            17
        );
        assert_eq!(required_java_major(&json!({}), "1.16.5"), 8);
        assert_eq!(
            java_major_from_output("openjdk version \"1.8.0_402\""),
            Some(8)
        );
        assert_eq!(
            java_major_from_output("openjdk version \"21.0.6\""),
            Some(21)
        );
    }

    #[test]
    fn invalid_utf8_does_not_mark_the_process_as_ended() {
        let mut reader = BufReader::new(Cursor::new(b"mensagem\xfe\n"));
        let runtime = Arc::new(Mutex::new(InstanceRuntime {
            instance_name: "Teste".to_string(),
            status: "running".to_string(),
            pid: Some(123),
            exit_code: None,
            logs: Vec::new(),
        }));
        let logged_runtime = runtime.clone();

        read_output_lines(&mut reader, |line| {
            if let Ok(mut runtime) = logged_runtime.lock() {
                runtime.logs.push(line);
            }
        })
        .unwrap();

        let runtime = runtime.lock().unwrap();
        assert_eq!(runtime.status, "running");
        assert_eq!(runtime.logs, vec!["mensagem\u{fffd}".to_string()]);
    }

    #[test]
    fn fabric_maven_library_without_downloads_resolves_from_repository_url() {
        let library = json!({
            "name": "net.fabricmc:fabric-loader:0.20.1",
            "url": "https://maven.fabricmc.net/"
        });

        let (path, url) = library_artifact(&library, Path::new("data/libraries")).unwrap();

        assert_eq!(
            path,
            Path::new("data/libraries")
                .join("net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar")
        );
        assert_eq!(
            url.as_deref(),
            Some("https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar")
        );
    }

    #[test]
    fn fabric_profile_inherits_base_libraries_and_arguments() {
        let base = json!({
            "mainClass": "net.minecraft.client.main.Main",
            "downloads": {"client": {"url": "https://example.test/client.jar"}},
            "assetIndex": {"id": "test"},
            "libraries": [{"name": "org.example:base:1.0"}],
            "arguments": {
                "jvm": ["-Xms1G"],
                "game": ["--version", "1.21.11"]
            }
        });
        let mut fabric = json!({
            "inheritsFrom": "1.21.11",
            "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
            "libraries": [{"name": "net.fabricmc:fabric-loader:0.20.1"}],
            "arguments": {
                "jvm": ["-Dfabric=true"],
                "game": []
            }
        });

        merge_fabric_profile(&base, &mut fabric, "1.21.11").unwrap();

        assert_eq!(
            fabric["mainClass"],
            "net.fabricmc.loader.impl.launch.knot.KnotClient"
        );
        assert_eq!(fabric["downloads"], base["downloads"]);
        assert_eq!(fabric["assetIndex"], base["assetIndex"]);
        assert_eq!(fabric["libraries"].as_array().unwrap().len(), 2);
        assert_eq!(
            fabric["arguments"]["jvm"],
            json!(["-Xms1G", "-Dfabric=true"])
        );
        assert_eq!(fabric["arguments"]["game"], json!(["--version", "1.21.11"]));
    }

    #[test]
    fn logged_java_command_redacts_access_tokens() {
        let command = redacted_command_line(
            Path::new("java.exe"),
            &[
                "--accessToken".to_string(),
                "secret-value".to_string(),
                "--accessToken=another-secret".to_string(),
            ],
        );

        assert!(!command.contains("secret-value"));
        assert!(!command.contains("another-secret"));
        assert_eq!(command.matches("<redacted>").count(), 2);
    }
}
