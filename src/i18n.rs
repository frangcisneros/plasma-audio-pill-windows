include!(concat!(env!("OUT_DIR"), "/locales_index.rs"));

pub struct I18n {
    pub lang: String,
    map: std::collections::HashMap<String, String>,
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '&' { out.push(c); continue; }
        let mut ent = String::new();
        while let Some(&n) = chars.peek() {
            if n == ';' { chars.next(); break; }
            ent.push(n); chars.next();
        }
        match ent.as_str() {
            "amp" => out.push('&'), "lt" => out.push('<'), "gt" => out.push('>'),
            "quot" => out.push('"'), "apos" => out.push('\''),
            _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                if let Ok(v) = u32::from_str_radix(&ent[2..], 16) { if let Some(ch) = char::from_u32(v) { out.push(ch); } }
            }
            _ if ent.starts_with('#') => {
                if let Ok(v) = ent[1..].parse::<u32>() { if let Some(ch) = char::from_u32(v) { out.push(ch); } }
            }
            _ => { out.push('&'); out.push_str(&ent); out.push(';'); }
        }
    }
    out
}

pub fn parse_dictionary(xaml: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let mut rest = xaml;
    while let Some(i) = rest.find("x:Key=\"") {
        let after = &rest[i + 7..];
        let Some(q) = after.find('"') else { break };
        let key = after[..q].to_string();
        let after_key = &after[q + 1..];
        let Some(gt) = after_key.find('>') else { break };
        let value_start = &after_key[gt + 1..];
        let Some(end) = value_start.find("</") else { break };
        let val = unescape(&value_start[..end]);
        map.insert(key, val);
        rest = &value_start[end..];
    }
    map
}

fn system_language() -> String {
    use windows::Win32::Globalization::GetUserDefaultLocaleName;
    let mut buf = [0u16; 85];
    unsafe {
        let n = GetUserDefaultLocaleName(&mut buf);
        if n > 1 {
            let s = String::from_utf16_lossy(&buf[..(n as usize - 1)]);
            return s;
        }
    }
    "en-US".to_string()
}

impl I18n {
    pub fn new(setting: &str) -> Self {
        let mut lang = if setting == "system" || setting.is_empty() { system_language() } else { setting.to_string() };
        if lang == "system" { lang = system_language(); }
        if !LOCALES.iter().any(|(c, _, _)| *c == lang) {
            let prefix = lang.split('-').next().unwrap_or("en").to_string();
            if let Some((c, _, _)) = LOCALES.iter().find(|(c, _, _)| c.starts_with(&prefix)) { lang = c.to_string(); }
            else { lang = "en-US".to_string(); }
        }
        let mut map = std::collections::HashMap::new();
        if let Some((_, _, xaml)) = LOCALES.iter().find(|(c, _, _)| *c == "en-US") { map = parse_dictionary(xaml); }
        if let Some((_, _, xaml)) = LOCALES.iter().find(|(c, _, _)| *c == lang) {
            map.extend(parse_dictionary(xaml));
        }
        Self { lang, map }
    }
    pub fn t(&self, key: &str) -> String {
        self.map.get(key).cloned().unwrap_or_else(|| key.to_string())
    }
    pub fn has(&self, key: &str) -> bool { self.map.contains_key(key) }
    pub fn is_rtl(&self) -> bool { self.lang == "ar" || self.lang == "he" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionary_parses_and_unescapes() {
        let xaml = r#"<ResourceDictionary>
            <system:String x:Key="Hello">Hello &amp; goodbye</system:String>
            <system:String x:Key="Multi">Line 1
Line 2</system:String>
        </ResourceDictionary>"#;
        let m = parse_dictionary(xaml);
        assert_eq!(m.get("Hello").map(String::as_str), Some("Hello & goodbye"));
        assert_eq!(m.get("Multi").map(String::as_str), Some("Line 1\nLine 2"));
    }

    #[test]
    fn english_and_spanish_are_embedded() {
        assert!(LOCALES.iter().any(|(code, _, _)| *code == "en-US"));
        assert!(LOCALES.iter().any(|(code, _, _)| *code == "es"));
        let en = I18n::new("en-US");
        assert_eq!(en.t("HomeTitle"), "Home");
        let es = I18n::new("es");
        assert_eq!(es.t("LockWindow_LockOn"), "activado");
    }
}
