use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{Cursor, Read, Write},
    path::{Component, Path, PathBuf},
};
use tauri::AppHandle;
use zip::ZipArchive;

const MAX_FILE_SIZE: u64 = 256 * 1024 * 1024;
const MAX_PACK_SIZE: u64 = 512 * 1024 * 1024;
const MAX_PACK_FILES: usize = 20_000;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModrinthVersion {
    #[serde(default)]
    version_number: String,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    loaders: Vec<String>,
    #[serde(default)]
    files: Vec<ModrinthVersionFile>,
}

#[derive(Debug, Deserialize)]
struct ModrinthVersionFile {
    #[serde(default)]
    filename: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    primary: Option<bool>,
    #[serde(default)]
    size: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModrinthPackManifest {
    format_version: u32,
    game: String,
    version_id: String,
    files: Vec<ModrinthPackFile>,
    dependencies: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModrinthPackFile {
    path: String,
    downloads: Vec<String>,
    file_size: u64,
    env: Option<ModrinthPackEnvironment>,
}

#[derive(Debug, Deserialize)]
struct ModrinthPackEnvironment {
    client: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallResult {
    path: String,
    files_installed: usize,
    version_number: String,
    minecraft_version: String,
    loader: String,
}

fn safe_relative_path(value: &str) -> Result<PathBuf, String> {
    if value.is_empty() || value.contains('\\') {
        return Err("O pacote contém um caminho de arquivo inválido.".to_string());
    }

    let path = Path::new(value);
    if path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("O pacote contém um caminho de arquivo fora da instância.".to_string());
    }
    Ok(path.to_path_buf())
}

fn instance_directory(
    app: &AppHandle,
    instance_name: &str,
    storage_mode: &str,
) -> Result<PathBuf, String> {
    crate::paths::instance_dir(app, instance_name, storage_mode)
}

fn category_directory(project_type: &str, world_name: &str) -> Result<PathBuf, String> {
    match project_type {
        "mod" => Ok(PathBuf::from("mods")),
        "resourcepack" => Ok(PathBuf::from("resourcepacks")),
        "datapack" => {
            let world = world_name.trim();
            if world.is_empty()
                || world.contains('/')
                || world.contains('\\')
                || world.contains(':')
                || world.chars().any(char::is_control)
                || !Path::new(world)
                    .components()
                    .all(|component| matches!(component, Component::Normal(_)))
            {
                return Err(
                    "Informe o nome exato da pasta do mundo para instalar o data pack.".to_string(),
                );
            }
            Ok(PathBuf::from("saves").join(world).join("datapacks"))
        }
        "shader" => Ok(PathBuf::from("shaderpacks")),
        _ => {
            Err("O tipo de projeto do Modrinth não é compatível com instalação direta.".to_string())
        }
    }
}

fn safe_filename(filename: &str) -> Result<&str, String> {
    if filename.is_empty()
        || filename.contains('/')
        || filename.contains('\\')
        || filename == "."
        || filename == ".."
    {
        return Err("O Modrinth retornou um nome de arquivo inválido.".to_string());
    }
    Ok(filename)
}

fn validate_modrinth_url(value: &str) -> Result<Url, String> {
    let url = Url::parse(value).map_err(|error| {
        format!("O Modrinth retornou um endereço de download inválido: {error}")
    })?;
    if url.scheme() != "https" || url.host_str() != Some("cdn.modrinth.com") {
        return Err("O endereço de download não pertence ao CDN seguro do Modrinth.".to_string());
    }
    Ok(url)
}

async fn download(client: &Client, url: &str, max_size: u64) -> Result<Vec<u8>, String> {
    let url = validate_modrinth_url(url)?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|error| format!("Não foi possível baixar um arquivo do Modrinth: {error}"))?
        .error_for_status()
        .map_err(|error| format!("O Modrinth recusou o download: {error}"))?;
    if response.status().is_redirection() {
        return Err("O download foi redirecionado para um endereço não permitido.".to_string());
    }
    if response.url().host_str() != Some("cdn.modrinth.com") {
        return Err("O download foi redirecionado para um endereço não permitido.".to_string());
    }
    if response
        .content_length()
        .is_some_and(|size| size > max_size)
    {
        return Err("O arquivo excede o limite de tamanho permitido.".to_string());
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|error| format!("Não foi possível ler o arquivo baixado: {error}"))?;
    if bytes.len() as u64 > max_size {
        return Err("O arquivo excede o limite de tamanho permitido.".to_string());
    }
    Ok(bytes.to_vec())
}

fn validate_project_version_selection(
    project_type: &str,
    version: &ModrinthVersion,
    minecraft_version: &str,
    loader: &str,
) -> Result<(), String> {
    if project_type == "modpack" {
        return Ok(());
    }
    if !version
        .game_versions
        .iter()
        .any(|version| version == minecraft_version)
    {
        return Err(
            "A versão do projeto não é compatível com a versão do Minecraft selecionada."
                .to_string(),
        );
    }
    if !loader.is_empty() && !version.loaders.iter().any(|version| version == loader) {
        return Err(
            "A versão do projeto não é compatível com o modloader selecionado.".to_string(),
        );
    }
    if project_type == "mod" && !version.loaders.is_empty() && loader.is_empty() {
        return Err("Selecione o modloader compatível antes de instalar este projeto.".to_string());
    }
    Ok(())
}

fn modpack_runtime_dependencies(
    dependencies: &HashMap<String, String>,
) -> Result<(String, String), String> {
    let minecraft_version = dependencies
        .get("minecraft")
        .filter(|version| !version.is_empty())
        .cloned()
        .ok_or_else(|| "O manifesto do modpack não define uma versão do Minecraft.".to_string())?;
    let loader = [
        ("fabric-loader", "fabric"),
        ("forge", "forge"),
        ("neoforge", "neoforge"),
        ("quilt-loader", "quilt"),
    ]
    .iter()
    .find_map(|(dependency, loader)| dependencies.get(*dependency).map(|_| (*loader).to_string()))
    .unwrap_or_default();
    Ok((minecraft_version, loader))
}

async fn fetch_version(client: &Client, version_id: &str) -> Result<ModrinthVersion, String> {
    if version_id.is_empty()
        || !version_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err("A versão selecionada do Modrinth é inválida.".to_string());
    }
    client
        .get(format!("https://api.modrinth.com/v2/version/{version_id}"))
        .send()
        .await
        .map_err(|error| format!("Não foi possível consultar a versão do Modrinth: {error}"))?
        .error_for_status()
        .map_err(|error| format!("O Modrinth recusou a consulta da versão: {error}"))?
        .json::<ModrinthVersion>()
        .await
        .map_err(|error| format!("Não foi possível interpretar a versão do Modrinth: {error}"))
}

