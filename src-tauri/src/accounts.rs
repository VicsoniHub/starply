use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::PathBuf};
use tauri::{AppHandle, Manager};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineAccount {
    pub username: String,
    pub uuid: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AccountStore {
    pub accounts: Vec<OfflineAccount>,
    pub active_account_uuid: Option<String>,
}

fn accounts_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|directory| directory.join("accounts.json"))
        .map_err(|error| {
            format!("Não foi possível acessar a pasta de dados do aplicativo: {error}")
        })
}

fn read_accounts(app: &AppHandle) -> Result<AccountStore, String> {
    let path = accounts_path(app)?;
    match fs::read(&path) {
        Ok(contents) => serde_json::from_slice(&contents)
            .map_err(|error| format!("Não foi possível ler {}: {error}", path.display())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(AccountStore::default()),
        Err(error) => Err(format!("Não foi possível ler {}: {error}", path.display())),
    }
}

fn write_accounts(app: &AppHandle, store: &AccountStore) -> Result<(), String> {
    let path = accounts_path(app)?;
    let directory = path
        .parent()
        .ok_or_else(|| "Não foi possível determinar a pasta de dados do aplicativo.".to_string())?;
    fs::create_dir_all(directory)
        .map_err(|error| format!("Não foi possível criar {}: {error}", directory.display()))?;
    let contents = serde_json::to_vec_pretty(store)
        .map_err(|error| format!("Não foi possível preparar o arquivo de contas: {error}"))?;
    fs::write(&path, contents)
        .map_err(|error| format!("Não foi possível salvar {}: {error}", path.display()))
}

fn validate_username(username: &str) -> Result<(), String> {
    let character_count = username.chars().count();
    if !(3..=16).contains(&character_count) {
        return Err("O nome deve ter de 3 a 16 caracteres.".to_string());
    }
    if !username
        .bytes()
        .all(|character| character.is_ascii_alphanumeric() || character == b'_')
    {
        return Err("Use somente letras, números e underline (_).".to_string());
    }
    Ok(())
}

fn offline_uuid(username: &str) -> String {
    let digest = Md5::digest(format!("OfflinePlayer:{username}").as_bytes());
    let mut bytes: [u8; 16] = digest.into();
    bytes[6] = (bytes[6] & 0x0f) | 0x30;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();

    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

#[tauri::command]
pub fn load_accounts(app: AppHandle) -> Result<AccountStore, String> {
    read_accounts(&app)
}

#[tauri::command]
pub fn add_offline_account(app: AppHandle, username: String) -> Result<AccountStore, String> {
    validate_username(&username)?;

    let mut store = read_accounts(&app)?;
    if store
        .accounts
        .iter()
        .any(|account| account.username.eq_ignore_ascii_case(&username))
    {
        return Err("Já existe uma conta com esse nome.".to_string());
    }

    let account = OfflineAccount {
        uuid: offline_uuid(&username),
        username,
    };
    store.active_account_uuid = Some(account.uuid.clone());
    store.accounts.push(account);
    write_accounts(&app, &store)?;
    Ok(store)
}

#[tauri::command]
pub fn set_active_account(app: AppHandle, uuid: String) -> Result<AccountStore, String> {
    let mut store = read_accounts(&app)?;
    if !store.accounts.iter().any(|account| account.uuid == uuid) {
        return Err("A conta selecionada não foi encontrada.".to_string());
    }
    store.active_account_uuid = Some(uuid);
    write_accounts(&app, &store)?;
    Ok(store)
}

#[tauri::command]
pub fn remove_account(app: AppHandle, uuid: String) -> Result<AccountStore, String> {
    let mut store = read_accounts(&app)?;
    let previous_count = store.accounts.len();
    store.accounts.retain(|account| account.uuid != uuid);
    if store.accounts.len() == previous_count {
        return Err("A conta selecionada não foi encontrada.".to_string());
    }
    if store.active_account_uuid.as_deref() == Some(uuid.as_str()) {
        store.active_account_uuid = store.accounts.first().map(|account| account.uuid.clone());
    }
    write_accounts(&app, &store)?;
    Ok(store)
}

#[tauri::command]
pub fn save_locker_asset(
    app: AppHandle,
    kind: String,
    name: String,
    filename: String,
    bytes: Vec<u8>,
) -> Result<String, String> {
    let kind_directory = match kind.as_str() {
        "skins" => "skins",
        "capes" => "capes",
        "looks" => "looks",
        _ => return Err("Tipo de visual inválido.".to_string()),
    };
    let safe_name: String = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '-'
            }
        })
        .collect();
    let safe_name = safe_name.trim_matches('-');
    if safe_name.is_empty() {
        return Err("Nome do visual inválido.".to_string());
    }
    let safe_filename = PathBuf::from(filename)
        .file_name()
        .ok_or_else(|| "Nome de arquivo inválido.".to_string())?
        .to_string_lossy()
        .to_string();
    let root = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("Não foi possível acessar os dados locais: {error}"))?;
    let directory = root.join("locker").join(kind_directory).join(safe_name);
    fs::create_dir_all(&directory)
        .map_err(|error| format!("Não foi possível criar o visual local: {error}"))?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("O visual excede o limite de 16 MB.".to_string());
    }
    let target = directory.join(safe_filename);
    fs::write(&target, bytes)
        .map_err(|error| format!("Não foi possível salvar o visual: {error}"))?;
    Ok(target.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::{offline_uuid, validate_username, AccountStore, OfflineAccount};

    #[test]
    fn offline_uuid_matches_minecraft_and_is_deterministic() {
        assert_eq!(
            offline_uuid("Notch"),
            "b50ad385-829d-3141-a216-7e7d7539ba7f"
        );
        assert_eq!(
            offline_uuid("Steve"),
            "5627dd98-e6be-3c21-b8a8-e92344183641"
        );
        assert_eq!(offline_uuid("Notch"), offline_uuid("Notch"));
        assert_ne!(offline_uuid("Notch"), offline_uuid("notch"));
    }

    #[test]
    fn username_validation_enforces_minecraft_offline_name_rules() {
        assert!(validate_username("A_b9").is_ok());
        assert!(validate_username("ab").is_err());
        assert!(validate_username("12345678901234567").is_err());
        assert!(validate_username("bad-name").is_err());
        assert!(validate_username("jogádor").is_err());
    }

    #[test]
    fn account_store_serializes_the_frontend_contract() {
        let store = AccountStore {
            accounts: vec![OfflineAccount {
                username: "Notch".to_string(),
                uuid: offline_uuid("Notch"),
            }],
            active_account_uuid: Some(offline_uuid("Notch")),
        };
        let serialized = serde_json::to_value(store).expect("account state should serialize");

        assert_eq!(serialized["activeAccountUuid"], offline_uuid("Notch"));
        assert_eq!(serialized["accounts"][0]["username"], "Notch");
        assert_eq!(serialized["accounts"][0]["uuid"], offline_uuid("Notch"));
    }
}
