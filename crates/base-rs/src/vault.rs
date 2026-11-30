use crate::value::{Error, File, Link, Result, Value};

pub fn file_field(f: &File, name: &str) -> Result<Value> {
    let value = match name {
        "path" => Value::String(f.path.clone()),
        "name" => Value::String(file_name(&f.path).to_string()),
        "basename" => Value::String(basename(file_name(&f.path)).to_string()),
        "ext" => Value::String(ext(file_name(&f.path)).to_string()),
        "folder" => Value::String(folder(&f.path).to_string()),
        "ctime" => f.ctime.map_or(Value::Null, Value::Date),
        "mtime" => f.mtime.map_or(Value::Null, Value::Date),
        "tags" => Value::List(f.tags.iter().cloned().map(Value::String).collect()),
        "links" => Value::List(f.links.iter().cloned().map(Value::String).collect()),
        "properties" => Value::Object(f.properties.clone()),
        _ => {
            return Err(Error::UnknownField {
                ty: "file",
                field: name.to_string(),
            });
        }
    };
    Ok(value)
}

pub fn file_method(f: &File, method: &str, args: &[Value]) -> Result<Value> {
    let value = match (method, args) {
        ("asLink", []) => Value::Link(Link {
            path: f.path.clone(),
            display: None,
        }),
        ("asLink", [display]) => Value::Link(Link {
            path: f.path.clone(),
            display: Some(display.as_str()?.to_string()),
        }),
        ("hasLink", [other]) => {
            let target = target_path(other)?;
            Value::Bool(f.links.iter().any(|l| l == target))
        }
        ("hasTag", tags) => {
            let wanted = tags
                .iter()
                .map(|t| t.as_str().map(norm_tag))
                .collect::<Result<Vec<_>>>()?;
            Value::Bool(f.tags.iter().any(|t| wanted.contains(&norm_tag(t))))
        }
        ("hasProperty", [name]) => Value::Bool(f.properties.contains_key(name.as_str()?)),
        ("inFolder", [folder_arg]) => Value::Bool(in_folder(&f.path, folder_arg.as_str()?)),
        _ => {
            return Err(Error::UnknownMethod {
                ty: "file",
                method: method.to_string(),
            });
        }
    };
    Ok(value)
}

pub fn link_method(l: &Link, method: &str, args: &[Value]) -> Result<Value> {
    let value = match (method, args) {
        // Without a vault, only the path is known; resolve metadata upstream if needed.
        ("asFile", []) => Value::File(File {
            path: l.path.clone(),
            ..File::default()
        }),
        ("linksTo", [other]) => Value::Bool(target_path(other)? == l.path),
        _ => {
            return Err(Error::UnknownMethod {
                ty: "link",
                method: method.to_string(),
            });
        }
    };
    Ok(value)
}

fn target_path(v: &Value) -> Result<&str> {
    match v {
        Value::File(f) => Ok(&f.path),
        Value::Link(l) => Ok(&l.path),
        other => Err(Error::Type {
            expected: "file or link",
            got: other.type_name(),
        }),
    }
}

fn norm_tag(tag: &str) -> &str {
    tag.trim_start_matches('#')
}

fn in_folder(path: &str, folder: &str) -> bool {
    let folder = folder.trim_matches('/');
    folder.is_empty() || path.starts_with(format!("{folder}/").as_str())
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn basename(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((base, _)) if !base.is_empty() => base,
        _ => name,
    }
}

fn ext(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((base, e)) if !base.is_empty() => e,
        _ => "",
    }
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}