fn write_new_file(path: &Path, contents: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "Não foi possível determinar a pasta de destino.".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Não foi possível criar {}: {error}", parent.display()))?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| format!("Não foi possível criar {}: {error}", path.display()))?;
    file.write_all(contents)
        .map_err(|error| format!("Não foi possível salvar {}: {error}", path.display()))
}

fn extract_overrides(
    archive: &mut ZipArchive<Cursor<Vec<u8>>>,
    root: &Path,
) -> Result<usize, String> {
    let mut extracted_files = 0;
    let mut extracted_size = 0_u64;
    if archive.len() > MAX_PACK_FILES {
        return Err(
            "O modpack contém arquivos demais para ser instalado com segurança.".to_string(),
        );
    }

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("Não foi possível ler o modpack: {error}"))?;
        let entry_name = entry.name().to_string();
        let relative = ["overrides/", "client-overrides/"]
            .iter()
            .find_map(|prefix| entry_name.strip_prefix(prefix));
        let Some(relative) = relative else {
            continue;
        };
        if relative.is_empty() || entry.is_dir() {
            continue;
        }
        let relative_path = safe_relative_path(relative)?;
        let size = entry.size();
        if size > MAX_FILE_SIZE || extracted_size.saturating_add(size) > MAX_PACK_SIZE {
            return Err(
                "Os arquivos de personalização do modpack excedem o limite permitido.".to_string(),
            );
        }
        let mut contents = Vec::with_capacity(size as usize);
        entry
            .read_to_end(&mut contents)
            .map_err(|error| format!("Não foi possível extrair um arquivo do modpack: {error}"))?;
        if contents.len() as u64 != size {
            return Err("Um arquivo do modpack foi extraído incompletamente.".to_string());
        }
        write_new_file(&root.join(relative_path), &contents)?;
        extracted_size += size;
        extracted_files += 1;
    }
    Ok(extracted_files)
}

