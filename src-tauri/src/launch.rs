use reqwest::Client;
use serde::Deserialize;
use serde_json::Value;
use std::{
    fs::{self, File},
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tauri::{AppHandle, Manager};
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

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VersionJson {
    id: Option<String>,
    main_class: Option<String>,
    minecraft_arguments: Option<String>,
    arguments: Option<Value>,
    downloads: Option<Value>,
    libraries: Option<Vec<Value>>,
    asset_index: Option<Value>,
}

fn minecraft_directory(app: &AppHandle) -> Result<PathBuf, String> {
    #[cfg(windows)]
    if let Some(app_data) = std::env::var_os("APPDATA") {
        return Ok(PathBuf::from(app_data).join(".minecraft"));
    }

    app.path()
        .home_dir()
        .map(|home| home.join(".minecraft"))
        .map_err(|error| format!("Não foi possível localizar o .minecraft: {error}"))
}

fn safe_component(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

fn find_java() -> Result<PathBuf, String> {
    if let Ok(java_home) = std::env::var("JAVA_HOME") {
        let candidate = PathBuf::from(java_home).join("bin").join(if cfg!(windows) {
            "javaw.exe"
        } else {
            "java"
        });
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    let candidates = [
        r"C:\Program Files\Java\jdk-21\bin\javaw.exe",
        r"C:\Program Files\Eclipse Adoptium\jdk-21-hotspot\bin\javaw.exe",
        r"C:\Program Files\Microsoft\jdk-21.0.6.0-hotspot\bin\javaw.exe",
        r"C:\Program Files\Java\jre-21\bin\javaw.exe",
    ];
    for candidate in candidates {
        if Path::new(candidate).is_file() {
            return Ok(PathBuf::from(candidate));
        }
    }

    Err("O Java 21 não foi encontrado. Instale o Java 21 para executar o Minecraft.".to_string())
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

fn library_allowed(library: &Value) -> bool {
    let Some(rules) = library.get("rules").and_then(Value::as_array) else {
        return true;
    };
    let mut allowed = false;
    for rule in rules {
        let applies = rule
            .get("os")
            .and_then(|os| os.get("name"))
            .and_then(Value::as_str)
            .map(|name| name == "windows")
            .unwrap_or(true);
        if applies {
            allowed = rule.get("action").and_then(Value::as_str) == Some("allow");
        }
    }
    allowed
}

#[tauri::command]
pub async fn launch_minecraft(
    app: AppHandle,
    instance_name: String,
    minecraft_version: String,
    loader: String,
    username: String,
    uuid: String,
    memory_gb: u32,
    server_address: Option<String>,
) -> Result<String, String> {
    if minecraft_version.trim().is_empty() {
        return Err("Selecione uma versão do Minecraft.".to_string());
    }
    if username.trim().is_empty() {
        return Err("Adicione uma conta antes de iniciar o Minecraft.".to_string());
    }

    let java = find_java()?;
    let minecraft = minecraft_directory(&app)?;
    let instance_safe = safe_component(&instance_name);
    if instance_safe.is_empty() {
        return Err("O nome da instância é inválido.".to_string());
    }
    let game_dir = minecraft.join("starply-instances").join(&instance_safe);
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

    if loader.eq_ignore_ascii_case("fabric") {
        let vanilla_downloads = version_json.get("downloads").cloned();
        let vanilla_libraries = version_json.get("libraries").cloned();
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
        if !fabric_profile.get("downloads").is_some() {
            if let Some(downloads) = vanilla_downloads {
                if let Some(object) = fabric_profile.as_object_mut() {
                    object.insert("downloads".to_string(), downloads);
                }
            }
        }
        if let Some(vanilla_libraries) = vanilla_libraries {
            if let (Some(fabric_libraries), Some(vanilla_libraries)) = (
                fabric_profile.get("libraries").and_then(Value::as_array),
                vanilla_libraries.as_array(),
            ) {
                let mut merged = fabric_libraries.clone();
                merged.extend(vanilla_libraries.iter().cloned());
                if let Some(object) = fabric_profile.as_object_mut() {
                    object.insert("libraries".to_string(), Value::Array(merged));
                }
            }
        }
        version_json = fabric_profile;
    }

    let main_class = version_json
        .get("mainClass")
        .and_then(Value::as_str)
        .ok_or_else(|| "O perfil do Minecraft não define a classe principal.".to_string())?
        .to_string();
    let versions_dir = minecraft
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
        let vanilla_jar = minecraft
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
    let libraries_dir = minecraft.join("libraries");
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
            let relative = format!(
                "{}{}{}-{}.jar",
                parts[0].replace('.', "/"),
                format!("/{}/", parts[1]),
                parts[1],
                parts[2]
            );
            let jar = libraries_dir.join(relative);
            if let Some(url) = library
                .get("downloads")
                .and_then(|downloads| downloads.get("artifact"))
                .and_then(|artifact| artifact.get("url"))
                .and_then(Value::as_str)
            {
                download_file(&client, url, &jar).await?;
            }
            if jar.is_file() {
                classpath.push(jar.display().to_string());
            }
            if let Some(natives) = library
                .get("downloads")
                .and_then(|downloads| downloads.get("classifiers"))
                .and_then(|classifiers| {
                    classifiers
                        .get("natives-windows")
                        .or_else(|| classifiers.get("natives-windows-64"))
                })
                .and_then(|native| native.get("url"))
                .and_then(Value::as_str)
            {
                let native_name = format!("native-{}.jar", parts[2]);
                let native_jar = natives_dir.join(native_name);
                download_file(&client, natives, &native_jar).await?;
                if native_jar.is_file() {
                    if let Ok(file) = File::open(&native_jar) {
                        let mut bytes = Vec::new();
                        let mut file = file;
                        let _ = file.read_to_end(&mut bytes);
                        if let Ok(mut archive) = ZipArchive::new(Cursor::new(bytes)) {
                            for index in 0..archive.len() {
                                if let Ok(mut entry) = archive.by_index(index) {
                                    if !entry.is_dir() {
                                        let entry_name = entry.name().to_string();
                                        if let Some(name) = Path::new(&entry_name).file_name() {
                                            if !name.to_string_lossy().starts_with("META-INF") {
                                                let mut contents = Vec::new();
                                                if entry.read_to_end(&mut contents).is_ok() {
                                                    let _ =
                                                        fs::write(natives_dir.join(name), contents);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let mut arguments = vec![
        format!("-Xmx{}G", memory_gb.max(1)),
        "-Djava.net.preferIPv4Stack=true".to_string(),
        format!("-Djava.library.path={}", natives_dir.display()),
        "-cp".to_string(),
        classpath.join(";"),
        main_class,
        "--username".to_string(),
        username,
        "--version".to_string(),
        minecraft_version.clone(),
        "--gameDir".to_string(),
        game_dir.display().to_string(),
        "--assetsDir".to_string(),
        minecraft.join("assets").display().to_string(),
        "--assetIndex".to_string(),
        minecraft_version.clone(),
        "--uuid".to_string(),
        uuid,
        "--accessToken".to_string(),
        "00000000000000000000000000000000".to_string(),
        "--userType".to_string(),
        "offline".to_string(),
    ];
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

    let mut command = Command::new(java);
    command
        .args(arguments)
        .current_dir(&game_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let child = command
        .spawn()
        .map_err(|error| format!("Não foi possível iniciar o Minecraft: {error}"))?;
    Ok(format!("Minecraft iniciado com PID {}", child.id()))
}
