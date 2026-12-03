use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use md5::{Digest, Md5};
use rand::{rngs::OsRng, RngCore};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::Sha256;
use std::{
    fs,
    io::{BufRead, BufReader, ErrorKind, Write},
    net::TcpListener,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, State};
use url::Url;

const MICROSOFT_TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const MICROSOFT_AUTHORIZE_URL: &str =
    "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
const CREDENTIAL_SERVICE: &str = "com.starply.launcher";
const MICROSOFT_LOGIN_TIMEOUT: Duration = Duration::from_secs(600);

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherAccount {
    pub username: String,
    pub uuid: String,
    #[serde(default)]
    pub account_type: AccountType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub microsoft_client_id: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AccountType {
    #[default]
    Offline,
    Microsoft,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AccountStore {
    pub accounts: Vec<LauncherAccount>,
    pub active_account_uuid: Option<String>,
}

#[derive(Default)]
pub struct MicrosoftLoginState {
    pending: Mutex<Option<PendingMicrosoftLogin>>,
}

struct PendingMicrosoftLogin {
    client_id: String,
    redirect_uri: String,
    code_verifier: String,
    callback: Receiver<Result<String, String>>,
    cancel: Arc<AtomicBool>,
    expires_at: Instant,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MicrosoftAuthorizationPrompt {
    pub authorization_url: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MicrosoftLoginPollResult {
    pub status: String,
    pub interval: u64,
    pub account_state: Option<AccountStore>,
}

pub struct MinecraftLaunchAccount {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    pub user_type: String,
    pub xuid: String,
    pub client_id: String,
    pub user_properties: String,
}

#[derive(Deserialize)]
struct MicrosoftTokenResponse {
    access_token: String,
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct OAuthError {
    error: String,
    error_description: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XboxAuthResponse {
    token: String,
    display_claims: XboxDisplayClaims,
}

#[derive(Deserialize)]
struct XboxDisplayClaims {
    #[serde(rename = "xui")]
    xui: Vec<XboxUserClaim>,
}

#[derive(Deserialize)]
struct XboxUserClaim {
    uhs: String,
    xid: Option<String>,
}

#[derive(Deserialize)]
struct MinecraftLoginResponse {
    access_token: String,
}

#[derive(Deserialize)]
struct MinecraftProfile {
    id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MinecraftAuthentication {
    profile: MinecraftProfile,
    access_token: String,
    xuid: String,
}

fn accounts_path(app: &AppHandle) -> Result<PathBuf, String> {
    crate::paths::data_root(app).map(|directory| directory.join("accounts.json"))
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

    let account = LauncherAccount {
        uuid: offline_uuid(&username),
        username,
        account_type: AccountType::Offline,
        microsoft_client_id: None,
    };
    store.active_account_uuid = Some(account.uuid.clone());
    store.accounts.push(account);
    write_accounts(&app, &store)?;
    Ok(store)
}

#[tauri::command]
pub async fn start_microsoft_login(
    client_id: String,
    state: State<'_, MicrosoftLoginState>,
) -> Result<MicrosoftAuthorizationPrompt, String> {
    let client_id = validate_client_id(&client_id)?;
    clear_pending_login(&state)?;

    let listener = TcpListener::bind(("localhost", 0)).map_err(|error| {
        format!("Não foi possível preparar o retorno do login Microsoft: {error}")
    })?;
    listener.set_nonblocking(true).map_err(|error| {
        format!("Não foi possível preparar o retorno do login Microsoft: {error}")
    })?;
    let port = listener
        .local_addr()
        .map_err(|error| {
            format!("Não foi possível preparar o retorno do login Microsoft: {error}")
        })?
        .port();
    let redirect_uri = format!("http://localhost:{port}");

    let mut verifier_bytes = [0u8; 32];
    OsRng.try_fill_bytes(&mut verifier_bytes).map_err(|error| {
        format!("Não foi possível gerar uma chave segura para o login: {error}")
    })?;
    let code_verifier = URL_SAFE_NO_PAD.encode(verifier_bytes);
    let code_challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(code_verifier.as_bytes()));
    let mut state_bytes = [0u8; 32];
    OsRng.try_fill_bytes(&mut state_bytes).map_err(|error| {
        format!("Não foi possível gerar uma chave segura para o login: {error}")
    })?;
    let oauth_state = URL_SAFE_NO_PAD.encode(state_bytes);

    let mut authorization_url = Url::parse(MICROSOFT_AUTHORIZE_URL)
        .map_err(|error| format!("Não foi possível preparar o login Microsoft: {error}"))?;
    authorization_url
        .query_pairs_mut()
        .append_pair("client_id", &client_id)
        .append_pair("response_type", "code")
        .append_pair("response_mode", "query")
        .append_pair("redirect_uri", &redirect_uri)
        .append_pair("scope", "XboxLive.signin offline_access")
        .append_pair("state", &oauth_state)
        .append_pair("code_challenge", &code_challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("prompt", "select_account");

    let expires_at = Instant::now() + MICROSOFT_LOGIN_TIMEOUT;
    let cancel = Arc::new(AtomicBool::new(false));
    let listener_cancel = Arc::clone(&cancel);
    let expected_state = oauth_state;
    let (callback_sender, callback) = mpsc::channel();
    thread::Builder::new()
        .name("starply-microsoft-oauth".to_string())
        .spawn(move || {
            let result =
                listen_for_authorization(listener, expected_state, listener_cancel, expires_at);
            let _ = callback_sender.send(result);
        })
        .map_err(|error| {
            format!("Não foi possível iniciar o retorno do login Microsoft: {error}")
        })?;

    let pending = PendingMicrosoftLogin {
        client_id,
        redirect_uri,
        code_verifier,
        callback,
        cancel,
        expires_at,
    };
    *state
        .pending
        .lock()
        .map_err(|error| format!("Não foi possível preparar o login Microsoft: {error}"))? =
        Some(pending);

    Ok(MicrosoftAuthorizationPrompt {
        authorization_url: authorization_url.into(),
        expires_in: MICROSOFT_LOGIN_TIMEOUT.as_secs(),
        interval: 1,
    })
}

#[tauri::command]
pub async fn poll_microsoft_login(
    app: AppHandle,
    state: State<'_, MicrosoftLoginState>,
) -> Result<MicrosoftLoginPollResult, String> {
    let login = {
        let mut pending = state
            .pending
            .lock()
            .map_err(|error| format!("Não foi possível consultar o login Microsoft: {error}"))?;
        let Some(current) = pending.as_ref() else {
            return Err("Não há um login Microsoft em andamento.".to_string());
        };
        if Instant::now() >= current.expires_at {
            if let Some(expired) = pending.take() {
                expired.cancel.store(true, Ordering::Relaxed);
            }
            return Err("A autorização Microsoft expirou. Inicie o login novamente.".to_string());
        }
        match current.callback.try_recv() {
            Ok(code) => {
                let login = pending
                    .take()
                    .ok_or_else(|| "O login Microsoft foi cancelado.".to_string())?;
                login.cancel.store(true, Ordering::Relaxed);
                Some((code, login))
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                if let Some(failed) = pending.take() {
                    failed.cancel.store(true, Ordering::Relaxed);
                }
                return Err("A conexão de retorno do login Microsoft foi encerrada.".to_string());
            }
        }
    };

    let Some((authorization_code, login)) = login else {
        return Ok(MicrosoftLoginPollResult {
            status: "pending".to_string(),
            interval: 1,
            account_state: None,
        });
    };
    let authorization_code = authorization_code?;
    let client = auth_client()?;
    let response = client
        .post(MICROSOFT_TOKEN_URL)
        .form(&[
            ("grant_type", "authorization_code"),
            ("client_id", login.client_id.as_str()),
            ("code", authorization_code.as_str()),
            ("redirect_uri", login.redirect_uri.as_str()),
            ("code_verifier", login.code_verifier.as_str()),
            ("scope", "XboxLive.signin offline_access"),
        ])
        .send()
        .await
        .map_err(|error| format!("Não foi possível concluir o login Microsoft: {error}"))?;
    if !response.status().is_success() {
        let status = response.status();
        return Err(oauth_error_text(&parse_oauth_error(response).await, status));
    }

    let tokens: MicrosoftTokenResponse = response
        .json()
        .await
        .map_err(|error| format!("A Microsoft retornou tokens inválidos: {error}"))?;
    let refresh_token = tokens
        .refresh_token
        .ok_or_else(|| "A Microsoft não forneceu um token para manter a sessão.".to_string())?;

    let authentication = authenticate_minecraft(&client, &tokens.access_token).await?;
    let account_state = save_microsoft_account(
        &app,
        authentication.profile,
        &refresh_token,
        &login.client_id,
    )?;
    Ok(MicrosoftLoginPollResult {
        status: "complete".to_string(),
        interval: 1,
        account_state: Some(account_state),
    })
}

#[tauri::command]
pub fn cancel_microsoft_login(state: State<'_, MicrosoftLoginState>) -> Result<(), String> {
    clear_pending_login(&state)
}

pub async fn prepare_minecraft_launch_account(
    app: &AppHandle,
    account_uuid: &str,
) -> Result<MinecraftLaunchAccount, String> {
    let mut store = read_accounts(app)?;
    let account = store
        .accounts
        .iter()
        .find(|account| account.uuid.eq_ignore_ascii_case(account_uuid))
        .cloned()
        .ok_or_else(|| "A conta selecionada não foi encontrada. Entre novamente.".to_string())?;

    if account.account_type == AccountType::Offline {
        return Ok(MinecraftLaunchAccount {
            username: account.username,
            uuid: account.uuid,
            access_token: "0".to_string(),
            user_type: "legacy".to_string(),
            xuid: "0".to_string(),
            client_id: "0".to_string(),
            user_properties: "{}".to_string(),
        });
    }

    let client_id = account.microsoft_client_id.as_deref().ok_or_else(|| {
        "Esta conta Microsoft foi salva por uma versão antiga. Entre novamente com o Client ID configurado.".to_string()
    })?;
    let entry = credential_entry(&account.uuid)?;
    let refresh_token = entry.get_password().map_err(|error| match error {
        keyring::Error::NoEntry => {
            "A sessão Microsoft expirou. Entre novamente com sua conta.".to_string()
        }
        error => format!("Não foi possível ler a sessão Microsoft do cofre do sistema: {error}"),
    })?;
    let client = auth_client()?;
    let token_response = client
        .post(MICROSOFT_TOKEN_URL)
        .form(&[
            ("client_id", client_id),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token.as_str()),
            ("scope", "XboxLive.signin offline_access"),
        ])
        .send()
        .await
        .map_err(|error| format!("Não foi possível renovar a sessão Microsoft: {error}"))?;
    if !token_response.status().is_success() {
        let status = token_response.status();
        let error = parse_oauth_error(token_response).await;
        if error.error == "invalid_grant" {
            return match delete_refresh_token(&account.uuid) {
                Ok(()) => {
                    Err("A sessão Microsoft expirou. Entre novamente com sua conta.".to_string())
                }
                Err(cleanup_error) => Err(format!(
                    "A sessão Microsoft expirou. Entre novamente com sua conta. {cleanup_error}"
                )),
            };
        }
        return Err(oauth_error_text(&error, status));
    }
    let tokens: MicrosoftTokenResponse = token_response
        .json()
        .await
        .map_err(|error| format!("A Microsoft retornou uma renovação inválida: {error}"))?;
    if let Some(rotated_token) = tokens.refresh_token.as_deref() {
        store_refresh_token(&account.uuid, rotated_token)?;
    }

    let authentication = authenticate_minecraft(&client, &tokens.access_token).await?;
    let profile_uuid = normalize_uuid(&authentication.profile.id)?;
    if !profile_uuid.eq_ignore_ascii_case(&account.uuid) {
        return Err(
            "A conta Microsoft autenticou um perfil Minecraft diferente do salvo.".to_string(),
        );
    }
    if account.username != authentication.profile.name {
        if let Some(saved) = store
            .accounts
            .iter_mut()
            .find(|saved| saved.uuid == account.uuid)
        {
            saved.username = authentication.profile.name.clone();
        }
        write_accounts(app, &store)?;
    }

    Ok(MinecraftLaunchAccount {
        username: authentication.profile.name,
        uuid: profile_uuid,
        access_token: authentication.access_token,
        user_type: "msa".to_string(),
        xuid: authentication.xuid,
        client_id: client_id.to_string(),
        user_properties: "{}".to_string(),
    })
}

fn auth_client() -> Result<Client, String> {
    Client::builder()
        .user_agent("Starply/0.1.1")
        .build()
        .map_err(|error| format!("Não foi possível preparar a autenticação: {error}"))
}

async fn parse_oauth_error(response: reqwest::Response) -> OAuthError {
    let status = response.status();
    response.json().await.unwrap_or_else(|_| OAuthError {
        error: format!("http_{}", status.as_u16()),
        error_description: None,
    })
}

fn oauth_error_text(error: &OAuthError, status: StatusCode) -> String {
    error
        .error_description
        .clone()
        .filter(|message| !message.is_empty())
        .unwrap_or_else(|| {
            format!(
                "Autenticação Microsoft falhou ({}, HTTP {status}).",
                error.error
            )
        })
}

fn validate_client_id(client_id: &str) -> Result<String, String> {
    let client_id = client_id.trim();
    let bytes = client_id.as_bytes();
    if bytes.len() != 36
        || ![8, 13, 18, 23].iter().all(|index| bytes[*index] == b'-')
        || !bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| [8, 13, 18, 23].contains(&index) || byte.is_ascii_hexdigit())
    {
        return Err("Informe um Application (client) ID válido, no formato GUID.".to_string());
    }
    Ok(client_id.to_ascii_lowercase())
}

fn listen_for_authorization(
    listener: TcpListener,
    expected_state: String,
    cancel: Arc<AtomicBool>,
    expires_at: Instant,
) -> Result<String, String> {
    while Instant::now() < expires_at {
        if cancel.load(Ordering::Relaxed) {
            return Err("O login Microsoft foi cancelado.".to_string());
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .map_err(|error| {
                        format!("Não foi possível ler o retorno do login Microsoft: {error}")
                    })?;
                let result = read_authorization_request(&mut stream)
                    .and_then(|target| parse_authorization_callback(&target, &expected_state));
                let (status, body) = if result.is_ok() {
                    (
                        "200 OK",
                        "<!doctype html><meta charset=\"utf-8\"><title>Starply</title><p>Autorização recebida. Volte ao Starply para concluir o login.</p>",
                    )
                } else {
                    (
                        "400 Bad Request",
                        "<!doctype html><meta charset=\"utf-8\"><title>Starply</title><p>Não foi possível concluir a autorização. Volte ao Starply para ver os detalhes.</p>",
                    )
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
                return result;
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(100));
            }
            Err(error) => {
                return Err(format!(
                    "Não foi possível receber o retorno do login Microsoft: {error}"
                ));
            }
        }
    }
    Err("A autorização Microsoft expirou. Inicie o login novamente.".to_string())
}

fn read_authorization_request(stream: &mut std::net::TcpStream) -> Result<String, String> {
    let mut request_line = String::new();
    BufReader::new(stream)
        .read_line(&mut request_line)
        .map_err(|error| format!("Não foi possível ler o retorno do login Microsoft: {error}"))?;
    let mut parts = request_line.split_whitespace();
    if parts.next() != Some("GET") {
        return Err("A Microsoft retornou uma solicitação de login inválida.".to_string());
    }
    parts
        .next()
        .map(str::to_string)
        .ok_or_else(|| "A Microsoft retornou uma solicitação de login inválida.".to_string())
}

fn parse_authorization_callback(target: &str, expected_state: &str) -> Result<String, String> {
    let callback_url = Url::parse(&format!("http://localhost{target}"))
        .map_err(|error| format!("O retorno do login Microsoft é inválido: {error}"))?;
    let mut code = None;
    let mut returned_state = None;
    let mut oauth_error = None;
    let mut oauth_error_description = None;
    for (key, value) in callback_url.query_pairs() {
        match key.as_ref() {
            "code" => code = Some(value.into_owned()),
            "state" => returned_state = Some(value.into_owned()),
            "error" => oauth_error = Some(value.into_owned()),
            "error_description" => oauth_error_description = Some(value.into_owned()),
            _ => {}
        }
    }
    if returned_state.as_deref() != Some(expected_state) {
        return Err("A validação de segurança do login Microsoft falhou.".to_string());
    }
    if let Some(error) = oauth_error {
        return Err(oauth_error_description
            .filter(|description| !description.is_empty())
            .unwrap_or_else(|| format!("A Microsoft recusou a autorização ({error}).")));
    }
    code.filter(|value| !value.is_empty())
        .ok_or_else(|| "A Microsoft não retornou um código de autorização.".to_string())
}

fn clear_pending_login(state: &State<'_, MicrosoftLoginState>) -> Result<(), String> {
    let pending = state
        .pending
        .lock()
        .map_err(|error| format!("Não foi possível limpar o login Microsoft: {error}"))?
        .take();
    if let Some(pending) = pending {
        pending.cancel.store(true, Ordering::Relaxed);
    }
    Ok(())
}

fn credential_entry(uuid: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(CREDENTIAL_SERVICE, uuid).map_err(|error| {
        format!("Não foi possível acessar o cofre de credenciais do sistema: {error}")
    })
}

fn store_refresh_token(uuid: &str, refresh_token: &str) -> Result<(), String> {
    credential_entry(uuid)?
        .set_password(refresh_token)
        .map_err(|error| {
            format!("Não foi possível salvar a sessão Microsoft no cofre do sistema: {error}")
        })
}

fn delete_refresh_token(uuid: &str) -> Result<(), String> {
    match credential_entry(uuid)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(format!(
            "Não foi possível remover a sessão Microsoft do cofre do sistema: {error}"
        )),
    }
}

fn normalize_uuid(uuid: &str) -> Result<String, String> {
    let hex = uuid.replace('-', "").to_ascii_lowercase();
    if hex.len() != 32 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("O perfil Minecraft retornou um identificador inválido.".to_string());
    }
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    ))
}