async fn install_modpack(
    client: &Client,
    version: &ModrinthVersion,
    root: &Path,
) -> Result<(usize, String, String), String> {
    let file = version
        .files
        .iter()
        .find(|file| file.primary.unwrap_or(false))
        .or_else(|| version.files.first())
        .ok_or_else(|| "Esta versão do modpack não possui um arquivo para baixar.".to_string())?;
    let archive_bytes = download(client, &file.url, MAX_PACK_SIZE).await?;
    if file.size > 0 && archive_bytes.len() as u64 != file.size {
        return Err(
            "O arquivo do modpack não corresponde ao tamanho publicado pelo Modrinth.".to_string(),
        );
    }

    let mut archive = ZipArchive::new(Cursor::new(archive_bytes))
        .map_err(|error| format!("O arquivo do modpack não é válido: {error}"))?;
    let manifest = {
        let index = archive
            .by_name("modrinth.index.json")
            .map_err(|error| format!("O modpack não contém o manifesto do Modrinth: {error}"))?;
        let mut contents = Vec::new();
        index
            .take(2 * 1024 * 1024)
            .read_to_end(&mut contents)
            .map_err(|error| format!("Não foi possível ler o manifesto do modpack: {error}"))?;
        serde_json::from_slice::<ModrinthPackManifest>(&contents)
            .map_err(|error| format!("O manifesto do modpack é inválido: {error}"))?
    };
    if manifest.format_version != 1 || manifest.game != "minecraft" {
        return Err("O formato deste modpack do Modrinth não é compatível.".to_string());
    }
    let (minecraft_version, loader) = modpack_runtime_dependencies(&manifest.dependencies)?;

    let mut installed = extract_overrides(&mut archive, root)?;
    if manifest.files.len() > MAX_PACK_FILES {
        return Err(
            "O modpack contém arquivos demais para ser instalado com segurança.".to_string(),
        );
    }
    let mut total_size = 0_u64;
    for file in manifest.files {
        if file.env.as_ref().and_then(|env| env.client.as_deref()) == Some("unsupported") {
            continue;
        }
        if file.downloads.is_empty() {
            return Err(format!(
                "O modpack exige um arquivo externo sem download disponível: {}",
                file.path
            ));
        }
        if file.file_size > MAX_FILE_SIZE
            || total_size.saturating_add(file.file_size) > MAX_PACK_SIZE
        {
            return Err(
                "Os arquivos do modpack excedem o limite de tamanho permitido.".to_string(),
            );
        }
        let relative_path = safe_relative_path(&file.path)?;
        let bytes = download(client, &file.downloads[0], MAX_FILE_SIZE).await?;
        if bytes.len() as u64 != file.file_size {
            return Err(format!(
                "Um arquivo do modpack tem tamanho inválido: {}",
                file.path
            ));
        }
        write_new_file(&root.join(relative_path), &bytes)?;
        total_size += file.file_size;
        installed += 1;
    }
    if manifest.version_id.is_empty() {
        return Err("O modpack não contém um identificador de versão válido.".to_string());
    }
    Ok((installed, minecraft_version, loader))
}

