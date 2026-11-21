use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

pub fn instance_component(name: &str) -> Result<String, String> {
    let mut component = String::new();
    for character in name.trim().chars() {
        if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
            component.push(character.to_ascii_lowercase());
        } else if character.is_whitespace() || character == '.' {
            if !component.ends_with('-') {
                component.push('-');
            }
        }
        if component.len() >= 64 {
            break;
        }
    }
    let component = component.trim_matches('-').to_string();
    if component.is_empty() {
        return Err("O nome da instância não contém caracteres válidos.".to_string());
    }
    Ok(component)
}

pub fn data_root(app: &AppHandle) -> Result<PathBuf, String> {
    let root = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("Não foi possível acessar os dados do aplicativo: {error}"))?;

    fs::create_dir_all(&root)
        .map_err(|error| format!("Não foi possível criar {}: {error}", root.display()))?;
    for directory in [
        "instances",
        "runtimes",
        "assets",
        "libraries",
        "versions",
        "logs",
    ] {
        let path = root.join(directory);
        fs::create_dir_all(&path)
            .map_err(|error| format!("Não foi possível criar {}: {error}", path.display()))?;
    }

    Ok(root)
}

pub fn instance_dir(app: &AppHandle, name: &str, storage_mode: &str) -> Result<PathBuf, String> {
    let root = data_root(app)?;
    instance_path(&root, name, storage_mode)
}

pub fn instance_path(root: &Path, name: &str, storage_mode: &str) -> Result<PathBuf, String> {
    match storage_mode {
        "shared" => Ok(root.to_path_buf()),
        "separate" => Ok(root.join("instances").join(instance_component(name)?)),
        _ => Err("O modo de armazenamento das instâncias é inválido.".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::instance_path;
    use std::path::Path;

    #[test]
    fn shared_and_separate_instance_paths_are_consistent() {
        let root = Path::new("app-data");
        assert_eq!(instance_path(root, "My Instance", "shared").unwrap(), root);
        assert_eq!(
            instance_path(root, "My Instance", "separate").unwrap(),
            Path::new("app-data/instances/my-instance")
        );
        assert!(instance_path(root, "My Instance", "invalid").is_err());
    }
}