async fn authenticate_minecraft(
    client: &Client,
    microsoft_access_token: &str,
) -> Result<MinecraftAuthentication, String> {
    let xbox_response = client
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .header("x-xbl-contract-version", "1")
        .json(&json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={microsoft_access_token}")
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        }))
        .send()
        .await
        .map_err(|error| format!("Não foi possível autenticar com o Xbox: {error}"))?;
    if !xbox_response.status().is_success() {
        return Err(format!(
            "O Xbox rejeitou a autenticação (HTTP {}).",
            xbox_response.status()
        ));
    }
    let xbox: XboxAuthResponse = xbox_response.json().await.map_err(|error| {
        format!("O Xbox retornou uma resposta de autenticação inválida: {error}")
    })?;
    let user_hash = xbox
        .display_claims
        .xui
        .first()
        .map(|claim| claim.uhs.as_str())
        .ok_or_else(|| "O Xbox não retornou os dados da conta.".to_string())?;

    let xsts_response = client
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .header("x-xbl-contract-version", "1")
        .json(&json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [xbox.token]
            },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        }))
        .send()
        .await
        .map_err(|error| format!("Não foi possível validar a conta Xbox: {error}"))?;
    if !xsts_response.status().is_success() {
        return Err(format!(
            "O Xbox não autorizou o acesso ao Minecraft (HTTP {}). Verifique a conta e as permissões familiares.",
            xsts_response.status()
        ));
    }
    let xsts: XboxAuthResponse = xsts_response.json().await.map_err(|error| {
        format!("O Xbox retornou uma resposta de autorização inválida: {error}")
    })?;
    let xbox_id = xsts
        .display_claims
        .xui
        .first()
        .and_then(|claim| claim.xid.clone())
        .ok_or_else(|| "O Xbox não retornou o identificador necessário para o jogo.".to_string())?;

    let minecraft_response = client
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&json!({
            "identityToken": format!(
                "XBL3.0 x={user_hash};{}",
                xsts.token
            )
        }))
        .send()
        .await
        .map_err(|error| format!("Não foi possível autenticar no Minecraft: {error}"))?;
    if !minecraft_response.status().is_success() {
        return Err(format!(
            "O Minecraft rejeitou a sessão Xbox (HTTP {}).",
            minecraft_response.status()
        ));
    }
    let minecraft_token: MinecraftLoginResponse = minecraft_response
        .json()
        .await
        .map_err(|error| format!("O Minecraft retornou uma sessão inválida: {error}"))?;

    let profile_response = client
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&minecraft_token.access_token)
        .send()
        .await
        .map_err(|error| format!("Não foi possível consultar o perfil Minecraft: {error}"))?;
    if profile_response.status() == StatusCode::NOT_FOUND {
        return Err("Esta conta Microsoft não possui Minecraft: Java Edition.".to_string());
    }
    if !profile_response.status().is_success() {
        return Err(format!(
            "Não foi possível validar o perfil Minecraft (HTTP {}).",
            profile_response.status()
        ));
    }
    let profile: MinecraftProfile = profile_response
        .json()
        .await
        .map_err(|error| format!("O Minecraft retornou um perfil inválido: {error}"))?;
    Ok(MinecraftAuthentication {
        xuid: xbox_id,
        profile,
        access_token: minecraft_token.access_token,
    })
}