#[tauri::command]
pub async fn install_modrinth_project(
    app: AppHandle,
    version_id: String,
    project_type: String,
    instance_name: String,
    storage_mode: String,
    minecraft_version: String,
    loader: String,
    world_name: String,
) -> Result<InstallResult, String> {
    let client = Client::builder()
        .user_agent("Starply/0.1.0")
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let previous_host = attempt.previous().last().and_then(Url::host_str);
            if attempt.previous().len() >= 5 || previous_host != attempt.url().host_str() {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|error| format!("Não foi possível preparar o download: {error}"))?;
    let version = fetch_version(&client, &version_id).await?;
    validate_project_version_selection(&project_type, &version, &minecraft_version, &loader)?;

    let root = instance_directory(&app, &instance_name, &storage_mode)?;
    fs::create_dir_all(&root)
        .map_err(|error| format!("Não foi possível criar {}: {error}", root.display()))?;
    let (files_installed, runtime_minecraft_version, runtime_loader) = if project_type == "modpack"
    {
        install_modpack(&client, &version, &root).await?
    } else {
        let directory = category_directory(&project_type, &world_name)?;
        let file = version
            .files
            .iter()
            .find(|file| file.primary.unwrap_or(false))
            .or_else(|| version.files.first())
            .ok_or_else(|| {
                "Esta versão do projeto não possui um arquivo para baixar.".to_string()
            })?;
        safe_filename(&file.filename)?;
        let bytes = download(&client, &file.url, MAX_FILE_SIZE).await?;
        if file.size > 0 && bytes.len() as u64 != file.size {
            return Err(
                "O arquivo baixado não corresponde ao tamanho publicado pelo Modrinth.".to_string(),
            );
        }
        write_new_file(&root.join(directory).join(&file.filename), &bytes)?;
        (1, minecraft_version, loader)
    };

    Ok(InstallResult {
        path: root.display().to_string(),
        files_installed,
        version_number: version.version_number,
        minecraft_version: runtime_minecraft_version,
        loader: runtime_loader,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        category_directory, modpack_runtime_dependencies, safe_relative_path,
        validate_project_version_selection, ModrinthVersion,
    };
    use crate::paths::instance_component;
    use std::collections::HashMap;
    use std::path::Path;

    #[test]
    fn instance_names_become_safe_folder_components() {
        assert_eq!(instance_component("My Modpack").unwrap(), "my-modpack");
        assert!(instance_component("../").is_err());
    }

    #[test]
    fn archive_paths_cannot_escape_the_instance_directory() {
        assert_eq!(
            safe_relative_path("mods/example.jar").unwrap(),
            Path::new("mods/example.jar")
        );
        assert!(safe_relative_path("../outside.jar").is_err());
        assert!(safe_relative_path("C:/outside.jar").is_err());
    }

    #[test]
    fn project_types_are_mapped_to_minecraft_content_folders() {
        assert_eq!(category_directory("mod", "").unwrap(), Path::new("mods"));
        assert_eq!(
            category_directory("shader", "").unwrap(),
            Path::new("shaderpacks")
        );
        assert_eq!(
            category_directory("datapack", "My World").unwrap(),
            Path::new("saves/My World/datapacks")
        );
        assert!(category_directory("datapack", "../outside").is_err());
        assert!(category_directory("unknown", "").is_err());
    }

    #[test]
    fn modpack_compatibility_uses_its_manifest_instead_of_stale_version_metadata() {
        let version = ModrinthVersion {
            version_number: "1.0".to_string(),
            game_versions: vec!["1.20.1".to_string()],
            loaders: vec!["fabric".to_string()],
            files: Vec::new(),
        };
        assert!(
            validate_project_version_selection("modpack", &version, "1.20.4", "fabric").is_ok()
        );
        assert!(validate_project_version_selection("mod", &version, "1.20.4", "fabric").is_err());
    }

    #[test]
    fn modpack_manifest_dependencies_override_stale_project_version_metadata() {
        let dependencies = HashMap::from([
            ("minecraft".to_string(), "1.20.1".to_string()),
            ("fabric-loader".to_string(), "0.15.0".to_string()),
        ]);
        assert_eq!(
            modpack_runtime_dependencies(&dependencies).unwrap(),
            ("1.20.1".to_string(), "fabric".to_string())
        );
        assert!(modpack_runtime_dependencies(&HashMap::new()).is_err());
    }
}
