use serde::Serialize;
use std::{collections::HashSet, fs, io::ErrorKind, path::Path};
use tauri::AppHandle;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceUsageCategory {
    pub name: String,
    pub size_bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceUsage {
    pub total_bytes: u64,
    pub categories: Vec<ResourceUsageCategory>,
}

fn directory_size(path: &Path, excluded_directories: &HashSet<&str>) -> Result<u64, String> {
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(format!("Não foi possível ler {}: {error}", path.display())),
    };

    let mut total = 0_u64;
    for entry in entries {
        let entry = entry.map_err(|error| {
            format!(
                "Não foi possível ler um item em {}: {error}",
                path.display()
            )
        })?;
        let file_type = entry.file_type().map_err(|error| {
            format!(
                "Não foi possível identificar {}: {error}",
                entry.path().display()
            )
        })?;
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            if excluded_directories.contains(entry.file_name().to_string_lossy().as_ref()) {
                continue;
            }
            total = total.saturating_add(directory_size(&entry.path(), excluded_directories)?);
        } else if file_type.is_file() {
            let size = entry
                .metadata()
                .map_err(|error| {
                    format!(
                        "Não foi possível consultar {}: {error}",
                        entry.path().display()
                    )
                })?
                .len();
            total = total.saturating_add(size);
        }
    }
    Ok(total)
}

fn instance_content_size(root: &Path, content_directory: &str) -> Result<u64, String> {
    let instances = root.join("instances");
    let entries = match fs::read_dir(&instances) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(0),
        Err(error) => {
            return Err(format!(
                "Não foi possível ler {}: {error}",
                instances.display()
            ))
        }
    };
    let mut total = 0_u64;
    for entry in entries {
        let entry = entry.map_err(|error| {
            format!(
                "Não foi possível ler uma instância em {}: {error}",
                instances.display()
            )
        })?;
        if entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_dir()
        {
            total = total.saturating_add(directory_size(
                &entry.path().join(content_directory),
                &HashSet::new(),
            )?);
        }
    }
    Ok(total)
}

fn top_level_other_data_size(
    root: &Path,
    known_directories: &HashSet<&str>,
) -> Result<u64, String> {
    let entries = fs::read_dir(root)
        .map_err(|error| format!("Não foi possível ler {}: {error}", root.display()))?;
    let mut total = 0_u64;
    for entry in entries {
        let entry = entry.map_err(|error| {
            format!(
                "Não foi possível ler um item em {}: {error}",
                root.display()
            )
        })?;
        let file_type = entry.file_type().map_err(|error| {
            format!(
                "Não foi possível identificar {}: {error}",
                entry.path().display()
            )
        })?;
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir()
            && known_directories.contains(entry.file_name().to_string_lossy().as_ref())
        {
            continue;
        }
        if file_type.is_dir() {
            total = total.saturating_add(directory_size(&entry.path(), &HashSet::new())?);
        } else if file_type.is_file() {
            total = total.saturating_add(
                entry
                    .metadata()
                    .map_err(|error| {
                        format!(
                            "Não foi possível consultar {}: {error}",
                            entry.path().display()
                        )
                    })?
                    .len(),
            );
        }
    }
    Ok(total)
}

#[tauri::command]
pub fn get_resource_usage(app: AppHandle) -> Result<ResourceUsage, String> {
    let root = crate::paths::data_root(&app)?;
    let executable = std::env::current_exe()
        .map_err(|error| format!("Não foi possível localizar o executável do launcher: {error}"))?;
    let executable_size = fs::metadata(&executable)
        .map_err(|error| {
            format!(
                "Não foi possível consultar {}: {error}",
                executable.display()
            )
        })?
        .len();
    let instance_content_exclusions =
        HashSet::from(["mods", "resourcepacks", "shaderpacks", "datapacks"]);
    let known_directories = HashSet::from([
        "versions",
        "runtimes",
        "mods",
        "resourcepacks",
        "shaderpacks",
        "datapacks",
        "assets",
        "libraries",
        "instances",
        "locker",
        "logs",
    ]);

    let mut categories = vec![
        ResourceUsageCategory {
            name: "Versões e Java".to_string(),
            size_bytes: directory_size(&root.join("versions"), &HashSet::new())?
                .saturating_add(directory_size(&root.join("runtimes"), &HashSet::new())?),
        },
        ResourceUsageCategory {
            name: "Mods".to_string(),
            size_bytes: directory_size(&root.join("mods"), &HashSet::new())?
                .saturating_add(instance_content_size(&root, "mods")?),
        },
        ResourceUsageCategory {
            name: "Resource packs".to_string(),
            size_bytes: directory_size(&root.join("resourcepacks"), &HashSet::new())?
                .saturating_add(instance_content_size(&root, "resourcepacks")?),
        },
        ResourceUsageCategory {
            name: "Shaders".to_string(),
            size_bytes: directory_size(&root.join("shaderpacks"), &HashSet::new())?
                .saturating_add(instance_content_size(&root, "shaderpacks")?),
        },
        ResourceUsageCategory {
            name: "Data packs".to_string(),
            size_bytes: directory_size(&root.join("datapacks"), &HashSet::new())?
                .saturating_add(instance_content_size(&root, "datapacks")?),
        },
        ResourceUsageCategory {
            name: "Assets e bibliotecas".to_string(),
            size_bytes: directory_size(&root.join("assets"), &HashSet::new())?
                .saturating_add(directory_size(&root.join("libraries"), &HashSet::new())?),
        },
        ResourceUsageCategory {
            name: "Instâncias".to_string(),
            size_bytes: directory_size(&root.join("instances"), &instance_content_exclusions)?,
        },
        ResourceUsageCategory {
            name: "Skins e capas".to_string(),
            size_bytes: directory_size(&root.join("locker"), &HashSet::new())?,
        },
        ResourceUsageCategory {
            name: "Logs".to_string(),
            size_bytes: directory_size(&root.join("logs"), &HashSet::new())?,
        },
        ResourceUsageCategory {
            name: "Launcher e dados".to_string(),
            size_bytes: top_level_other_data_size(&root, &known_directories)?
                .saturating_add(executable_size),
        },
    ];
    categories.retain(|category| category.size_bytes > 0);
    let total_bytes = categories.iter().fold(0_u64, |total, category| {
        total.saturating_add(category.size_bytes)
    });
    Ok(ResourceUsage {
        total_bytes,
        categories,
    })
}

#[cfg(test)]
mod tests {
    use super::directory_size;
    use std::{
        collections::HashSet,
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn directory_usage_excludes_nested_content_categories() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("starply-resources-{nonce}"));
        fs::create_dir_all(root.join("mods")).unwrap();
        fs::create_dir_all(root.join("cache")).unwrap();
        fs::write(root.join("mods").join("example.jar"), [0; 11]).unwrap();
        fs::write(root.join("cache").join("entry.bin"), [0; 7]).unwrap();

        let usage = directory_size(&root, &HashSet::from(["mods"])).unwrap();

        fs::remove_dir_all(root).unwrap();
        assert_eq!(usage, 7);
    }
}