fn save_microsoft_account(
    app: &AppHandle,
    profile: MinecraftProfile,
    refresh_token: &str,
    client_id: &str,
) -> Result<AccountStore, String> {
    let uuid = normalize_uuid(&profile.id)?;
    let old_store = read_accounts(app)?;
    let old_refresh_token = match credential_entry(&uuid)?.get_password() {
        Ok(token) => Some(token),
        Err(keyring::Error::NoEntry) => None,
        Err(error) => {
            return Err(format!(
                "Não foi possível consultar o cofre do sistema: {error}"
            ));
        }
    };
    store_refresh_token(&uuid, refresh_token)?;

    let mut store = old_store.clone();
    let account = LauncherAccount {
        username: profile.name,
        uuid: uuid.clone(),
        account_type: AccountType::Microsoft,
        microsoft_client_id: Some(client_id.to_string()),
    };
    if let Some(existing) = store.accounts.iter_mut().find(|saved| saved.uuid == uuid) {
        *existing = account;
    } else {
        store.accounts.push(account);
    }
    store.active_account_uuid = Some(uuid.clone());
    if let Err(error) = write_accounts(app, &store) {
        let rollback = match old_refresh_token {
            Some(token) => store_refresh_token(&uuid, &token),
            None => delete_refresh_token(&uuid),
        };
        return match rollback {
            Ok(()) => Err(error),
            Err(rollback_error) => Err(format!(
                "{error} Também falhou a restauração da credencial: {rollback_error}"
            )),
        };
    }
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
    let old_store = read_accounts(&app)?;
    let removed = old_store
        .accounts
        .iter()
        .find(|account| account.uuid.eq_ignore_ascii_case(&uuid))
        .cloned()
        .ok_or_else(|| "A conta selecionada não foi encontrada.".to_string())?;
    let mut store = old_store.clone();
    store
        .accounts
        .retain(|account| !account.uuid.eq_ignore_ascii_case(&uuid));
    if store.active_account_uuid.as_deref() == Some(uuid.as_str()) {
        store.active_account_uuid = store.accounts.first().map(|account| account.uuid.clone());
    }
    let old_refresh_token = if removed.account_type == AccountType::Microsoft {
        let entry = credential_entry(&removed.uuid)?;
        let token = match entry.get_password() {
            Ok(token) => Some(token),
            Err(keyring::Error::NoEntry) => None,
            Err(error) => {
                return Err(format!(
                    "Não foi possível consultar o cofre do sistema: {error}"
                ))
            }
        };
        if token.is_some() {
            entry.delete_credential().map_err(|error| {
                format!("Não foi possível remover a sessão Microsoft do cofre do sistema: {error}")
            })?;
        }
        token
    } else {
        None
    };
    if let Err(error) = write_accounts(&app, &store) {
        if let Some(token) = old_refresh_token {
            if let Err(restore_error) = store_refresh_token(&removed.uuid, &token) {
                return Err(format!(
                    "{error} Também falhou a restauração da credencial: {restore_error}"
                ));
            }
        }
        return Err(error);
    }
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
    let root = crate::paths::data_root(&app)?;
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
    use super::{
        normalize_uuid, offline_uuid, validate_client_id, validate_username, AccountStore,
        AccountType, LauncherAccount,
    };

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
            accounts: vec![LauncherAccount {
                username: "Notch".to_string(),
                uuid: offline_uuid("Notch"),
                account_type: AccountType::Offline,
                microsoft_client_id: None,
            }],
            active_account_uuid: Some(offline_uuid("Notch")),
        };
        let serialized = serde_json::to_value(store).expect("account state should serialize");

        assert_eq!(serialized["activeAccountUuid"], offline_uuid("Notch"));
        assert_eq!(serialized["accounts"][0]["username"], "Notch");
        assert_eq!(serialized["accounts"][0]["uuid"], offline_uuid("Notch"));
        assert_eq!(serialized["accounts"][0]["accountType"], "offline");
        assert!(serialized["accounts"][0].get("microsoftClientId").is_none());
    }

    #[test]
    fn microsoft_accounts_persist_their_public_client_id() {
        let account = LauncherAccount {
            username: "Alex".to_string(),
            uuid: "01234567-89ab-cdef-0123-456789abcdef".to_string(),
            account_type: AccountType::Microsoft,
            microsoft_client_id: Some("fedcba98-7654-3210-fedc-ba9876543210".to_string()),
        };
        let serialized = serde_json::to_value(account).expect("Microsoft account should serialize");

        assert_eq!(serialized["accountType"], "microsoft");
        assert_eq!(
            serialized["microsoftClientId"],
            "fedcba98-7654-3210-fedc-ba9876543210"
        );
    }

    #[test]
    fn legacy_accounts_default_to_offline_and_minecraft_uuids_are_normalized() {
        let legacy: AccountStore = serde_json::from_str(
            r#"{"accounts":[{"username":"Notch","uuid":"b50ad385-829d-3141-a216-7e7d7539ba7f"}]}"#,
        )
        .expect("legacy account stores remain readable");
        assert_eq!(legacy.accounts[0].account_type, AccountType::Offline);
        assert!(legacy.accounts[0].microsoft_client_id.is_none());
        assert_eq!(
            normalize_uuid("B50AD385829D3141A2167E7D7539BA7F").unwrap(),
            "b50ad385-829d-3141-a216-7e7d7539ba7f"
        );
        assert!(normalize_uuid("not-a-uuid").is_err());
    }

    #[test]
    fn client_id_validation_accepts_guid_and_rejects_malformed_values() {
        let valid = "01234567-89AB-CDEF-0123-456789ABCDEF";
        assert_eq!(
            validate_client_id(valid).unwrap(),
            "01234567-89ab-cdef-0123-456789abcdef"
        );
        assert!(validate_client_id("00000000402b5328").is_err());
        assert!(validate_client_id("not-a-client-id").is_err());
    }

    #[test]
    fn authorization_callback_requires_matching_state_and_returns_the_code() {
        assert_eq!(
            super::parse_authorization_callback("/?code=auth-code&state=expected", "expected")
                .unwrap(),
            "auth-code"
        );
        assert!(super::parse_authorization_callback(
            "/?code=auth-code&state=unexpected",
            "expected"
        )
        .is_err());
        assert!(super::parse_authorization_callback(
            "/?error=access_denied&state=expected",
            "expected"
        )
        .unwrap_err()
        .contains("access_denied"));
    }
}
