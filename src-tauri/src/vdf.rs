use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum VdfValue {
    String(String),
    Map(HashMap<String, VdfValue>),
}

impl VdfValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            VdfValue::String(s) => Some(s.as_str()),
            VdfValue::Map(_) => None,
        }
    }

    pub fn as_map(&self) -> Option<&HashMap<String, VdfValue>> {
        match self {
            VdfValue::Map(m) => Some(m),
            VdfValue::String(_) => None,
        }
    }

    pub fn get_ci(&self, key: &str) -> Option<&VdfValue> {
        let map = self.as_map()?;
        if let Some(v) = map.get(key) {
            return Some(v);
        }
        let lower = key.to_ascii_lowercase();
        map.iter()
            .find(|(k, _)| k.to_ascii_lowercase() == lower)
            .map(|(_, v)| v)
    }

    pub fn get_str_ci(&self, key: &str) -> Option<&str> {
        self.get_ci(key)?.as_str()
    }
}

pub fn parse_vdf(input: &str) -> Result<VdfValue, String> {
    let tokens = tokenize(input)?;
    let mut pos = 0;
    let map = parse_map(&tokens, &mut pos, false)?;
    Ok(VdfValue::Map(map))
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Str(String),
    OpenBrace,
    CloseBrace,
}

fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() || c == '\u{feff}' {
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '{' {
            tokens.push(Token::OpenBrace);
            i += 1;
            continue;
        }
        if c == '}' {
            tokens.push(Token::CloseBrace);
            i += 1;
            continue;
        }
        if c == '"' {
            i += 1;
            let mut s = String::new();
            let mut closed = false;
            while i < chars.len() {
                let ch = chars[i];
                if ch == '\\' && i + 1 < chars.len() {
                    let next = chars[i + 1];
                    match next {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        'r' => s.push('\r'),
                        '\\' => s.push('\\'),
                        '"' => s.push('"'),
                        other => s.push(other),
                    }
                    i += 2;
                    continue;
                }
                if ch == '"' {
                    closed = true;
                    i += 1;
                    break;
                }
                s.push(ch);
                i += 1;
            }
            if !closed {
                return Err("Unterminated quoted string in VDF".to_string());
            }
            tokens.push(Token::Str(s));
            continue;
        }
        // Unquoted token
        let mut s = String::new();
        while i < chars.len()
            && !chars[i].is_whitespace()
            && chars[i] != '{'
            && chars[i] != '}'
            && chars[i] != '"'
        {
            s.push(chars[i]);
            i += 1;
        }
        if !s.is_empty() {
            tokens.push(Token::Str(s));
        }
    }

    Ok(tokens)
}

fn parse_map(
    tokens: &[Token],
    pos: &mut usize,
    expect_close: bool,
) -> Result<HashMap<String, VdfValue>, String> {
    let mut map = HashMap::new();
    while *pos < tokens.len() {
        match &tokens[*pos] {
            Token::CloseBrace => {
                if expect_close {
                    *pos += 1;
                    return Ok(map);
                } else {
                    return Err("Unexpected '}' at top level".to_string());
                }
            }
            Token::Str(key) => {
                let key = key.clone();
                *pos += 1;
                if *pos >= tokens.len() {
                    return Err(format!("Unexpected EOF after key '{key}'"));
                }
                match &tokens[*pos] {
                    Token::Str(val) => {
                        map.insert(key, VdfValue::String(val.clone()));
                        *pos += 1;
                    }
                    Token::OpenBrace => {
                        *pos += 1;
                        let nested = parse_map(tokens, pos, true)?;
                        map.insert(key, VdfValue::Map(nested));
                    }
                    Token::CloseBrace => {
                        return Err(format!("Unexpected '}}' after key '{key}'"));
                    }
                }
            }
            Token::OpenBrace => {
                return Err("Unexpected '{' without key".to_string());
            }
        }
    }
    if expect_close {
        return Err("Missing closing '}' in VDF".to_string());
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_libraryfolders_vdf() {
        let sample = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps"
		{
			"228980"		"12345"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
		"label"		"Games"
		"apps"
		{
			"1091500"		"70000000000"
		}
	}
}
"#;
        let root = parse_vdf(sample).expect("valid vdf");
        let libs = root.get_ci("libraryfolders").expect("libraryfolders").as_map().unwrap();
        assert_eq!(
            libs.get("0").unwrap().get_str_ci("path").unwrap(),
            "C:\\Program Files (x86)\\Steam"
        );
        assert_eq!(
            libs.get("1").unwrap().get_str_ci("path").unwrap(),
            "D:\\SteamLibrary"
        );
    }

    #[test]
    fn test_parse_appmanifest_acf() {
        let sample = r#"
"AppState"
{
	"appid"		"1245620"
	"Universe"		"1"
	"name"		"ELDEN RING"
	"StateFlags"		"4"
	"LastPlayed"		"1735000000"
	"SizeOnDisk"		"68719476736"
}
"#;
        let root = parse_vdf(sample).expect("valid acf");
        let state = root.get_ci("AppState").expect("AppState");
        assert_eq!(state.get_str_ci("appid"), Some("1245620"));
        assert_eq!(state.get_str_ci("name"), Some("ELDEN RING"));
        assert_eq!(state.get_str_ci("SizeOnDisk"), Some("68719476736"));
        assert_eq!(state.get_str_ci("LastPlayed"), Some("1735000000"));
    }
}
