use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, io::ErrorKind, path::PathBuf};
use tauri::AppHandle;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceStore {
    pub instances: Vec<Value>,
}

fn instances_path(app: &AppHandle) -> Result<PathBuf, String> {
    crate::paths::data_root(app).map(|directory| directory.join("instances.json"))
}

fn validate_instances(instances: &[Value]) -> Result<(), String> {
    if instances
        .iter()
        .any(|instance| !instance.get("name").is_some_and(Value::is_string))
    {
        return Err("A lista de instâncias contém um item inválido.".to_string());
    }
    Ok(())
}

fn merge_missing_fields(target: &mut Value, source: &Value) -> bool {
    match (target, source) {
        (Value::Object(target), Value::Object(source)) => {
            let mut changed = false;
            for (key, source_value) in source {
                if let Some(target_value) = target.get_mut(key) {
                    changed |= merge_missing_fields(target_value, source_value);
                } else {
                    target.insert(key.clone(), source_value.clone());
                    changed = true;
                }
            }
            changed
        }
        (Value::Array(target), Value::Array(source)) => {
            let mut changed = false;
            for value in source {
                if !target.contains(value) {
                    target.push(value.clone());
                    changed = true;
                }
            }
            changed
        }
        _ => false,
    }
}

fn merge_legacy_instances(current: &mut Vec<Value>, legacy: Vec<Value>) -> Result<bool, String> {
    validate_instances(&legacy)?;
    let mut changed = false;
    for instance in legacy {
        let name = instance
            .get("name")
            .and_then(Value::as_str)
            .expect("validated instance name");
        if let Some(existing) = current.iter_mut().find(|existing| {
            existing
                .get("name")
                .and_then(Value::as_str)
                .is_some_and(|existing_name| existing_name.eq_ignore_ascii_case(name))
        }) {
            changed |= merge_missing_fields(existing, &instance);
        } else {
            current.push(instance);
            changed = true;
        }
    }
    Ok(changed)
}

fn write_instances(app: &AppHandle, instances: &[Value]) -> Result<(), String> {
    validate_instances(instances)?;
    let path = instances_path(app)?;
    let contents = serde_json::to_vec_pretty(&InstanceStore {
        instances: instances.to_vec(),
    })
    .map_err(|error| format!("Não foi possível preparar o arquivo de instâncias: {error}"))?;
    fs::write(&path, contents)
        .map_err(|error| format!("Não foi possível salvar {}: {error}", path.display()))
}

#[tauri::command]
pub fn load_instances(
    app: AppHandle,
    legacy_instances: Option<Vec<Value>>,
    default_instances: Vec<Value>,
) -> Result<InstanceStore, String> {
    let path = instances_path(&app)?;
    let mut store = match fs::read(&path) {
        Ok(contents) => serde_json::from_slice::<InstanceStore>(&contents)
            .map_err(|error| format!("Não foi possível ler {}: {error}", path.display()))?,
        Err(error) if error.kind() == ErrorKind::NotFound => InstanceStore {
            instances: legacy_instances.clone().unwrap_or(default_instances),
        },
        Err(error) => return Err(format!("Não foi possível ler {}: {error}", path.display())),
    };

    validate_instances(&store.instances)?;
    let mut changed = !path.is_file();
    if let Some(legacy_instances) = legacy_instances {
        changed |= merge_legacy_instances(&mut store.instances, legacy_instances)?;
    }
    if changed {
        write_instances(&app, &store.instances)?;
    }

    Ok(store)
}

#[tauri::command]
pub fn save_instances(app: AppHandle, instances: Vec<Value>) -> Result<InstanceStore, String> {
    write_instances(&app, &instances)?;
    Ok(InstanceStore { instances })
}

#[cfg(test)]
mod tests {
    use super::{merge_legacy_instances, validate_instances};
    use serde_json::json;

    #[test]
    fn legacy_instances_are_merged_without_replacing_saved_metadata() {
        let mut current = vec![json!({
            "name": "For PvP",
            "version": "Fabric 1.21.11",
            "tags": ["PvP"]
        })];
        let changed = merge_legacy_instances(
            &mut current,
            vec![
                json!({
                    "name": "for pvp",
                    "style": "blue",
                    "tags": ["Fabric"]
                }),
                json!({"name": "Legacy", "version": "Forge 1.8.9"}),
            ],
        )
        .unwrap();

        assert!(changed);
        assert_eq!(
            current,
            vec![
                json!({
                    "name": "For PvP",
                    "version": "Fabric 1.21.11",
                    "style": "blue",
                    "tags": ["PvP", "Fabric"]
                }),
                json!({"name": "Legacy", "version": "Forge 1.8.9"}),
            ]
        );
    }

    #[test]
    fn invalid_instance_records_are_rejected() {
        assert!(validate_instances(&[json!({"version": "1.21"})]).is_err());
    }
}
