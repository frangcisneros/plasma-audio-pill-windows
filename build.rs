use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=locales");
    let dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("locales");
    let names = [
        ("ar", "العربية"), ("ca", "català"), ("zh-CN", "中文（简体）"), ("zh-TW", "中文（繁體）"),
        ("hr", "hrvatski jezik"), ("cs", "čeština"), ("nl", "Nederlands"), ("fi", "suomi"),
        ("fr", "français"), ("de", "Deutsch"), ("he", "עברית"), ("hi", "हिन्दी"),
        ("hu", "magyar"), ("id", "Bahasa Indonesia"), ("it", "Italiano"), ("ja", "日本語"),
        ("ko", "한국어"), ("pl", "polski"), ("pt-BR", "Português (Brasil)"), ("ru", "Русский"),
        ("sk", "slovenčina"), ("es", "Español"), ("ta", "தமிழ்"), ("th", "ไทย"),
        ("tr", "Türkçe"), ("uk", "Українська"), ("vi", "Tiếng Việt"), ("en-US", "English"),
    ];
    let mut out = String::from("pub static LOCALES: &[(&str, &str, &str)] = &[\n");
    for (code, name) in names {
        let p = dir.join(format!("Dictionary-{code}.xaml"));
        if p.exists() {
            let abs = p.to_string_lossy().replace('\\', "/");
            out.push_str(&format!("    ({code:?}, {name:?}, include_str!({abs:?})),\n"));
        }
    }
    out.push_str("];\n");
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("locales_index.rs"), out).unwrap();
}
