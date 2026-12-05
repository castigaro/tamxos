//! Reader for the build manifest (`tamxos.toml`): a small TOML subset with sections, strings, integers and string arrays.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Str(String),
    Int(i64),
    List(Vec<String>),
}

#[derive(Clone, Debug, Default)]
pub struct Manifest {
    pub dir: PathBuf,
    sections: HashMap<String, HashMap<String, Value>>,
}

impl Manifest {
    pub fn load(path: &Path) -> Result<Manifest, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
        let mut m = Manifest::parse(&text).map_err(|e| format!("{}: {}", path.display(), e))?;
        m.dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        Ok(m)
    }

    pub fn parse(text: &str) -> Result<Manifest, String> {
        let mut m = Manifest::default();
        let mut section = String::new();
        for (i, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let no = i + 1;
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = name.trim().to_string();
                m.sections.entry(section.clone()).or_default();
                continue;
            }
            let (key, value) = line.split_once('=').ok_or_else(|| format!("line {}: expected key = value", no))?;
            let value = parse_value(value.trim()).map_err(|e| format!("line {}: {}", no, e))?;
            m.sections.entry(section.clone()).or_default().insert(key.trim().to_string(), value);
        }
        Ok(m)
    }

    fn get(&self, section: &str, key: &str) -> Result<&Value, String> {
        self.sections
            .get(section)
            .and_then(|s| s.get(key))
            .ok_or_else(|| format!("manifest needs [{}] {}", section, key))
    }

    /// Whether a section exists, so an optional section can switch an output on.
    pub fn has_section(&self, section: &str) -> bool {
        self.sections.contains_key(section)
    }

    pub fn string(&self, section: &str, key: &str) -> Result<String, String> {
        match self.get(section, key)? {
            Value::Str(s) => Ok(s.clone()),
            _ => Err(format!("[{}] {} must be a string", section, key)),
        }
    }

    pub fn string_or(&self, section: &str, key: &str, default: &str) -> Result<String, String> {
        match self.sections.get(section).and_then(|s| s.get(key)) {
            None => Ok(default.to_string()),
            Some(Value::Str(s)) => Ok(s.clone()),
            Some(_) => Err(format!("[{}] {} must be a string", section, key)),
        }
    }

    pub fn int(&self, section: &str, key: &str) -> Result<i64, String> {
        match self.get(section, key)? {
            Value::Int(v) => Ok(*v),
            _ => Err(format!("[{}] {} must be an integer", section, key)),
        }
    }

    pub fn int_or(&self, section: &str, key: &str, default: i64) -> Result<i64, String> {
        match self.sections.get(section).and_then(|s| s.get(key)) {
            None => Ok(default),
            Some(Value::Int(v)) => Ok(*v),
            Some(_) => Err(format!("[{}] {} must be an integer", section, key)),
        }
    }

    pub fn list(&self, section: &str, key: &str) -> Result<Vec<String>, String> {
        match self.get(section, key)? {
            Value::List(l) => Ok(l.clone()),
            Value::Str(s) => Ok(vec![s.clone()]),
            _ => Err(format!("[{}] {} must be a list of strings", section, key)),
        }
    }

    /// All string entries of a section as (key, value) pairs; quoted keys lose their quotes.
    pub fn section_strings(&self, section: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if let Some(s) = self.sections.get(section) {
            let mut keys: Vec<&String> = s.keys().collect();
            keys.sort();
            for k in keys {
                if let Value::Str(v) = &s[k] {
                    out.push((k.trim_matches('"').to_string(), v.clone()));
                }
            }
        }
        out
    }

    /// Resolves a manifest path relative to the manifest's directory.
    pub fn path(&self, rel: &str) -> PathBuf {
        self.dir.join(rel)
    }
}

fn parse_value(s: &str) -> Result<Value, String> {
    if let Some(inner) = s.strip_prefix('"') {
        let end = inner.find('"').ok_or_else(|| "unterminated string".to_string())?;
        return Ok(Value::Str(inner[..end].to_string()));
    }
    if let Some(inner) = s.strip_prefix('[') {
        let end = inner.rfind(']').ok_or_else(|| "unterminated list".to_string())?;
        let mut items = Vec::new();
        for part in inner[..end].split(',') {
            let p = part.trim();
            if p.is_empty() {
                continue;
            }
            match parse_value(p)? {
                Value::Str(s) => items.push(s),
                _ => return Err("lists may only hold strings".to_string()),
            }
        }
        return Ok(Value::List(items));
    }
    let clean: String = s.chars().filter(|c| *c != '_').collect();
    let v = if let Some(h) = clean.strip_prefix("0x") {
        i64::from_str_radix(h, 16).map_err(|_| format!("bad number {}", s))?
    } else {
        clean.parse::<i64>().map_err(|_| format!("bad value {}", s))?
    };
    Ok(Value::Int(v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sections_and_values() {
        let m = Manifest::parse(
            "# comment\n[image]\nout = \"tamxos.img\"\nstage2_sectors = 8\n\n[kernel]\nload_address = 0x100000\nsources = [\"a.tmxl\", \"b.tmxl\"]\n",
        )
        .unwrap();
        assert_eq!(m.string("image", "out").unwrap(), "tamxos.img");
        assert_eq!(m.int("image", "stage2_sectors").unwrap(), 8);
        assert_eq!(m.int("kernel", "load_address").unwrap(), 0x100000);
        assert_eq!(m.list("kernel", "sources").unwrap(), vec!["a.tmxl", "b.tmxl"]);
        assert_eq!(m.int_or("kernel", "stack_size", 4096).unwrap(), 4096);
        assert!(m.string("kernel", "entry").is_err());
        assert!(m.has_section("image") && m.has_section("kernel"));
        assert!(!m.has_section("efi"));
        let e = Manifest::parse("[efi]\nout = \"tamxos.efi\"\nloader = \"boot/uefi.asm\"\n").unwrap();
        assert!(e.has_section("efi"));
        assert_eq!(e.string("efi", "loader").unwrap(), "boot/uefi.asm");
    }
}
