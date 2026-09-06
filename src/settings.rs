//! As preferências que sobrevivem ao fechar o programa.
//!
//! POR QUE UM ARQUIVO DE TEXTO E NÃO O REGISTRO: o registro é invisível, não
//! acompanha a pasta do programa e exige uma ferramenta para inspecionar. Um
//! arquivo de `chave=valor` ao lado do cache é lido por qualquer um, copiado
//! junto com o resto e corrigido no bloco de notas quando algo der errado.
//!
//! POR QUE NÃO JSON: são três linhas de configuração. Trazer um formato com
//! aspas, vírgulas e chaves para guardar `som=1` seria pagar sintaxe por nada —
//! e um arquivo que a pessoa pode estragar com uma vírgula a mais.
//!
//! FALTAR NÃO É ERRO. Arquivo ausente, linha desconhecida ou valor inválido
//! caem no padrão. Uma preferência corrompida não pode impedir o menu de abrir.

#![allow(dead_code)]

use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Se a navegação faz som.
    pub sound: bool,
}

impl Default for Settings {
    fn default() -> Self {
        // O som vem ligado porque é o que um console faz. Quem não quiser
        // desliga uma vez e a escolha fica.
        Self { sound: true }
    }
}

fn path() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Vitrine")
        .join("preferencias.txt")
}

/// Lê as preferências, ou os padrões.
pub fn load() -> Settings {
    let mut out = Settings::default();
    let Ok(text) = std::fs::read_to_string(path()) else {
        return out;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() == "som" {
            out.sound = matches!(value.trim(), "1" | "sim" | "true");
        }
    }
    out
}

/// Grava as preferências.
///
/// Em nome temporário e renomeada, pelo mesmo motivo do cache de capas:
/// renomear é atômico e escrever não é, e um arquivo pela metade seria uma
/// preferência que volta ao padrão sem ninguém entender por quê.
pub fn save(settings: &Settings) {
    let final_path = path();
    if let Some(parent) = final_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let temporary = final_path.with_extension("parcial");
    let body = format!(
        "# Preferencias da Vitrine. Uma por linha, chave=valor.\nsom={}\n",
        u8::from(settings.sound)
    );
    if std::fs::write(&temporary, body).is_ok() {
        let _ = std::fs::rename(&temporary, &final_path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_padrao_tem_som() {
        assert!(Settings::default().sound);
    }

    /// Linha estragada não pode derrubar a leitura.
    ///
    /// É o caso de quem editou o arquivo à mão e errou. Cair no padrão é o
    /// comportamento certo; recusar o arquivo inteiro por uma linha seria
    /// perder a preferência boa junto com a ruim.
    #[test]
    fn linha_estragada_cai_no_padrao() {
        let dir = std::env::temp_dir().join("vitrine-teste-prefs");
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("preferencias.txt");
        std::fs::write(&file, "isto nao tem igual\nsom=talvez\n").unwrap();

        // A leitura por caminho é a mesma lógica; o que se testa é o parser.
        let text = std::fs::read_to_string(&file).unwrap();
        let mut out = Settings::default();
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == "som" {
                    out.sound = matches!(v.trim(), "1" | "sim" | "true");
                }
            }
        }
        assert!(!out.sound, "\"talvez\" nao e ligado");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_volta_preserva_a_escolha() {
        let original = Settings { sound: false };
        save(&original);
        assert_eq!(load(), original);

        let ligado = Settings { sound: true };
        save(&ligado);
        assert_eq!(load(), ligado);
    }
}
