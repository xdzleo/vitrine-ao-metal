//! Ícones do esquema local da Steam, associados pelo identificador da conquista.
//! O arquivo é um cache privado do cliente: falhas de formato deixam a arte
//! indisponível, sem invalidar nomes/estado recebidos pelo auxiliar Steam.
use std::collections::HashMap;

#[derive(Default)]
struct Node {
    values: HashMap<String, String>,
    children: Vec<(String, Node)>,
}

fn string<'a>(data: &mut &'a [u8]) -> Option<&'a str> {
    let end = data.iter().position(|&v| v == 0)?;
    let value = std::str::from_utf8(&data[..end]).ok()?;
    *data = &data[end + 1..];
    Some(value)
}

fn node(data: &mut &[u8], depth: usize) -> Option<Node> {
    if depth > 24 { return None; }
    let mut out = Node::default();
    loop {
        let (&kind, rest) = data.split_first()?;
        *data = rest;
        if kind == 8 { return Some(out); }
        let key = string(data)?.to_owned();
        match kind {
            0 => out.children.push((key, node(data, depth + 1)?)),
            1 => { out.values.insert(key, string(data)?.to_owned()); }
            2 | 3 | 4 | 6 => *data = data.get(4..)?,
            7 => *data = data.get(8..)?,
            _ => return None,
        }
    }
}

fn image_url(app: u32, file: &str) -> Option<String> {
    let (hash, ext) = file.rsplit_once('.')?;
    if hash.len() != 40 || !hash.bytes().all(|v| v.is_ascii_hexdigit())
        || !matches!(ext, "jpg" | "png") { return None; }
    Some(format!("https://cdn.akamai.steamstatic.com/steamcommunity/public/images/apps/{app}/{file}"))
}

pub fn parse(data: &[u8], app: u32) -> Option<HashMap<String, String>> {
    if data.len() > 4 * 1024 * 1024 { return None; }
    let tree = node(&mut &data[..], 0)?;
    let mut output = HashMap::new();
    fn walk(n: &Node, app: u32, output: &mut HashMap<String, String>) {
        if let Some(id) = n.values.get("name") {
            if let Some((_, display)) = n.children.iter().find(|(k, _)| k == "display") {
                if let Some(url) = display.values.get("icon").and_then(|f| image_url(app, f)) {
                    output.entry(id.clone()).or_insert(url);
                }
            }
        }
        for (_, child) in &n.children { walk(child, app, output); }
    }
    walk(&tree, app, &mut output);
    Some(output)
}

pub fn load(app: u32) -> HashMap<String, String> {
    let Some(root) = crate::installed::steam_root() else { return HashMap::new(); };
    let path = root.join("appcache/stats").join(format!("UserGameStatsSchema_{app}.bin"));
    // Limite antes da alocação e parser que rejeita arquivo truncado.
    if std::fs::metadata(&path).map_or(true, |m| m.len() > 4 * 1024 * 1024) { return HashMap::new(); }
    std::fs::read(path).ok().and_then(|b| parse(&b, app)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relaciona_pelo_id_e_ignora_nome_localizado() {
        let mut b = b"\0app\0\0bits\0\0one\0\x01name\0FIRST\0\0display\0\0name\0\x01brazilian\0Primeira\0\x08\x01icon\0".to_vec();
        b.extend_from_slice(b"0123456789abcdef0123456789abcdef01234567.jpg\0\x08\x08\x08\x08\x08");
        let result = parse(&b, 42).unwrap();
        assert!(result["FIRST"].ends_with("/42/0123456789abcdef0123456789abcdef01234567.jpg"));
        assert!(!result.contains_key("Primeira"));
        for length in 0..b.len()-1 { assert!(parse(&b[..length],42).is_none()); }
    }
    #[test]
    fn rejeita_urls_externas_e_caminhos() {
        for input in ["../../x.jpg", "https://other.invalid/a.png", "x.jpg", "0123456789abcdef0123456789abcdef01234567.exe"] {
            assert!(image_url(1,input).is_none());
        }
    }
}
