//! O PILOTO DOS INSTALADORES: nenhum instalador aparece na tela, e nenhum espera um clique.
//!
//! O DEFEITO: só Inno, NSIS e MSI rodavam calados. O resto (InstallShield, Clickteam,
//! Wise, Setup Factory e os sem nome) abria a janela normal e esperava alguém clicar em
//! "Avançar", e quem joga no controle não tem mouse. Mesmo os calados às vezes paravam numa
//! pergunta que o modo silencioso não cobre (um NSIS que ignora o `/S` numa caixa de
//! mensagem, um setup que pergunta se pode reiniciar).
//!
//! A SAÍDA, EM TRÊS PARTES:
//!
//! 1. **Uma área de trabalho só dele.** O Windows deixa criar áreas de trabalho que ninguém
//!    vê (`CreateDesktop`). O instalador nasce numa delas, e tudo o que ele abre nasce lá
//!    também: nada pisca na tela de quem está jogando.
//! 2. **Um piloto que lê as janelas e responde.** Cada janela é lida pelos controles
//!    (botões, caixas, campos, barra de progresso), e o piloto faz o que uma pessoa faria:
//!    aceita a licença, põe a pasta da Tungsten no campo do destino, desmarca "abrir o jogo"
//!    e "instalar a barra do navegador", aperta Instalar, Avançar, Sim e Concluir. Nunca
//!    aperta Cancelar, Voltar, Desinstalar, nem "reiniciar agora"; o Procurar, só uma vez, na
//!    página que mostra a pasta sem campo para escrever (a do InstallShield). As palavras vêm
//!    em português, inglês, espanhol, russo (os repacks) e mais alguns idiomas; para o que
//!    não reconhece, sobra o botão padrão da janela, como o Enter de uma pessoa.
//! 3. **Um "job" do Windows em volta de tudo.** Instalador que abre outro e sai (o
//!    InstallShield extrai um segundo setup e morre) não engana mais: a instalação só acaba
//!    quando o último processo dela acaba. A soma do que eles leram dá o andamento quando o
//!    instalador não mostra barra.
//!
//! O QUE ELE NÃO RESPONDE: número de série e senha. Aí ele desiste com o texto da janela, e
//! a Tungsten diz o que o instalador pediu.
//!
//! O DIÁRIO: cada janela vista e cada passo dado vão para `%LOCALAPPDATA%\Vitrine\piloto.log`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, HANDLE, HWND, LPARAM, RECT, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::*;

/* ------------------------------------------------------------------ */
/* O que o piloto enxerga numa janela                                 */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tipo {
    Botao,
    Caixa,
    Radio,
    /// Campo de texto editável (uma linha).
    Campo,
    Texto,
    /// Caixa de texto de várias linhas ou só de leitura: o contrato, o leia-me, o resumo.
    /// Nunca é pergunta, e não decide nada.
    Memo,
    Progresso,
    Lista,
    Outro,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Controle {
    pub tipo: Tipo,
    pub texto: String,
    pub marcado: Option<bool>,
    pub ativo: bool,
    /// O botão padrão da janela (`BS_DEFPUSHBUTTON`): o que o Enter apertaria.
    pub padrao: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Tela {
    pub titulo: String,
    pub controles: Vec<Controle>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Acao {
    Apertar(usize),
    Marcar(usize, bool),
    Escrever(usize, String),
    /// Janela sem controles do Windows (desenhada pelo próprio instalador): o Enter.
    Enter,
    /// Não há resposta certa (número de série, senha): desiste, com o motivo.
    Desistir(String),
}

/// O que o piloto lembra de uma janela entre uma olhada e outra.
#[derive(Clone, Debug, Default)]
pub struct Memoria {
    /// Há quanto tempo a janela está igual, sem nada que o piloto tenha feito.
    pub parada: Duration,
    /// Botões apertados nesta mesma tela sem que ela mudasse.
    pub apertos: u32,
    /// Enter mandados nesta mesma tela.
    pub enters: u32,
    /// Controles em que o piloto já desistiu de mexer (não obedeceram).
    pub teimosos: Vec<usize>,
    /// Quantas vezes o piloto já mexeu em cada caixa ou campo desta tela.
    pub tentados: HashMap<usize, u32>,
    /// O "Procurar" da página da pasta já foi apertado nesta instalação (uma vez só: a
    /// página que só mostra o caminho volta da escolha com outro texto, e não pode virar
    /// um vaivém).
    pub pasta_pedida: bool,
}

/* ------------------------------------------------------------------ */
/* As palavras                                                        */
/* ------------------------------------------------------------------ */

/// Botões que o piloto nunca aperta.
const NUNCA: &[&str] = &[
    "cancel", "cancelar", "отмена", "отменить", "abbrechen", "annuler", "annulla", "anuluj", "取消", "キャンセル",
    "back", "voltar", "anterior", "назад", "zuruck", "precedent", "atras", "indietro", "wstecz", "上一步", "戻る",
    "browse", "procurar", "alterar", "change", "обзор", "изменить", "durchsuchen", "andern", "parcourir", "modifier",
    "examinar", "cambiar", "sfoglia", "przegladaj", "zmien", "浏览", "参照",
    "no", "nao", "нет", "nein", "non", "nie", "否", "いいえ",
    "help", "ajuda", "справка", "помощь", "hilfe", "aide", "ayuda", "aiuto", "pomoc",
    "decline", "recusar", "rejeitar", "отклонить", "ablehnen", "refuser", "rechazar", "rifiuta", "odrzuc",
    "i do not", "i don t", "nao concordo", "nao aceito", "не принимаю", "не согласен",
    "uninstall", "desinstalar", "удалить", "deinstallieren", "desinstaller", "disinstalla", "odinstaluj",
    "remove", "remover", "repair", "reparar", "восстановить", "abort", "abortar", "прервать", "retry",
    "tentar novamente", "повторить", "details", "detalhes", "подробнее", "print", "imprimir", "печать", "drucken",
    "imprimer", "stampa", "drukuj", "readme", "read me", "leia me", "view", "visualizar", "exibir", "website",
    "web site", "visit", "visitar", "advanced", "avancado", "options", "opcoes", "настройки", "параметры",
    "erweitert", "optionen", "avance", "opciones", "avanzate", "opzioni", "zaawansowane", "disk space",
    "espaco em disco", "disk usage", "disk cost", "restart now", "reiniciar agora", "перезагрузить сейчас",
];
/// O "Procurar" (ou "Alterar") da página da pasta: abre a janela de escolher a pasta.
const PROCURAR: &[&str] = &[
    "browse", "procurar", "alterar", "change", "обзор", "изменить", "durchsuchen", "andern", "parcourir", "modifier",
    "examinar", "cambiar", "sfoglia", "przegladaj", "zmien", "浏览", "参照",
];
const INSTALAR: &[&str] = &[
    "install", "instalar", "установить", "installieren", "installer", "installa", "zainstaluj", "instaluj",
    "安装", "インストール",
];
const AVANCAR: &[&str] = &[
    "next", "avancar", "proximo", "seguinte", "continuar", "continue", "далее", "вперед", "продолжить", "weiter",
    "suivant", "continuer", "siguiente", "avanti", "continua", "dalej", "kontynuuj", "下一步", "继续", "次へ",
    "続行", "volgende", "tovabb", "ileri", "dalsi",
    // O tipo de instalação (o "Typical" do MSI, o "Completa" do InstallShield): o recomendado.
    "typical", "tipica", "recommended", "recomendado", "recomendada", "standard", "padrao", "express", "expressa",
    "complete", "completa", "completo", "полная", "обычная", "рекомендуемая",
];
/// Comparados inteiros: "Start" começa a instalar no Clickteam, mas "Start game" não.
const INICIAR: &[&str] = &[
    "start", "iniciar", "comecar", "начать", "старт", "starten", "demarrer", "commencer", "comenzar", "inizia",
    "avvia", "rozpocznij", "开始", "開始", "extract", "extrair", "descompactar", "unzip", "извлечь", "распаковать",
    "entpacken", "extraire", "extraer", "estrai", "wypakuj", "rozpakuj", "解压", "展開",
];
const ACEITAR_BOTAO: &[&str] = &[
    "i agree", "agree", "accept", "i accept", "aceito", "eu aceito", "concordo", "eu concordo", "aceitar",
    "принимаю", "я принимаю", "согласен", "я согласен", "acepto", "j accepte", "accepter", "ich stimme zu",
    "zustimmen", "akzeptieren", "annehmen", "accetto", "accetta", "akceptuje", "zgadzam sie", "我同意", "同意",
    "同意する",
];
const SIM: &[&str] = &[
    "yes", "sim", "ok", "okay", "да", "si", "oui", "ja", "tak", "是", "はい", "aceptar", "yes to all",
    "sim para todos", "да для всех", "overwrite", "sobrescrever", "substituir", "заменить", "ersetzen",
    "remplacer", "reemplazar", "sovrascrivi", "zastap",
];
const IGNORAR: &[&str] = &["ignore", "ignorar", "пропустить", "ignorieren", "ignorer", "ignora", "pomin", "skip", "pular", "忽略", "無視"];
const CONCLUIR: &[&str] = &[
    "finish", "concluir", "terminar", "finalizar", "done", "close", "fechar", "exit", "sair", "quit", "готово",
    "завершить", "закрыть", "выход", "fertig stellen", "fertigstellen", "fertig", "beenden", "schliessen",
    "terminer", "fermer", "quitter", "fine", "chiudi", "esci", "zakoncz", "zamknij", "wyjdz", "完成", "关闭",
    "退出", "完了", "閉じる", "終了",
];
/// A resposta para "reiniciar agora?" e "ver o leia-me?".
const NAO: &[&str] = &[
    "no", "nao", "нет", "nein", "non", "nie", "否", "いいえ", "later", "mais tarde", "depois", "позже", "spater",
    "plus tard", "mas tarde", "piu tardi", "pozniej", "稍后", "restart later", "reboot later", "reiniciar mais tarde",
    "reiniciar depois", "перезагрузить позже",
];
/// A caixa (ou o rádio) que aceita a licença.
const ACEITO: &[&str] = &[
    "i accept", "accept", "i agree", "agree", "aceito", "concordo", "aceitar", "принимаю", "согласен", "acepto",
    "accepte", "akzeptiere", "stimme", "accetto", "akceptuje", "zgadzam", "接受", "同意",
];
/// Palavras inteiras que negam ("I do NOT accept").
const NEGA: &[&str] = &[
    "not", "dont", "don", "nao", "не", "no", "nicht", "pas", "non", "nie", "decline", "recuso", "rejeito", "不接受",
    "不同意", "しない",
];
/// Caixas que saem desmarcadas: abrir o jogo, ler o leia-me, visitar o site, as ofertas
/// de navegador e barra de busca, e os redistribuíveis (a regra de sempre da casa: o
/// Windows já tem o que precisa, e nada roda no lugar deles).
const DESMARCAR: &[&str] = &[
    "launch", "run", "start", "play", "open", "view", "show", "visit", "readme", "read me", "website", "web site",
    "executar", "iniciar", "abrir", "jogar", "ver", "visualizar", "mostrar", "exibir", "visitar", "leia",
    "запуст", "открыть", "показать", "посетить", "прочитать", "просмотреть", "starten", "ausfuhren", "offnen",
    "anzeigen", "besuchen", "lancer", "executer", "ouvrir", "afficher", "visiter", "ejecutar", "avvia", "esegui",
    "apri", "mostra", "visita", "uruchom", "otworz", "pokaz", "odwiedz", "运行", "启动", "打开", "查看", "起動",
    "実行", "開く", "表示", "toolbar", "homepage", "home page", "start page", "pagina inicial",
    "barra de ferramentas", "search", "pesquisa", "busca", "поиск", "стартов", "домашн", "яндекс", "yandex",
    "browser", "navegador", "браузер", "opera", "avast", "avg", "mcafee", "norton", "bing", "mail ru", "амиго",
    "amigo", "directx", "visual c", "vcredist", "redist", "physx", "openal", "net framework", "dotnet", "xna",
    "verify", "verificar", "провер", "check files",
];
/// Caixas que ficam como vieram, mesmo casando com as de cima: atalhos e a licença.
const MANTER: &[&str] = &[
    "shortcut", "atalho", "icon", "icone", "ярлык", "значок", "verknupfung", "raccourci", "acceso directo", "icono",
    "collegamento", "icona", "skrot", "ikona", "快捷方式", "图标", "ショートカット", "アイコン", "menu", "меню",
    "accept", "aceito", "agree", "concordo", "принимаю", "license", "licenca", "лиценз",
];
const REINICIAR: &[&str] = &[
    "restart", "reboot", "reiniciar", "reinicializar", "перезагру", "перезапуст", "neustart", "neu starten",
    "redemarr", "riavvi", "uruchom ponownie", "ponowne", "重启", "重新启动", "再起動",
];
const LEIA_ME: &[&str] = &[
    "readme", "read me", "leia me", "website", "web site", "view the", "visualizar", "visitar", "посетить",
    "прочитать", "сайт", "liesmich", "webseite", "lisezmoi", "site web", "leeme", "sitio web", "leggimi",
    "przeczytaj",
];
const PASTA: &[&str] = &[
    "folder", "directory", "location", "path", "pasta", "diretorio", "destino", "local", "caminho", "папк",
    "каталог", "путь", "ordner", "verzeichnis", "zielort", "dossier", "repertoire", "emplacement", "carpeta",
    "directorio", "ubicacion", "cartella", "percorso", "katalog", "文件夹", "目录", "フォルダ",
];
const SERIAL: &[&str] = &[
    "serial", "product key", "cd key", "cdkey", "license key", "registration code", "activation code",
    "numero de serie", "chave do produto", "chave de", "codigo de ativacao", "серийн", "ключ", "код активац",
    "seriennummer", "produktschlussel", "cle de produit", "clave", "numero di serie", "codice", "numer seryjny",
    "klucz", "序列号", "シリアル",
];
/// Campos de nome (o "Customer Information" do InstallShield): vazios, recebem um nome.
const NOME: &[&str] = &[
    "name", "nome", "user", "usuario", "имя", "пользовател", "benutzer", "nombre", "utente", "nazwa", "uzytkownik",
    "organization", "organizacao", "organisation", "company", "empresa", "организац", "firma", "societe", "用户",
];
/// Ofertas embutidas (barra de busca, navegador, antivírus): a resposta é não. Palavras
/// inteiras: "opera" não pode casar com "operating system".
const OFERTA: &[&str] = &[
    "toolbar", "barra de ferramentas", "homepage", "home page", "start page", "pagina inicial", "search engine",
    "mecanismo de busca", "яндекс", "yandex", "браузер", "браузера", "browser", "navegador", "avast", "avg", "mcafee",
    "norton", "opera", "mail ru", "амиго", "amigo", "sponsored", "patrocinado", "offer", "offers", "oferta", "ofertas",
    "предложение", "предложения",
];
/// Os botões e as opções que recusam uma oferta. Procurados direto: "decline" e "recusar" estão
/// no NUNCA, que vale para o resto da janela.
const RECUSA: &[&str] = &[
    "decline", "recusar", "rejeitar", "skip", "pular", "no thanks", "nao obrigado", "отказаться", "пропустить",
    "ablehnen", "refuser", "rechazar", "rifiuta", "odrzuc",
];
/// O "aceito" que é da licença, e não da oferta: numa tela de oferta, só este é marcado.
const LICENCA: &[&str] = &[
    "license", "licence", "licenca", "agreement", "contrato", "acordo", "terms", "termos", "eula", "лиценз",
    "lizenz", "licencia", "licenza", "licencj", "соглашени",
];
const SENHA: &[&str] = &["password", "senha", "пароль", "kennwort", "passwort", "mot de passe", "contrasena", "haslo", "密码", "パスワード"];

/* ------------------------------------------------------------------ */
/* Ler texto                                                          */
/* ------------------------------------------------------------------ */

fn sem_acento(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ą' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'ę' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' | 'ć' => 'c',
        'ñ' | 'ń' => 'n',
        'ś' | 'ß' => 's',
        'ł' => 'l',
        'ź' | 'ż' => 'z',
        'ё' => 'е',
        _ => c,
    }
}

/// Minúsculas, sem acento, sem o `&` dos atalhos de teclado e sem pontuação: "&Next >"
/// vira "next", "Я принимаю условия" vira "я принимаю условия".
pub fn normalizar(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut espaco = true;
    for c in s.chars() {
        if c == '&' {
            continue;
        }
        for c in c.to_lowercase() {
            let c = sem_acento(c);
            if c.is_alphanumeric() {
                out.push(c);
                espaco = false;
            } else if !espaco {
                out.push(' ');
                espaco = true;
            }
        }
    }
    out.truncate(out.trim_end().len());
    out
}

fn cjk(p: &str) -> bool {
    p.chars().any(|c| c as u32 >= 0x2E80)
}

/// Alguma palavra (ou começo de palavra) da lista aparece no texto já normalizado.
fn comeca_palavra(texto: &str, lista: &[&str]) -> bool {
    let t = format!(" {texto}");
    lista.iter().any(|p| if cjk(p) { texto.contains(p) } else { t.contains(&format!(" {p}")) })
}

/// Alguma palavra inteira da lista aparece no texto já normalizado.
fn palavra(texto: &str, lista: &[&str]) -> bool {
    let t = format!(" {texto} ");
    lista.iter().any(|p| if cjk(p) { texto.contains(p) } else { t.contains(&format!(" {p} ")) })
}

/// O texto de um botão É um da lista: igual, ou começando com ele ("next" em "next page").
fn botao_e(texto: &str, lista: &[&str]) -> bool {
    lista.iter().any(|p| texto == *p || (!cjk(p) && texto.starts_with(&format!("{p} "))) || (cjk(p) && texto.starts_with(p)))
}

fn parece_caminho(s: &str) -> bool {
    let b = s.trim().as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/* ------------------------------------------------------------------ */
/* Decidir                                                            */
/* ------------------------------------------------------------------ */

/// A desistência que não é falha: a janela só quer confirmar um reinício (um aviso com
/// OK e nada mais). Apertar seria reiniciar o computador de quem está jogando; quem
/// recebe isto encerra o instalador, que a essa altura já copiou tudo.
pub const PEDE_REINICIO: &str = "o instalador terminou e quer reiniciar o computador";
/// O nome que vai nos campos de nome vazios.
const NOME_PADRAO: &str = "Tungsten";
/// Texto maior que isto é contrato ou leia-me, não pergunta: não decide nada.
const TEXTO_CURTO: usize = 400;

/// O próximo passo numa janela, ou `None` para esperar. Puro: tudo o que precisa vem nos
/// argumentos, e os testes montam as janelas à mão.
pub fn decidir(tela: &Tela, destino: Option<&str>, mem: &Memoria) -> Option<Acao> {
    let n: Vec<String> = tela.controles.iter().map(|c| normalizar(&c.texto)).collect();
    let usavel = |i: usize| tela.controles[i].ativo && !mem.teimosos.contains(&i);
    // O contrato (um campo longo, só de leitura) fala em "restart", "password" e "serial"
    // sem perguntar nada: só os textos curtos contam.
    let textos: String = std::iter::once(normalizar(&tela.titulo))
        .chain(
            tela.controles
                .iter()
                .zip(&n)
                .filter(|(c, _)| matches!(c.tipo, Tipo::Texto | Tipo::Outro) && c.texto.chars().count() <= TEXTO_CURTO)
                .map(|(_, t)| t.clone()),
        )
        .collect::<Vec<_>>()
        .join(" ");
    let botoes: Vec<usize> = (0..n.len()).filter(|&i| tela.controles[i].tipo == Tipo::Botao && usavel(i)).collect();
    let achar = |lista: &[&str]| botoes.iter().copied().find(|&i| !botao_e(&n[i], NUNCA) && botao_e(&n[i], lista));
    let achar_nao = || botoes.iter().copied().find(|&i| botao_e(&n[i], NAO));
    let avancar = achar(INSTALAR).or_else(|| achar(AVANCAR));

    // Número de série e senha: não há o que pôr. Desiste quando não dá para seguir sem eles.
    let campo_vazio = tela.controles.iter().enumerate().any(|(i, c)| c.tipo == Tipo::Campo && c.ativo && n[i].is_empty());
    if campo_vazio && (avancar.is_none() || mem.apertos >= 2) {
        if comeca_palavra(&textos, SENHA) {
            return Some(Acao::Desistir(format!("o instalador pede uma senha: «{}»", resumo(tela))));
        }
        if comeca_palavra(&textos, SERIAL) {
            return Some(Acao::Desistir(format!("o instalador pede um número de série: «{}»", resumo(tela))));
        }
    }

    // "Reiniciar agora?": não. Rádio "não, depois" marcado; senão, o botão Não.
    if comeca_palavra(&textos, REINICIAR) || tela.controles.iter().zip(&n).any(|(c, t)| c.tipo == Tipo::Radio && comeca_palavra(t, REINICIAR)) {
        let radio_nao = (0..n.len()).find(|&i| {
            tela.controles[i].tipo == Tipo::Radio && usavel(i) && comeca_palavra(&n[i], REINICIAR) && (palavra(&n[i], NAO) || palavra(&n[i], &["later", "depois", "mais tarde", "позже"]))
        });
        if let Some(i) = radio_nao {
            if tela.controles[i].marcado == Some(false) {
                return Some(Acao::Marcar(i, true));
            }
        } else if let Some(i) = achar_nao() {
            return Some(Acao::Apertar(i));
        } else if avancar.is_none()
            && botoes.iter().any(|&i| botao_e(&n[i], SIM) || botao_e(&n[i], CONCLUIR) || comeca_palavra(&n[i], REINICIAR))
            && botoes.iter().all(|&i| botao_e(&n[i], SIM) || botao_e(&n[i], CONCLUIR) || botao_e(&n[i], NUNCA) || comeca_palavra(&n[i], REINICIAR))
        {
            // Só "OK" (ou "Reiniciar agora"): confirmar é reiniciar. Não aperta.
            return Some(Acao::Desistir(PEDE_REINICIO.into()));
        }
    }
    // "Instalar também a barra do navegador?": não. O botão que recusa, ou a opção que recusa.
    // Sem nenhum dos dois, a oferta nunca é aceita: nem o "Aceito" nem o "Sim" abaixo.
    let oferta = palavra(&textos, OFERTA);
    if oferta {
        if let Some(i) = achar_nao().or_else(|| botoes.iter().copied().find(|&i| botao_e(&n[i], RECUSA))) {
            return Some(Acao::Apertar(i));
        }
        let recusa = (0..n.len()).find(|&i| {
            tela.controles[i].tipo == Tipo::Radio && usavel(i) && (comeca_palavra(&n[i], RECUSA) || palavra(&n[i], NEGA))
                && !comeca_palavra(&n[i], LICENCA)
        });
        if let Some(i) = recusa.filter(|&i| tela.controles[i].marcado == Some(false)) {
            return Some(Acao::Marcar(i, true));
        }
    }
    let aceitar_aqui = |i: usize| !oferta || comeca_palavra(&n[i], LICENCA);
    // "Ver o leia-me? Visitar o site?": não.
    if botoes.iter().any(|&i| botao_e(&n[i], &["yes", "sim", "да", "si", "oui", "ja", "tak"])) && comeca_palavra(&textos, LEIA_ME) {
        if let Some(i) = achar_nao() {
            return Some(Acao::Apertar(i));
        }
    }

    // A licença: o "aceito" marcado, o "não aceito" desmarcado.
    for i in 0..n.len() {
        let c = &tela.controles[i];
        if matches!(c.tipo, Tipo::Radio | Tipo::Caixa) && usavel(i) && comeca_palavra(&n[i], ACEITO) && !palavra(&n[i], NEGA) && c.marcado == Some(false) && aceitar_aqui(i) {
            return Some(Acao::Marcar(i, true));
        }
    }
    for i in 0..n.len() {
        let c = &tela.controles[i];
        if c.tipo == Tipo::Caixa && usavel(i) && comeca_palavra(&n[i], ACEITO) && palavra(&n[i], NEGA) && c.marcado == Some(true) {
            return Some(Acao::Marcar(i, false));
        }
    }
    // Nome de usuário em branco: um nome qualquer. Número de série e senha já saíram acima.
    if comeca_palavra(&textos, NOME) && !comeca_palavra(&textos, SERIAL) && !comeca_palavra(&textos, SENHA) {
        if let Some(i) = (0..n.len()).find(|&i| tela.controles[i].tipo == Tipo::Campo && usavel(i) && n[i].is_empty()) {
            return Some(Acao::Escrever(i, NOME_PADRAO.into()));
        }
    }
    // Abrir o jogo, o leia-me, as ofertas: desmarcados.
    for i in 0..n.len() {
        let c = &tela.controles[i];
        if c.tipo == Tipo::Caixa && usavel(i) && c.marcado == Some(true) && comeca_palavra(&n[i], DESMARCAR) && !comeca_palavra(&n[i], MANTER) {
            return Some(Acao::Marcar(i, false));
        }
    }
    // A pasta: a da Tungsten no campo que mostra um caminho.
    if let Some(destino) = destino {
        let procurar = botoes.iter().copied().find(|&i| botao_e(&n[i], PROCURAR));
        if procurar.is_some() || comeca_palavra(&textos, PASTA) {
            let campo = (0..n.len()).find(|&i| tela.controles[i].tipo == Tipo::Campo && usavel(i) && parece_caminho(&tela.controles[i].texto));
            if let Some(i) = campo {
                if !tela.controles[i].texto.trim().eq_ignore_ascii_case(destino) {
                    return Some(Acao::Escrever(i, destino.to_string()));
                }
            } else if let Some(b) = procurar.filter(|_| !mem.pasta_pedida) {
                // Sem campo, o caminho só aparece escrito (o InstallShield: "Setup will
                // install ... in the following folder"): o Procurar, uma vez, e a janela de
                // escolher a pasta que ele abre tem o campo.
                let outra = tela.controles.iter().any(|c| c.tipo == Tipo::Texto && parece_caminho(&c.texto) && !c.texto.trim().eq_ignore_ascii_case(destino));
                if outra {
                    return Some(Acao::Apertar(b));
                }
            }
        }
    }

    // Os botões, na ordem de quem segue em frente. Apertado sem a tela mudar, espera um
    // pouco antes de apertar de novo (a página seguinte pode estar carregando).
    if mem.apertos > 0 && mem.parada < Duration::from_millis(2500) {
        return None;
    }
    // Numa oferta, "Aceitar" e "Sim" são aceitar a oferta.
    let sim_da_oferta = |i: usize| oferta && (botao_e(&n[i], ACEITAR_BOTAO) || botao_e(&n[i], SIM)) && !comeca_palavra(&n[i], LICENCA);
    if mem.apertos < 4 {
        for lista in [INSTALAR, AVANCAR, ACEITAR_BOTAO, SIM, IGNORAR, CONCLUIR] {
            if let Some(i) = achar(lista).filter(|&i| !sim_da_oferta(i)) {
                return Some(Acao::Apertar(i));
            }
        }
        if let Some(i) = botoes.iter().copied().find(|&i| !botao_e(&n[i], NUNCA) && INICIAR.contains(&n[i].as_str())) {
            return Some(Acao::Apertar(i));
        }
    }
    // Nenhum conhecido: depois de uns segundos parada, o botão padrão da janela, ou o único
    // que não é proibido (um instalador num idioma que o piloto não lê).
    if mem.parada >= Duration::from_secs(6) && mem.apertos < 3 {
        let livres: Vec<usize> = botoes.iter().copied().filter(|&i| !botao_e(&n[i], NUNCA) && !n[i].is_empty() && !sim_da_oferta(i)).collect();
        if let Some(&i) = livres.iter().find(|&&i| tela.controles[i].padrao).or(if livres.len() == 1 { livres.first() } else { None }) {
            return Some(Acao::Apertar(i));
        }
    }
    // Sem controle nenhum do Windows: a janela se desenha sozinha. O Enter. Nunca numa
    // barra (está instalando, não perguntando: o Enter ali seria o Cancelar escondido)
    // nem numa janela sem título (as de trabalho do Windows Installer, do Delphi).
    let tem_controles = tela.controles.iter().any(|c| matches!(c.tipo, Tipo::Botao | Tipo::Caixa | Tipo::Radio | Tipo::Campo));
    if !tem_controles && !trabalhando(tela) && !tela.titulo.trim().is_empty() && mem.parada >= Duration::from_secs(10) && mem.enters < 2 {
        return Some(Acao::Enter);
    }
    None
}

/// Uma barra de progresso na janela: o instalador está trabalhando.
fn trabalhando(tela: &Tela) -> bool {
    tela.controles.iter().any(|c| c.tipo == Tipo::Progresso)
}

/// Uma pergunta aberta: numa janela sem barra, um botão que responde alguma coisa (a caixa
/// de mensagem por cima da janela de progresso). Só o Cancelar não pergunta nada: é a
/// "Preparando para instalar..." do Windows Installer, que fica aberta atrás.
fn perguntando(tela: &Tela) -> bool {
    !trabalhando(tela)
        && tela.controles.iter().any(|c| {
            let n = normalizar(&c.texto);
            c.tipo == Tipo::Botao && c.ativo && !n.is_empty() && !botao_e(&n, NUNCA)
        })
}

/// O título e os primeiros textos da janela, para o diário e para a mensagem de desistência.
pub fn resumo(tela: &Tela) -> String {
    let mut partes = vec![tela.titulo.trim().to_string()];
    partes.extend(
        tela.controles
            .iter()
            .filter(|c| c.tipo == Tipo::Texto && !c.texto.trim().is_empty())
            .map(|c| c.texto.split_whitespace().collect::<Vec<_>>().join(" "))
            .take(2),
    );
    let mut s = partes.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" — ");
    if s.chars().count() > 160 {
        s = s.chars().take(157).collect::<String>() + "...";
    }
    s
}

/* ------------------------------------------------------------------ */
/* O diário                                                           */
/* ------------------------------------------------------------------ */

const DIARIO_MAX: u64 = 512 * 1024;

pub fn anotar(linha: &str) {
    let Some(raiz) = std::env::var_os("LOCALAPPDATA") else { return };
    let pasta = PathBuf::from(raiz).join("Vitrine");
    let _ = std::fs::create_dir_all(&pasta);
    let arquivo = pasta.join("piloto.log");
    if std::fs::metadata(&arquivo).map(|m| m.len() > DIARIO_MAX).unwrap_or(false) {
        // A metade mais nova fica.
        if let Ok(tudo) = std::fs::read(&arquivo) {
            let corte = tudo.len() / 2;
            let corte = tudo[corte..].iter().position(|b| *b == b'\n').map(|p| corte + p + 1).unwrap_or(corte);
            let _ = std::fs::write(&arquivo, &tudo[corte..]);
        }
    }
    let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&arquivo) {
        let _ = std::io::Write::write_all(&mut f, format!("{agora} {linha}\n").as_bytes());
    }
}

/* ------------------------------------------------------------------ */
/* Rodar                                                              */
/* ------------------------------------------------------------------ */

/// O que o instalador recebe e como ele roda.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    /// Com os argumentos calados da família. Se a Tungsten fechar no meio, ele continua.
    Calado,
    /// Sem argumento nenhum: o assistente inteiro, respondido pelo piloto. Se a Tungsten
    /// fechar no meio, ele morre junto (ninguém mais responderia, e ele ficaria parado
    /// para sempre numa tela que ninguém vê).
    Assistente,
    /// O instalador de um runtime que o jogo pede (ver `runtimes`), calado como o `Calado`.
    /// É o único caso em que um redistribuível roda: o piloto não o fecha.
    Runtime,
}

/// O que o piloto e a espera dividem.
#[derive(Default)]
pub struct Estado {
    parar: AtomicBool,
    /// Passos dados (cliques, caixas, campos).
    pub passos: AtomicU32,
    /// A barra de progresso do próprio instalador, em milésimos; `u32::MAX` sem barra.
    pub barra: AtomicU32,
    /// Por que o piloto desistiu.
    pub desistiu: Mutex<Option<String>>,
    /// O que o instalador está mostrando agora (para a tela de Downloads).
    pub vendo: Mutex<String>,
    /// Quanto os processos da instalação já leram do disco.
    pub lido: AtomicU64,
    /// Uma barra de progresso apareceu em algum momento.
    pub viu_barra: AtomicBool,
    /// O instalador já fez uma pergunta (abriu o assistente, ou uma caixa de mensagem)
    /// sem barra nenhuma na tela.
    pub perguntou: AtomicBool,
}

/// Uma instalação rodando.
pub struct Execucao {
    processo: HANDLE,
    pid: u32,
    job: Option<HANDLE>,
    mesa: Option<HDESK>,
    piloto: Option<std::thread::JoinHandle<()>>,
    pub estado: Arc<Estado>,
    codigo: Option<u32>,
    sobra_desde: Option<Instant>,
    /// Quem ficou trabalhando depois que o primeiro processo saiu já foi para o diário.
    contou_sobra: bool,
    /// Quando falhou ao criar a área invisível e caiu no `ShellExecute` normal (sem piloto).
    pub na_tela: bool,
}

// O identificador do processo, do job e da área de trabalho valem em qualquer thread.
unsafe impl Send for Execucao {}

fn largo(s: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// A linha de comando: o programa entre aspas e os argumentos como vieram.
fn linha_de_comando(programa: &Path, args: &str) -> Vec<u16> {
    let mut s = format!("\"{}\"", programa.display());
    if !args.is_empty() {
        s.push(' ');
        s.push_str(args);
    }
    largo(std::ffi::OsStr::new(&s))
}

static CONTADOR: AtomicU32 = AtomicU32::new(0);

/// O que dizer quando o Windows não abre um programa, pelo código do erro.
pub fn motivo_do_windows(codigo: u32) -> String {
    match codigo {
        // ERROR_BAD_EXE_FORMAT, ERROR_EXE_MACHINE_TYPE_MISMATCH, ERROR_INVALID_EXE_SIGNATURE,
        // ERROR_EXE_MARKED_INVALID.
        193 | 216 | 191 | 192 => "o Windows não roda este tipo de programa (um instalador de 16 bits, de DOS ou de outra arquitetura)".into(),
        // ERROR_VIRUS_INFECTED, ERROR_VIRUS_DELETED.
        225 | 226 => "o antivírus do Windows bloqueou o instalador (disse que é uma ameaça)".into(),
        // ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION (o Controle Inteligente de Aplicativos),
        // ERROR_ACCESS_DISABLED_BY_POLICY.
        4551 | 1260 => "uma política do Windows bloqueou o instalador (o Controle Inteligente de Aplicativos ou uma regra de software)".into(),
        5 => "o Windows negou acesso ao instalador".into(),
        2 | 3 => "o instalador não está mais na pasta".into(),
        32 => "o instalador está aberto por outro programa".into(),
        _ => format!("o Windows não abriu o instalador (erro {codigo})"),
    }
}

/// Abre o instalador numa área de trabalho invisível, dentro de um job, com o piloto.
/// O programa que só abre com administrador, numa Tungsten sem ele, vai pelo
/// `ShellExecute` de sempre, na tela, sem piloto: o Windows mostra o aviso do UAC. Os outros
/// erros voltam com o motivo, e nada aparece na tela (o shell mostraria uma janela de erro).
pub fn abrir(programa: &Path, args: &str, pasta: &Path, modo: Modo, destino: Option<&Path>) -> Result<Execucao, String> {
    tirar_marca_da_internet(programa);
    let nome_mesa = format!("TungstenInstalador-{}-{}", std::process::id(), CONTADOR.fetch_add(1, Ordering::Relaxed));
    let mut mesa_w = largo(std::ffi::OsStr::new(&nome_mesa));
    unsafe {
        let mesa = CreateDesktopW(PCWSTR(mesa_w.as_ptr()), PCWSTR::null(), None, DESKTOP_CONTROL_FLAGS(0), windows::Win32::Foundation::GENERIC_ALL.0, None).ok();
        let job = CreateJobObjectW(None, PCWSTR::null()).ok();
        if let Some(job) = job {
            let mut limite = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limite.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION
                | if modo == Modo::Assistente { JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE } else { JOB_OBJECT_LIMIT(0) };
            let _ = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &limite as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
        }
        let mut estacao = largo(std::ffi::OsStr::new(&format!("WinSta0\\{nome_mesa}")));
        let si = STARTUPINFOW {
            cb: std::mem::size_of::<STARTUPINFOW>() as u32,
            lpDesktop: if mesa.is_some() { PWSTR(estacao.as_mut_ptr()) } else { PWSTR::null() },
            dwFlags: STARTF_USESHOWWINDOW,
            wShowWindow: SW_SHOWNORMAL.0 as u16,
            ..Default::default()
        };
        let mut pi = PROCESS_INFORMATION::default();
        let mut cmd = linha_de_comando(programa, args);
        let dir = largo(pasta.as_os_str());
        let criou = CreateProcessW(PCWSTR::null(), PWSTR(cmd.as_mut_ptr()), None, None, false, CREATE_SUSPENDED, None, PCWSTR(dir.as_ptr()), &si, &mut pi);
        let _ = &mut mesa_w;
        if let Err(e) = criou {
            if let Some(job) = job {
                let _ = CloseHandle(job);
            }
            if let Some(m) = mesa {
                let _ = CloseDesktop(m);
            }
            // O HRESULT de um erro do Win32 traz o código nos 16 bits de baixo.
            let codigo = e.code().0 as u32 & 0xFFFF;
            // ERROR_ELEVATION_REQUIRED: só o shell sabe pedir o administrador.
            if codigo == 740 {
                anotar(&format!("[{}] pede administrador ({e}); abrindo pelo shell, na tela", programa.display()));
                return pelo_shell(programa, args, pasta, true).ok_or_else(|| "o Windows não deixou o instalador rodar como administrador".into());
            }
            let motivo = motivo_do_windows(codigo);
            anotar(&format!("[{}] CreateProcess recusou ({e}): {motivo}", programa.display()));
            return Err(motivo);
        }
        // O job que não aceitou o processo é fechado aqui (antes ficava aberto para sempre).
        let job = match job {
            Some(j) if AssignProcessToJobObject(j, pi.hProcess).is_ok() => Some(j),
            Some(j) => {
                let _ = CloseHandle(j);
                None
            }
            None => None,
        };
        ResumeThread(pi.hThread);
        let _ = CloseHandle(pi.hThread);
        let estado = Arc::new(Estado { barra: AtomicU32::new(u32::MAX), ..Default::default() });
        let nome = programa.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        anotar(&format!("[{nome}] começou ({modo:?}) {args} {}", if mesa.is_some() { "na área invisível" } else { "na tela" }));
        let piloto = {
            let (estado, destino) = (estado.clone(), destino.map(|d| d.display().to_string()));
            let (mesa_raw, job_raw) = (mesa.map(|m| m.0 as usize), job.map(|j| j.0 as usize));
            std::thread::Builder::new()
                .name("vitrine-piloto".into())
                .spawn(move || pilotar(mesa_raw, job_raw, pi.dwProcessId, estado, destino, nome, modo))
                .ok()
        };
        Ok(Execucao { processo: pi.hProcess, pid: pi.dwProcessId, job, mesa, piloto, estado, codigo: None, sobra_desde: None, contou_sobra: false, na_tela: false })
    }
}

/// O caminho antigo: `ShellExecuteEx`, que sabe pedir elevação. `com_aviso`: o Windows pode
/// mostrar as janelas dele (o UAC, um erro); sem, falha calado.
fn pelo_shell(programa: &Path, args: &str, pasta: &Path, com_aviso: bool) -> Option<Execucao> {
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    let arquivo = largo(programa.as_os_str());
    let parametros = largo(std::ffi::OsStr::new(args));
    let diretorio = largo(pasta.as_os_str());
    let verbo = largo(std::ffi::OsStr::new("open"));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | if com_aviso { Default::default() } else { SEE_MASK_FLAG_NO_UI },
        lpVerb: PCWSTR(verbo.as_ptr()),
        lpFile: PCWSTR(arquivo.as_ptr()),
        lpParameters: PCWSTR(parametros.as_ptr()),
        lpDirectory: PCWSTR(diretorio.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe {
        crate::foco_trava::liberar();
        ShellExecuteExW(&mut info).ok()?;
        if info.hProcess.is_invalid() {
            return None;
        }
        let pid = GetProcessId(info.hProcess);
        let estado = Arc::new(Estado { barra: AtomicU32::new(u32::MAX), ..Default::default() });
        let olhar = {
            let estado = estado.clone();
            std::thread::Builder::new().name("vitrine-olhar".into()).spawn(move || observar(pid, estado)).ok()
        };
        Some(Execucao {
            processo: info.hProcess,
            pid,
            job: None,
            mesa: None,
            piloto: olhar,
            estado,
            codigo: None,
            sobra_desde: None,
            contou_sobra: false,
            na_tela: true,
        })
    }
}

/* NA TELA, SÓ OLHANDO. Quem responde o instalador é a pessoa; a Tungsten lê a barra da janela
 * dele (e o título, o primeiro texto) para a aba Downloads mostrar a porcentagem, como nas
 * instalações caladas. Nada se aperta, nada se fecha, e nada vai para o diário: um número de
 * série digitado ali não sai da janela (os campos nem são lidos, só os rótulos). */
fn observar(raiz: u32, estado: Arc<Estado>) {
    let nasceu_raiz = nasceu(raiz);
    while !estado.parar.load(Ordering::Acquire) {
        std::thread::sleep(OLHAR);
        let pids = familia_de(raiz, nasceu_raiz);
        let mut topos: Vec<HWND> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(juntar), LPARAM(&mut topos as *mut _ as isize));
        }
        let mut barra: Option<f32> = None;
        let mut visto = String::new();
        for topo in topos {
            unsafe {
                let mut pid = 0u32;
                GetWindowThreadProcessId(topo, Some(&mut pid));
                let mut r = RECT::default();
                if !pids.contains(&pid)
                    || !IsWindowVisible(topo).as_bool()
                    || GetWindowRect(topo, &mut r).is_err()
                    || r.right <= r.left
                    || r.bottom <= r.top
                    || classe(topo) == "ConsoleWindowClass"
                {
                    continue;
                }
                let (tela, _, b) = ler(topo);
                if let Some(b) = b {
                    barra = Some(barra.map_or(b, |x: f32| x.max(b)));
                }
                // A de cima primeiro (a lista vem da frente para trás).
                if visto.is_empty() {
                    visto = resumo(&tela);
                }
            }
        }
        if let Some(b) = barra {
            estado.barra.store((b * 1000.0) as u32, Ordering::Relaxed);
            estado.viu_barra.store(true, Ordering::Relaxed);
        }
        if !visto.is_empty() {
            if let Ok(mut v) = estado.vendo.lock() {
                *v = visto;
            }
        }
    }
}

/// Quando o processo nasceu, em 100 ns desde 1601; `None` se ele já saiu.
fn nasceu(pid: u32) -> Option<u64> {
    use windows::Win32::Foundation::FILETIME;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut n, mut a, mut b, mut c) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let ok = GetProcessTimes(h, &mut n, &mut a, &mut b, &mut c).is_ok();
        let _ = CloseHandle(h);
        ok.then(|| (n.dwHighDateTime as u64) << 32 | n.dwLowDateTime as u64)
    }
}

/// O instalador e o que ele abriu (o `setup.tmp` do Inno é filho do `setup.exe`): na tela não
/// há job que os junte, então vale a árvore de quem é pai de quem.
fn familia_de(raiz: u32, nasceu_raiz: Option<u64>) -> Vec<u32> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut pais: Vec<(u32, u32)> = Vec::new();
    unsafe {
        let Ok(foto) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return vec![raiz] };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(foto, &mut e).is_ok();
        while ok {
            pais.push((e.th32ProcessID, e.th32ParentProcessID));
            ok = Process32NextW(foto, &mut e).is_ok();
        }
        let _ = CloseHandle(foto);
    }
    let mut quando: HashMap<u32, Option<u64>> = HashMap::new();
    quando.insert(raiz, nasceu_raiz);
    descendentes(raiz, &pais, |pid| *quando.entry(pid).or_insert_with(|| nasceu(pid)))
}

/// `raiz` e quem descende dela, pela lista (processo, pai). O número de um processo que saiu
/// volta a ser usado: o Explorer tem como pai o `userinit` que já saiu, e o instalador que
/// herdasse o número dele levaria junto tudo o que a pessoa abriu. Filho de verdade nasce
/// depois do pai.
fn descendentes(raiz: u32, pais: &[(u32, u32)], mut nasceu: impl FnMut(u32) -> Option<u64>) -> Vec<u32> {
    let mut todos = vec![raiz];
    let mut i = 0;
    while i < todos.len() {
        let pai = todos[i];
        let nasceu_pai = nasceu(pai);
        for &(filho, de) in pais {
            if de != pai || filho == pai || todos.contains(&filho) {
                continue;
            }
            if matches!((nasceu_pai, nasceu(filho)), (Some(p), Some(f)) if f >= p) {
                todos.push(filho);
            }
        }
        i += 1;
    }
    todos
}

/// Quanto um processo (pelo identificador dele) já leu do disco, em bytes.
pub fn lido_pelo_processo(processo: std::os::windows::io::RawHandle) -> u64 {
    let mut io = IO_COUNTERS::default();
    unsafe { GetProcessIoCounters(HANDLE(processo as *mut core::ffi::c_void), &mut io).map_or(0, |_| io.ReadTransferCount) }
}

/// Abre na tela de verdade, sem piloto: o último recurso, quando a pessoa pede.
pub fn abrir_na_tela(programa: &Path, args: &str, pasta: &Path) -> Option<Execucao> {
    tirar_marca_da_internet(programa);
    pelo_shell(programa, args, pasta, true)
}

/// O arquivo baixado da internet leva uma marca (`Zone.Identifier`) que faz o Windows
/// perguntar "deseja executar este arquivo?". Quem baixou foi a própria Tungsten.
pub fn tirar_marca_da_internet(arquivo: &Path) {
    let mut marca = arquivo.as_os_str().to_os_string();
    marca.push(":Zone.Identifier");
    let _ = std::fs::remove_file(PathBuf::from(marca));
}

impl Execucao {
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// O código de saída quando a instalação inteira acabou: o primeiro processo saiu e,
    /// do job, só sobrou o que não é instalador (o jogo que ele abriu no fim, um
    /// navegador), que sai junto depois de uns segundos.
    pub fn esperar(&mut self, ms: u32) -> Option<u32> {
        unsafe {
            if self.codigo.is_none() {
                if WaitForSingleObject(self.processo, ms) != WAIT_OBJECT_0 {
                    return None;
                }
                let mut c = 0u32;
                let _ = GetExitCodeProcess(self.processo, &mut c);
                self.codigo = Some(c);
                self.sobra_desde = Some(Instant::now());
            } else {
                std::thread::sleep(Duration::from_millis(ms as u64));
            }
            let Some(job) = self.job else { return self.codigo };
            let vivos = processos_do_job(job);
            if vivos.is_empty() {
                return self.codigo;
            }
            let instalando = vivos.iter().any(|&p| caminho_do_processo(p).is_some_and(|c| parece_instalador(&c)));
            if instalando {
                if !self.contou_sobra {
                    self.contou_sobra = true;
                    let nomes: Vec<String> = vivos
                        .iter()
                        .filter_map(|&p| caminho_do_processo(p))
                        .map(|c| c.file_name().unwrap_or_default().to_string_lossy().into_owned())
                        .collect();
                    anotar(&format!("o instalador saiu e deixou trabalhando: {}", nomes.join(", ")));
                }
                self.sobra_desde = Some(Instant::now());
                return None;
            }
            if self.sobra_desde.is_some_and(|t| t.elapsed() >= Duration::from_secs(8)) {
                for p in vivos {
                    if let Some(c) = caminho_do_processo(p) {
                        anotar(&format!("fechei o que o instalador deixou aberto: {}", c.display()));
                    }
                    encerrar(p);
                }
                return self.codigo;
            }
            None
        }
    }

    pub fn matar(&self) {
        unsafe {
            match self.job {
                Some(job) => {
                    let _ = TerminateJobObject(job, 1);
                }
                None => {
                    let _ = TerminateProcess(self.processo, 1);
                }
            }
        }
    }

    pub fn desistiu(&self) -> Option<String> {
        self.estado.desistiu.lock().ok().and_then(|g| g.clone())
    }

    /// A barra do próprio instalador, de 0 a 1, quando ele mostra uma.
    pub fn barra(&self) -> Option<f32> {
        let b = self.estado.barra.load(Ordering::Relaxed);
        (b != u32::MAX).then(|| b as f32 / 1000.0)
    }

    /// Quanto os processos da instalação já leram, em bytes.
    pub fn lido(&self) -> u64 {
        self.job.map(|j| unsafe { contas(j).1 }).unwrap_or(0)
    }

    /// O instalador abriu o assistente (ou uma pergunta) sem barra na tela.
    pub fn perguntou(&self) -> bool {
        self.estado.perguntou.load(Ordering::Relaxed)
    }

    /// Quanto os processos da instalação já gravaram, em bytes.
    pub fn gravado(&self) -> u64 {
        self.job.map(|j| unsafe { contas(j).2 }).unwrap_or(0)
    }

    /// A instalação aconteceu de fato: uma barra de progresso andou, ou os processos
    /// gravaram mais que um instalador gravaria só para se abrir.
    pub fn instalou_algo(&self) -> bool {
        self.estado.viu_barra.load(Ordering::Relaxed) || self.job.is_some_and(|j| unsafe { contas(j).2 } > (8 << 20))
    }
}

impl Drop for Execucao {
    fn drop(&mut self) {
        self.estado.parar.store(true, Ordering::Release);
        if let Some(p) = self.piloto.take() {
            let _ = p.join();
        }
        unsafe {
            if let Some(job) = self.job.take() {
                let _ = CloseHandle(job);
            }
            if let Some(m) = self.mesa.take() {
                let _ = CloseDesktop(m);
            }
            let _ = CloseHandle(self.processo);
        }
    }
}

/// Nome ou lugar de quem ainda está instalando: pasta temporária, ou nome de instalador
/// e dos descompactadores dos repacks.
fn parece_instalador(caminho: &Path) -> bool {
    let c = caminho.to_string_lossy().to_lowercase();
    let temp = std::env::temp_dir().to_string_lossy().to_lowercase();
    let nome = caminho.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    (!temp.is_empty() && c.starts_with(temp.trim_end_matches('\\')))
        || c.contains("\\temp\\")
        || ["setup", "install", "msiexec", "unins", "is-", "_is", "irsetup", "wextract", "update.exe", "unarc", "isdone",
            "7z", "unrar", "arc.exe", "srep", "precomp", "lolz", "xtool", "oo2", "dxsetup", "vcredist", "vc_redist",
            "ss_", ".tmp", "~"]
            .iter()
            .any(|p| nome.contains(p))
}

fn encerrar(pid: u32) {
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(h, 1);
            let _ = CloseHandle(h);
        }
    }
}

fn caminho_do_processo(pid: u32) -> Option<PathBuf> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(h);
        ok.then(|| PathBuf::from(String::from_utf16_lossy(&buf[..n as usize])))
    }
}

unsafe fn processos_do_job(job: HANDLE) -> Vec<u32> {
    // Cabeçalho (dois u32) e até 512 identificadores.
    let mut buf = vec![0usize; 2 + 512];
    let ok = QueryInformationJobObject(
        job,
        JobObjectBasicProcessIdList,
        buf.as_mut_ptr() as *mut core::ffi::c_void,
        (buf.len() * std::mem::size_of::<usize>()) as u32,
        None,
    )
    .is_ok();
    if !ok {
        return Vec::new();
    }
    let lista = &*(buf.as_ptr() as *const JOBOBJECT_BASIC_PROCESS_ID_LIST);
    let n = (lista.NumberOfProcessIdsInList as usize).min(512);
    let ids = std::slice::from_raw_parts(lista.ProcessIdList.as_ptr(), n);
    ids.iter().map(|&p| p as u32).filter(|&p| p != 0).collect()
}

/// (tempo de processador em 100 ns, bytes lidos, bytes escritos) de todo o job.
unsafe fn contas(job: HANDLE) -> (u64, u64, u64) {
    let mut info = JOBOBJECT_BASIC_AND_IO_ACCOUNTING_INFORMATION::default();
    let ok = QueryInformationJobObject(
        job,
        JobObjectBasicAndIoAccountingInformation,
        &mut info as *mut _ as *mut core::ffi::c_void,
        std::mem::size_of::<JOBOBJECT_BASIC_AND_IO_ACCOUNTING_INFORMATION>() as u32,
        None,
    )
    .is_ok();
    if !ok {
        return (0, 0, 0);
    }
    (
        (info.BasicInfo.TotalUserTime + info.BasicInfo.TotalKernelTime) as u64,
        info.IoInfo.ReadTransferCount,
        info.IoInfo.WriteTransferCount,
    )
}

/// O que os processos do Windows Installer (`msiexec.exe`) leram do disco desde
/// `comecar`. QUEM INSTALA UM MSI NÃO É O INSTALADOR: o serviço do Windows Installer
/// abre os próprios `msiexec`, fora do job, e são eles que leem o pacote. O serviço
/// pode já estar aberto (uma instalação de minutos atrás, ele fica um tempo): conta o
/// que cada processo leu a mais desde o começo, e não só os que nasceram depois.
pub struct LeituraDoWindowsInstaller {
    /// (pid, quando nasceu) → quanto já tinha lido no começo.
    antes: HashMap<(u32, u64), u64>,
}

impl LeituraDoWindowsInstaller {
    pub fn comecar() -> Self {
        Self { antes: processos_do_windows_installer().into_iter().map(|(pid, nasceu, lido)| ((pid, nasceu), lido)).collect() }
    }

    pub fn lido(&self) -> u64 {
        processos_do_windows_installer()
            .into_iter()
            .map(|(pid, nasceu, lido)| lido.saturating_sub(self.antes.get(&(pid, nasceu)).copied().unwrap_or(0)))
            .sum()
    }
}

/// Os `msiexec.exe` vivos: (pid, quando nasceu, quanto leu).
fn processos_do_windows_installer() -> Vec<(u32, u64, u64)> {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut achados = Vec::new();
    unsafe {
        let Ok(foto) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return achados };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(foto, &mut e).is_ok();
        while ok {
            let fim = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..fim]).eq_ignore_ascii_case("msiexec.exe") {
                if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, e.th32ProcessID) {
                    let (mut nasceu, mut a, mut b, mut c) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
                    let mut io = IO_COUNTERS::default();
                    if GetProcessTimes(h, &mut nasceu, &mut a, &mut b, &mut c).is_ok() && GetProcessIoCounters(h, &mut io).is_ok() {
                        let quando = (nasceu.dwHighDateTime as u64) << 32 | nasceu.dwLowDateTime as u64;
                        achados.push((e.th32ProcessID, quando, io.ReadTransferCount));
                    }
                    let _ = CloseHandle(h);
                }
            }
            ok = Process32NextW(foto, &mut e).is_ok();
        }
        let _ = CloseHandle(foto);
    }
    achados
}

/* ------------------------------------------------------------------ */
/* Ler as janelas                                                     */
/* ------------------------------------------------------------------ */

struct Ctl {
    hwnd: HWND,
    id: i32,
}

unsafe extern "system" fn juntar(h: HWND, l: LPARAM) -> BOOL {
    let v = &mut *(l.0 as *mut Vec<HWND>);
    v.push(h);
    BOOL(1)
}

unsafe fn enviar(h: HWND, msg: u32, w: usize, l: isize) -> Option<usize> {
    let mut r = 0usize;
    let ok = SendMessageTimeoutW(h, msg, WPARAM(w), LPARAM(l), SMTO_ABORTIFHUNG, 1000, Some(&mut r));
    (ok.0 != 0).then_some(r)
}

unsafe fn texto(h: HWND) -> String {
    let mut buf = vec![0u16; 2048];
    match enviar(h, WM_GETTEXT, buf.len(), buf.as_mut_ptr() as isize) {
        Some(n) => String::from_utf16_lossy(&buf[..n.min(buf.len())]),
        None => String::new(),
    }
}

unsafe fn classe(h: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = GetClassNameW(h, &mut buf);
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

const ES_MULTILINE: u32 = 0x4;
const ES_READONLY: u32 = 0x800;
const PBS_MARQUEE: u32 = 0x08;
const PBM_GETRANGE: u32 = 0x0400 + 7;
const PBM_GETPOS: u32 = 0x0400 + 8;

fn tipo_de(classe: &str, estilo: u32) -> Tipo {
    let c = classe.to_ascii_lowercase();
    if c.contains("progress") {
        return Tipo::Progresso;
    }
    if c.contains("list") || c.contains("combo") || c.contains("tree") {
        return Tipo::Lista;
    }
    if c.contains("button") || c.contains("check") || c.contains("radio") || (c.starts_with("thunder") && c.contains("command")) {
        return match estilo & 0xF {
            2 | 3 | 5 | 6 => Tipo::Caixa,
            4 | 9 => Tipo::Radio,
            7 => Tipo::Texto,
            _ => Tipo::Botao,
        };
    }
    if c.contains("edit") || c.contains("memo") {
        return if estilo & (ES_MULTILINE | ES_READONLY) != 0 { Tipo::Memo } else { Tipo::Campo };
    }
    if c.contains("static") || c.contains("label") || c.contains("text") {
        return Tipo::Texto;
    }
    Tipo::Outro
}

/// A janela lida, os controles na mesma ordem, e a barra de progresso (0..1) se houver.
unsafe fn ler(topo: HWND) -> (Tela, Vec<Ctl>, Option<f32>) {
    let mut filhos: Vec<HWND> = Vec::new();
    let _ = EnumChildWindows(topo, Some(juntar), LPARAM(&mut filhos as *mut _ as isize));
    let mut tela = Tela { titulo: texto(topo), controles: Vec::new() };
    let mut ctls = Vec::new();
    let mut barra: Option<f32> = None;
    for h in filhos {
        if !IsWindowVisible(h).as_bool() {
            continue;
        }
        let estilo = GetWindowLongW(h, GWL_STYLE) as u32;
        let tipo = tipo_de(&classe(h), estilo);
        if tipo == Tipo::Progresso {
            // Toda barra entra na tela (a que só corre de um lado para o outro também: é
            // trabalho, não pergunta); a porcentagem, só da que diz quanto falta.
            let mut quanto = String::new();
            if estilo & PBS_MARQUEE == 0 {
                let lo = enviar(h, PBM_GETRANGE, 1, 0).unwrap_or(0) as i32;
                let hi = enviar(h, PBM_GETRANGE, 0, 0).unwrap_or(0) as i32;
                let pos = enviar(h, PBM_GETPOS, 0, 0).unwrap_or(0) as i32;
                if hi > lo {
                    let f = ((pos - lo) as f32 / (hi - lo) as f32).clamp(0.0, 1.0);
                    barra = Some(barra.map_or(f, |b: f32| b.max(f)));
                    quanto = format!("{:.0}%", f * 100.0);
                }
            }
            tela.controles.push(Controle { tipo, texto: quanto, marcado: None, ativo: true, padrao: false });
            ctls.push(Ctl { hwnd: h, id: GetDlgCtrlID(h) });
            continue;
        }
        let txt = if tipo == Tipo::Lista { String::new() } else { texto(h) };
        let marcado = if matches!(tipo, Tipo::Caixa | Tipo::Radio) { enviar(h, BM_GETCHECK, 0, 0).map(|r| r == 1) } else { None };
        tela.controles.push(Controle {
            tipo,
            texto: txt,
            marcado,
            ativo: IsWindowEnabled(h).as_bool(),
            padrao: tipo == Tipo::Botao && estilo & 0xF == 1,
        });
        ctls.push(Ctl { hwnd: h, id: GetDlgCtrlID(h) });
    }
    (tela, ctls, barra)
}

fn assinatura(tela: &Tela) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    tela.hash(&mut h);
    h.finish()
}

/// A assinatura sem as barras de progresso: a mesma tela andando é a mesma tela no diário.
fn assinatura_sem_barra(tela: &Tela) -> u64 {
    let parada = Tela { titulo: tela.titulo.clone(), controles: tela.controles.iter().filter(|c| c.tipo != Tipo::Progresso).cloned().collect() };
    assinatura(&parada)
}

/* ------------------------------------------------------------------ */
/* Agir                                                               */
/* ------------------------------------------------------------------ */

/// Aperta um botão. O primeiro jeito é o aviso que o próprio botão mandaria à janela
/// (funciona com a janela inativa, que é sempre o caso numa área invisível); o segundo,
/// o clique simulado no botão.
unsafe fn apertar(c: &Ctl, jeito: u32) {
    if jeito % 2 == 0 {
        if let Ok(pai) = GetParent(c.hwnd) {
            let w = (c.id as u32 as usize & 0xFFFF) | ((BN_CLICKED as usize) << 16);
            let _ = PostMessageW(pai, WM_COMMAND, WPARAM(w), LPARAM(c.hwnd.0 as isize));
            return;
        }
    }
    let _ = PostMessageW(c.hwnd, BM_CLICK, WPARAM(0), LPARAM(0));
}

/// Marca ou desmarca. Primeiro o clique simulado (que a própria caixa vira); se ela não
/// obedecer, o estado posto à mão e o aviso à janela.
unsafe fn marcar(c: &Ctl, valor: bool, jeito: u32) {
    if jeito == 0 {
        let _ = enviar(c.hwnd, BM_CLICK, 0, 0);
        return;
    }
    let _ = enviar(c.hwnd, BM_SETCHECK, valor as usize, 0);
    if let Ok(pai) = GetParent(c.hwnd) {
        let w = (c.id as u32 as usize & 0xFFFF) | ((BN_CLICKED as usize) << 16);
        let _ = PostMessageW(pai, WM_COMMAND, WPARAM(w), LPARAM(c.hwnd.0 as isize));
    }
}

unsafe fn escrever(c: &Ctl, s: &str) {
    let w = largo(std::ffi::OsStr::new(s));
    let _ = enviar(c.hwnd, WM_SETTEXT, 0, w.as_ptr() as isize);
}

unsafe fn enter(topo: HWND) {
    let _ = PostMessageW(topo, WM_KEYDOWN, WPARAM(0x0D), LPARAM(0x001C_0001));
    let _ = PostMessageW(topo, WM_KEYUP, WPARAM(0x0D), LPARAM(0xC01C_0001u32 as i32 as isize));
}

/* ------------------------------------------------------------------ */
/* Console: o "pressione uma tecla" de um .bat no meio da instalação   */
/* ------------------------------------------------------------------ */

#[repr(C)]
struct EntradaConsole {
    tipo: u16,
    _folga: u16,
    descendo: i32,
    repeticoes: u16,
    tecla: u16,
    varredura: u16,
    caractere: u16,
    controle: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn AttachConsole(pid: u32) -> i32;
    fn FreeConsole() -> i32;
    fn WriteConsoleInputW(h: *mut core::ffi::c_void, buf: *const EntradaConsole, n: u32, escritos: *mut u32) -> i32;
    fn GetStdHandle(qual: u32) -> *mut core::ffi::c_void;
    fn SetStdHandle(qual: u32, h: *mut core::ffi::c_void) -> i32;
}

/// Manda um Enter para o console de um dos processos. Os identificadores padrão da
/// Tungsten são guardados e devolvidos: ela não tem console, e não deve ficar com um.
unsafe fn enter_no_console(pids: &[u32]) -> bool {
    use windows::Win32::Storage::FileSystem::*;
    const ENTRADA: u32 = -10i32 as u32;
    const SAIDA: u32 = -11i32 as u32;
    const ERRO: u32 = -12i32 as u32;
    let guardados = [GetStdHandle(ENTRADA), GetStdHandle(SAIDA), GetStdHandle(ERRO)];
    let mut feito = false;
    for &pid in pids {
        if AttachConsole(pid) == 0 {
            continue;
        }
        let nome = largo(std::ffi::OsStr::new("CONIN$"));
        if let Ok(h) = CreateFileW(
            PCWSTR(nome.as_ptr()),
            (windows::Win32::Foundation::GENERIC_READ | windows::Win32::Foundation::GENERIC_WRITE).0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        ) {
            let tecla = |descendo: i32| EntradaConsole { tipo: 1, _folga: 0, descendo, repeticoes: 1, tecla: 0x0D, varredura: 0x1C, caractere: 13, controle: 0 };
            let eventos = [tecla(1), tecla(0)];
            let mut n = 0u32;
            feito = WriteConsoleInputW(h.0, eventos.as_ptr(), 2, &mut n) != 0;
            let _ = CloseHandle(h);
        }
        FreeConsole();
        if feito {
            break;
        }
    }
    SetStdHandle(ENTRADA, guardados[0]);
    SetStdHandle(SAIDA, guardados[1]);
    SetStdHandle(ERRO, guardados[2]);
    feito
}

/* ------------------------------------------------------------------ */
/* O piloto                                                           */
/* ------------------------------------------------------------------ */

/// Redistribuíveis e o conferidor da FitGirl: o do instalador fecha (ver `instalador::extra`),
/// e depois o `runtimes` instala só o que o jogo pede e o Windows não tem.
fn e_redistribuivel(caminho: &Path) -> bool {
    caminho.file_name().is_some_and(|n| crate::instalador::e_redistribuivel(&n.to_string_lossy()))
}

const OLHAR: Duration = Duration::from_millis(400);
/// Sem nada mudando nem andando por este tempo, com uma janela na frente: desiste.
const PARADO_DEMAIS: Duration = Duration::from_secs(120);
/// Cliques, caixas e campos de uma instalação inteira: passou disto, está em círculos.
const PASSOS_DEMAIS: u32 = 400;
/// No assistente, sem nenhuma tela de instalador (botão, caixa, campo, barra, console)
/// nem passo dado por este tempo: o programa não é um instalador (um jogo que se chama
/// "setup"), e ficaria rodando escondido para sempre.
const NAO_E_INSTALADOR: Duration = Duration::from_secs(180);

fn pilotar(mesa: Option<usize>, job: Option<usize>, raiz: u32, estado: Arc<Estado>, destino: Option<String>, nome: String, modo: Modo) {
    unsafe {
        let mesa = mesa.map(|m| HDESK(m as *mut core::ffi::c_void));
        let job = job.map(|j| HANDLE(j as *mut core::ffi::c_void));
        // Mensagens só andam entre janelas da mesma área de trabalho: o piloto se muda para
        // a do instalador. Uma thread nova ainda não tem janela, então pode.
        if let Some(m) = mesa {
            if let Err(e) = SetThreadDesktop(m) {
                anotar(&format!("[{nome}] não entrei na área do instalador: {e}"));
            }
        }
        let mut memorias: HashMap<isize, (u64, Instant, Memoria)> = HashMap::new();
        let mut vida = Instant::now();
        let mut ultimas = (0u64, 0u64, 0u64);
        let mut console_enters = 0u32;
        let mut vistos: HashMap<u64, ()> = HashMap::new();
        let comeco = Instant::now();
        let mut viu_instalador = false;
        let mut pasta_pedida = false;
        while !estado.parar.load(Ordering::Acquire) {
            std::thread::sleep(OLHAR);
            let pids: Vec<u32> = match job {
                Some(j) => processos_do_job(j),
                None => vec![raiz],
            };
            // Sinal de vida: processador ou disco andando.
            if let Some(j) = job {
                let agora = contas(j);
                if agora.0 > ultimas.0 + 200_000 || agora.1 > ultimas.1 + (256 << 10) || agora.2 > ultimas.2 + (256 << 10) {
                    vida = Instant::now();
                }
                estado.lido.store(agora.1, Ordering::Relaxed);
                ultimas = agora;
            }
            // As janelas: as da área invisível inteira, ou (na tela) as dos processos do job.
            let mut topos: Vec<HWND> = Vec::new();
            match mesa {
                Some(m) => {
                    let _ = EnumDesktopWindows(m, Some(juntar), LPARAM(&mut topos as *mut _ as isize));
                }
                None => {
                    let _ = EnumWindows(Some(juntar), LPARAM(&mut topos as *mut _ as isize));
                    topos.retain(|&h| {
                        let mut pid = 0u32;
                        GetWindowThreadProcessId(h, Some(&mut pid));
                        pids.contains(&pid)
                    });
                }
            }
            // Visível e de tamanho zero é janela de serviço, que ninguém vê (a
            // "WixBurnMessageWindow" do Burn): fora do diário e do que a Tungsten mostra.
            topos.retain(|&h| {
                let mut r = RECT::default();
                IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() && r.right > r.left && r.bottom > r.top
            });
            let mut barra: Option<f32> = None;
            let mut agiu = false;
            let mut console = false;
            let mut presa: Option<String> = None;
            // Uma barra na frente e nenhuma pergunta aberta: está trabalhando, mesmo parado.
            // No MSI quem trabalha é o serviço do Windows Installer, fora do job, e uma ação
            // dele (os pré-requisitos do jogo) passa minutos sem mexer a barra; matar a
            // janela aí desfaria a instalação inteira.
            let mut trabalho = false;
            let mut pergunta = false;
            let mut viu_algo = false;
            let vivas: Vec<isize> = topos.iter().map(|h| h.0 as isize).collect();
            memorias.retain(|k, _| vivas.contains(k));
            for &topo in &topos {
                if classe(topo) == "ConsoleWindowClass" {
                    console = true;
                    continue;
                }
                // Janela desativada está atrás de uma caixa de mensagem: a caixa vem antes.
                if !IsWindowEnabled(topo).as_bool() {
                    continue;
                }
                let mut pid = 0u32;
                GetWindowThreadProcessId(topo, Some(&mut pid));
                if let Some(c) = caminho_do_processo(pid).filter(|c| modo != Modo::Runtime && e_redistribuivel(c)) {
                    anotar(&format!("[{nome}] fechei {} (redistribuível: o que faltar, o Tungsten instala depois)", c.display()));
                    encerrar(pid);
                    vida = Instant::now();
                    continue;
                }
                let (tela, ctls, b) = ler(topo);
                if let Some(b) = b {
                    barra = Some(barra.map_or(b, |x: f32| x.max(b)));
                }
                trabalho |= trabalhando(&tela);
                pergunta |= perguntando(&tela);
                viu_instalador |= b.is_some()
                    || tela.controles.iter().any(|c| matches!(c.tipo, Tipo::Botao | Tipo::Caixa | Tipo::Radio | Tipo::Campo | Tipo::Progresso));
                let sig = assinatura(&tela);
                let agora = Instant::now();
                let visto = resumo(&tela);
                if vistos.insert(assinatura_sem_barra(&tela), ()).is_none() && !visto.is_empty() {
                    let barra_aqui = match (trabalhando(&tela), b) {
                        (false, _) => String::new(),
                        (true, Some(f)) => format!(" [barra {:.0}%]", f * 100.0),
                        (true, None) => " [barra sem porcentagem]".into(),
                    };
                    anotar(&format!("[{nome}] tela: {visto}{barra_aqui}"));
                }
                let entrada = memorias.entry(topo.0 as isize).or_insert((sig, agora, Memoria::default()));
                if entrada.0 != sig {
                    *entrada = (sig, agora, Memoria::default());
                    vida = agora;
                }
                // O que se vê é a janela de cima (a lista vem na ordem da frente para trás):
                // a "Preparando" que ficou atrás não apaga o progresso. A janela sem título
                // nem texto (a "aplicação" oculta do Delphi) também não.
                if !visto.is_empty() && !viu_algo {
                    viu_algo = true;
                    if let Ok(mut v) = estado.vendo.lock() {
                        *v = visto;
                    }
                }
                if agiu {
                    continue;
                }
                entrada.2.parada = agora.duration_since(entrada.1);
                entrada.2.pasta_pedida = pasta_pedida;
                let destino_aqui = destino.as_deref();
                match decidir(&tela, destino_aqui, &entrada.2) {
                    Some(Acao::Apertar(i)) => {
                        let jeito = entrada.2.apertos;
                        apertar(&ctls[i], jeito);
                        anotar(&format!("[{nome}] apertei «{}»", tela.controles[i].texto.trim()));
                        pasta_pedida |= botao_e(&normalizar(&tela.controles[i].texto), PROCURAR);
                        entrada.2.apertos += 1;
                        entrada.1 = Instant::now();
                        agiu = true;
                    }
                    Some(Acao::Marcar(i, v)) => {
                        // Uma tentativa de cada jeito; a que não obedecer fica de lado.
                        // Conta por controle: com um contador só, a segunda caixa teimosa da
                        // tela (a da licença, às vezes) era abandonada sem nenhuma tentativa.
                        let tentativas = entrada.2.tentados.get(&i).copied().unwrap_or(0);
                        if tentativas >= 2 {
                            entrada.2.teimosos.push(i);
                        } else {
                            marcar(&ctls[i], v, tentativas);
                            anotar(&format!("[{nome}] {} «{}»", if v { "marquei" } else { "desmarquei" }, tela.controles[i].texto.trim()));
                            *entrada.2.tentados.entry(i).or_insert(0) += 1;
                            entrada.1 = Instant::now();
                            agiu = true;
                        }
                    }
                    Some(Acao::Escrever(i, s)) => {
                        if entrada.2.tentados.get(&i).is_some_and(|&n| n >= 2) {
                            entrada.2.teimosos.push(i);
                        } else {
                            escrever(&ctls[i], &s);
                            anotar(&format!("[{nome}] escrevi {s}"));
                            *entrada.2.tentados.entry(i).or_insert(0) += 1;
                            entrada.1 = Instant::now();
                            agiu = true;
                        }
                    }
                    Some(Acao::Enter) => {
                        enter(topo);
                        anotar(&format!("[{nome}] Enter em «{}»", resumo(&tela)));
                        entrada.2.enters += 1;
                        entrada.1 = Instant::now();
                        agiu = true;
                    }
                    Some(Acao::Desistir(motivo)) => {
                        presa = Some(motivo);
                    }
                    None => {}
                }
                if agiu {
                    estado.passos.fetch_add(1, Ordering::Relaxed);
                    vida = Instant::now();
                }
            }
            if let Some(b) = barra {
                estado.barra.store((b * 1000.0) as u32, Ordering::Relaxed);
                estado.viu_barra.store(true, Ordering::Relaxed);
            }
            if trabalho && !pergunta {
                vida = Instant::now();
            }
            if pergunta && !trabalho {
                estado.perguntou.store(true, Ordering::Relaxed);
            }
            // O console de um .bat esperando uma tecla.
            if console && !agiu && vida.elapsed() >= Duration::from_secs(15) && console_enters < 3 {
                if enter_no_console(&pids) {
                    anotar(&format!("[{nome}] Enter no console"));
                    console_enters += 1;
                    vida = Instant::now();
                }
            }
            viu_instalador |= console;
            if modo == Modo::Assistente
                && !viu_instalador
                && !topos.is_empty()
                && estado.passos.load(Ordering::Relaxed) == 0
                && comeco.elapsed() >= NAO_E_INSTALADOR
            {
                let tela = topos.iter().find_map(|&t| Some(ler(t).0)).unwrap_or_default();
                presa = Some(format!("isto não parece um instalador (nenhuma tela de instalação em 3 minutos): «{}»", resumo(&tela)));
            }
            /* ANDANDO EM CÍRCULOS. Duas telas que mandam uma para a outra (uma escolha que o
             * instalador recusa e volta) mudam a cada passo, então nada as via como paradas, e
             * a instalação ficava "Instalando" para sempre. Nenhum assistente pede tanto. */
            if presa.is_none() && agiu && estado.passos.load(Ordering::Relaxed) >= PASSOS_DEMAIS {
                let tela = topos.iter().find_map(|&t| (!classe(t).contains("Console")).then(|| ler(t).0)).unwrap_or_default();
                presa = Some(format!("o instalador fica voltando à mesma tela: «{}»", resumo(&tela)));
            }
            if let Some(motivo) = presa {
                anotar(&format!("[{nome}] desisti: {motivo}"));
                if let Ok(mut d) = estado.desistiu.lock() {
                    *d = Some(motivo);
                }
                return;
            }
            if !topos.is_empty() && vida.elapsed() >= PARADO_DEMAIS {
                let tela = topos.iter().rev().find_map(|&t| (!classe(t).contains("Console")).then(|| ler(t).0)).unwrap_or_default();
                let motivo = format!("o instalador parou numa tela que não sei responder: «{}»", resumo(&tela));
                anotar(&format!("[{nome}] desisti: {motivo}"));
                if let Ok(mut d) = estado.desistiu.lock() {
                    *d = Some(motivo);
                }
                return;
            }
        }
    }
}

/* ------------------------------------------------------------------ */
/* Testes                                                             */
/* ------------------------------------------------------------------ */

#[cfg(test)]
mod testes {
    use super::*;

    fn b(t: &str) -> Controle {
        Controle { tipo: Tipo::Botao, texto: t.into(), marcado: None, ativo: true, padrao: false }
    }
    fn caixa(t: &str, v: bool) -> Controle {
        Controle { tipo: Tipo::Caixa, texto: t.into(), marcado: Some(v), ativo: true, padrao: false }
    }
    fn radio(t: &str, v: bool) -> Controle {
        Controle { tipo: Tipo::Radio, texto: t.into(), marcado: Some(v), ativo: true, padrao: false }
    }
    fn texto(t: &str) -> Controle {
        Controle { tipo: Tipo::Texto, texto: t.into(), marcado: None, ativo: true, padrao: false }
    }
    fn campo(t: &str) -> Controle {
        Controle { tipo: Tipo::Campo, texto: t.into(), marcado: None, ativo: true, padrao: false }
    }
    fn tela(titulo: &str, c: Vec<Controle>) -> Tela {
        Tela { titulo: titulo.into(), controles: c }
    }

    /// Ao vivo, NA TELA DE VERDADE: `VITRINE_NA_TELA` (o setup) e `VITRINE_NA_TELA_ARGS` (para
    /// ele andar sozinho, `/SILENT` no Inno). Conta as porcentagens lidas da barra dele, que é
    /// de outro processo (o `setup.tmp`, filho do `setup.exe`).
    #[test]
    #[ignore]
    fn barra_de_um_instalador_na_tela() {
        let setup = PathBuf::from(std::env::var("VITRINE_NA_TELA").expect("VITRINE_NA_TELA"));
        let args = std::env::var("VITRINE_NA_TELA_ARGS").unwrap_or_default();
        let mut e = abrir_na_tela(&setup, &args, setup.parent().unwrap()).expect("o shell não abriu");
        let inicio = Instant::now();
        let mut vistas: Vec<u32> = Vec::new();
        let codigo = loop {
            if let Some(c) = e.esperar(200) {
                break c;
            }
            if let Some(b) = e.barra() {
                let pct = (b * 100.0).round() as u32;
                if vistas.last() != Some(&pct) {
                    let vendo = e.estado.vendo.lock().map(|v| v.clone()).unwrap_or_default();
                    println!("{:>6.1} s  {pct:>3}%  «{vendo}»", inicio.elapsed().as_secs_f32());
                    vistas.push(pct);
                }
            }
            assert!(inicio.elapsed() < Duration::from_secs(300), "não terminou em 5 minutos");
        };
        println!("código {codigo}; {} porcentagens diferentes lidas", vistas.len());
        assert_eq!(codigo, 0);
        assert!(vistas.len() >= 5, "{vistas:?}");
    }

    #[test]
    fn na_tela_olha_so_o_instalador_e_os_filhos_dele() {
        // 10 setup.exe → 11 setup.tmp → 12 o que ele abriu. 20 é o Explorer, que tem como pai o
        // userinit que saiu no logon e cujo número o setup herdou: nasceu antes, não é filho.
        let pais = [(10, 1), (11, 10), (12, 11), (20, 10), (21, 20), (30, 99), (13, 11)];
        let nasceu = |pid: u32| match pid {
            10 => Some(100),
            11 => Some(110),
            12 => Some(120),
            20 => Some(50),
            21 => Some(60),
            _ => None, // 13 já saiu
        };
        let mut f = descendentes(10, &pais, nasceu);
        f.sort();
        assert_eq!(f, vec![10, 11, 12]);
    }

    #[test]
    fn normaliza_atalhos_acentos_e_setas() {
        assert_eq!(normalizar("&Next >"), "next");
        assert_eq!(normalizar("< &Back"), "back");
        assert_eq!(normalizar("&Avançar >"), "avancar");
        assert_eq!(normalizar("Я &принимаю условия"), "я принимаю условия");
        assert_eq!(normalizar("I &don't accept"), "i don t accept");
    }

    #[test]
    fn assistente_inno_do_comeco_ao_fim() {
        let m = Memoria::default();
        // Licença: primeiro o "aceito", que destrava o Avançar.
        let mut lic = tela("Setup - Jogo", vec![
            texto("License Agreement"),
            radio("I &accept the agreement", false),
            radio("I &do not accept the agreement", true),
            b("< &Back"),
            Controle { ativo: false, ..b("&Next >") },
            b("Cancel"),
        ]);
        assert_eq!(decidir(&lic, None, &m), Some(Acao::Marcar(1, true)));
        lic.controles[1].marcado = Some(true);
        lic.controles[2].marcado = Some(false);
        lic.controles[4].ativo = true;
        assert_eq!(decidir(&lic, None, &m), Some(Acao::Apertar(4)));
        // Pasta: o campo recebe o destino da Tungsten antes do Avançar.
        let mut pasta = tela("Setup - Jogo", vec![
            texto("Select Destination Location"),
            campo("C:\\Program Files (x86)\\Jogo"),
            b("B&rowse..."),
            b("< &Back"),
            b("&Next >"),
            b("Cancel"),
        ]);
        assert_eq!(decidir(&pasta, Some("D:\\Jogos\\Jogo"), &m), Some(Acao::Escrever(1, "D:\\Jogos\\Jogo".into())));
        pasta.controles[1].texto = "D:\\Jogos\\Jogo".into();
        assert_eq!(decidir(&pasta, Some("D:\\Jogos\\Jogo"), &m), Some(Acao::Apertar(4)));
        // Pronto para instalar.
        let pronto = tela("Setup - Jogo", vec![texto("Ready to Install"), b("< &Back"), b("&Install"), b("Cancel")]);
        assert_eq!(decidir(&pronto, None, &m), Some(Acao::Apertar(2)));
        // Instalando: só o Cancelar. Espera.
        let andando = tela("Setup - Jogo", vec![texto("Installing"), b("Cancel")]);
        assert_eq!(decidir(&andando, None, &m), None);
        // Fim: "abrir o jogo" desmarcado, o atalho fica, e Concluir.
        let mut fim = tela("Setup - Jogo", vec![
            texto("Completing the Jogo Setup Wizard"),
            caixa("Launch Jogo", true),
            caixa("Create a desktop shortcut", true),
            b("&Finish"),
        ]);
        assert_eq!(decidir(&fim, None, &m), Some(Acao::Marcar(1, false)));
        fim.controles[1].marcado = Some(false);
        assert_eq!(decidir(&fim, None, &m), Some(Acao::Apertar(3)));
    }

    #[test]
    fn russo_dos_repacks() {
        let m = Memoria::default();
        let lic = tela("Установка", vec![radio("Я принимаю условия соглашения", false), radio("Я не принимаю условия соглашения", true), b("Далее >"), b("Отмена")]);
        assert_eq!(decidir(&lic, None, &m), Some(Acao::Marcar(0, true)));
        let fim = tela("Установка", vec![caixa("Запустить игру", true), caixa("Установить Яндекс Браузер", true), b("Завершить")]);
        assert_eq!(decidir(&fim, None, &m), Some(Acao::Marcar(0, false)));
        let fim = tela("Установка", vec![caixa("Запустить игру", false), caixa("Установить Яндекс Браузер", true), b("Завершить")]);
        assert_eq!(decidir(&fim, None, &m), Some(Acao::Marcar(1, false)));
        let fim = tela("Установка", vec![caixa("Запустить игру", false), caixa("Установить Яндекс Браузер", false), b("Завершить")]);
        assert_eq!(decidir(&fim, None, &m), Some(Acao::Apertar(2)));
    }

    #[test]
    fn nunca_reinicia_nem_cancela_nem_volta() {
        let m = Memoria::default();
        let rein = tela("Setup", vec![texto("You must restart your computer. Restart now?"), b("&Yes"), b("&No")]);
        assert_eq!(decidir(&rein, None, &m), Some(Acao::Apertar(2)));
        let rein = tela("Setup", vec![texto("Setup needs to reboot."), b("Restart Now"), b("Restart Later")]);
        assert_eq!(decidir(&rein, None, &m), Some(Acao::Apertar(2)));
        let is = tela("InstallShield Wizard", vec![
            radio("Yes, I want to restart my computer now.", true),
            radio("No, I will restart my computer later.", false),
            b("Finish"),
        ]);
        assert_eq!(decidir(&is, None, &m), Some(Acao::Marcar(1, true)));
        let so_ruins = tela("Setup", vec![b("Cancel"), b("< Back"), b("Browse..."), b("Uninstall")]);
        let parada = Memoria { parada: Duration::from_secs(60), ..Default::default() };
        assert_eq!(decidir(&so_ruins, None, &parada), None);
        // O leia-me: não.
        let leia = tela("Setup", vec![texto("Do you want to view the README file now?"), b("Yes"), b("No")]);
        assert_eq!(decidir(&leia, None, &m), Some(Acao::Apertar(2)));
        // Pergunta comum: sim.
        let pasta = tela("Setup", vec![texto("The folder already exists. Install anyway?"), b("Yes"), b("No")]);
        assert_eq!(decidir(&pasta, None, &m), Some(Acao::Apertar(1)));
    }

    #[test]
    fn numero_de_serie_e_senha_fazem_desistir() {
        let m = Memoria::default();
        let serial = tela("Setup", vec![texto("Please enter your serial number"), campo(""), Controle { ativo: false, ..b("Next >") }, b("Cancel")]);
        assert!(matches!(decidir(&serial, None, &m), Some(Acao::Desistir(s)) if s.contains("número de série")));
        // Senha não tem Avançar: desiste de cara.
        let senha = tela("7-Zip", vec![texto("Enter password"), campo(""), b("OK"), b("Cancel")]);
        assert!(matches!(decidir(&senha, None, &m), Some(Acao::Desistir(s)) if s.contains("senha")));
        // Com o Avançar ativo (o campo pode ser opcional), tenta duas vezes antes de desistir.
        let opcional = tela("Setup", vec![texto("Enter your CD key"), campo(""), b("Next >"), b("Cancel")]);
        assert_eq!(decidir(&opcional, None, &m), Some(Acao::Apertar(2)));
        let depois = Memoria { apertos: 2, parada: Duration::from_secs(5), ..Default::default() };
        assert!(matches!(decidir(&opcional, None, &depois), Some(Acao::Desistir(s)) if s.contains("número de série")));
    }

    #[test]
    fn apertado_sem_mudar_espera_e_depois_tenta_o_padrao() {
        let tela_x = tela("Instalação", vec![texto("Bem-vindo"), b("Weiterlesen"), Controle { padrao: true, ..b("Los") }, b("Abbrechen")]);
        assert_eq!(decidir(&tela_x, None, &Memoria::default()), None, "nenhum conhecido, ainda cedo");
        let parada = Memoria { parada: Duration::from_secs(7), ..Default::default() };
        assert_eq!(decidir(&tela_x, None, &parada), Some(Acao::Apertar(2)), "o botão padrão");
        let sem_nada = tela("Jogo", vec![]);
        let parada = Memoria { parada: Duration::from_secs(11), ..Default::default() };
        assert_eq!(decidir(&sem_nada, None, &parada), Some(Acao::Enter));
        let ja_foi = Memoria { parada: Duration::from_secs(11), enters: 2, ..Default::default() };
        assert_eq!(decidir(&sem_nada, None, &ja_foi), None);
        // A barra parada do MSI (/passive, sem botão nenhum) está trabalhando: nada de Enter.
        let barra = Controle { tipo: Tipo::Progresso, texto: "66%".into(), marcado: None, ativo: true, padrao: false };
        let msi = tela("Airshipper", vec![texto("Please wait while Windows configures Airshipper"), barra.clone()]);
        assert_eq!(decidir(&msi, None, &parada), None);
        let corrida = Controle { texto: String::new(), ..barra };
        assert_eq!(decidir(&tela("Jogo", vec![corrida]), None, &parada), None, "a barra que só corre também");
        assert_eq!(decidir(&tela("", vec![]), None, &parada), None, "janela de trabalho sem título");
        assert!(trabalhando(&msi) && !perguntando(&msi));
        assert!(perguntando(&tela("Erro", vec![texto("Error 1603"), b("OK")])), "a caixa por cima da barra");
        let preparando = tela("Windows Installer", vec![texto("Preparing to install..."), b("Cancel")]);
        assert!(!perguntando(&preparando), "só o Cancelar não é pergunta");
    }

    #[test]
    fn contrato_longo_nao_decide_e_reinicio_sem_saida_nao_e_confirmado() {
        let m = Memoria::default();
        // A licença fala em "restart" e "password" num texto enorme: segue normal.
        let contrato = "You may need to restart the computer. Never share your password. ".repeat(20);
        let lic = tela("Setup", vec![texto(&contrato), radio("I accept the agreement", true), b("< Back"), b("Next >"), b("Cancel")]);
        assert_eq!(decidir(&lic, None, &m), Some(Acao::Apertar(3)));
        // O contrato curto mora numa caixa só de leitura: também não é pergunta, mesmo
        // com o Avançar ainda desligado (antes do "aceito").
        let memo = Controle { tipo: Tipo::Memo, texto: "Restart your computer after installing.".into(), marcado: None, ativo: true, padrao: false };
        let lic = tela("Setup", vec![memo, radio("I accept the agreement", false), b("< Back"), Controle { ativo: false, ..b("Next >") }, b("Cancel")]);
        assert_eq!(decidir(&lic, None, &m), Some(Acao::Marcar(1, true)));
        // "O computador vai reiniciar. [OK]": não aperta.
        let so_ok = tela("Setup", vec![texto("Setup will now restart your computer."), b("OK")]);
        assert_eq!(decidir(&so_ok, None, &m), Some(Acao::Desistir(PEDE_REINICIO.into())));
    }

    #[test]
    fn nome_em_branco_e_ofertas() {
        let m = Memoria::default();
        let cliente = tela("InstallShield Wizard", vec![
            texto("Customer Information"),
            texto("User Name:"),
            campo(""),
            texto("Organization:"),
            campo("Casa"),
            b("< Back"),
            b("Next >"),
            b("Cancel"),
        ]);
        assert_eq!(decidir(&cliente, None, &m), Some(Acao::Escrever(2, "Tungsten".into())));
        let oferta = tela("Setup", vec![texto("Install the Yandex Browser and make Yandex your home page?"), b("Yes"), b("No")]);
        assert_eq!(decidir(&oferta, None, &m), Some(Acao::Apertar(2)));
        let so = tela("Setup", vec![texto("This program needs a 64-bit operating system. Continue anyway?"), b("Yes"), b("No")]);
        assert_eq!(decidir(&so, None, &m), Some(Acao::Apertar(1)), "operating não é a Opera");
    }

    /// A oferta com "Aceitar" e "Recusar" (o formato dos instaladores de ofertas): "decline" e
    /// "recusar" estão no NUNCA, e a recusa nunca era achada; o piloto seguia e apertava o
    /// "Accept" da lista de sempre, instalando a oferta junto com o jogo.
    #[test]
    fn oferta_com_aceitar_e_recusar_e_recusada() {
        let m = Memoria::default();
        let en = tela("Setup", vec![texto("Sponsored offer: install Opera Browser"), b("Accept"), b("Decline")]);
        assert_eq!(decidir(&en, None, &m), Some(Acao::Apertar(2)));
        let pt = tela("Instalação", vec![texto("Oferta: instalar o navegador Opera"), b("Aceitar"), b("Recusar")]);
        assert_eq!(decidir(&pt, None, &m), Some(Acao::Apertar(2)));
        // As opções de escolha da oferta: a que recusa, nunca a que aceita.
        let radios = tela("Setup", vec![
            texto("Install the Avast Free Antivirus (sponsored offer)"),
            radio("I accept", false),
            radio("I decline", false),
            b("< Back"),
            b("Next >"),
            b("Cancel"),
        ]);
        assert_eq!(decidir(&radios, None, &m), Some(Acao::Marcar(2, true)));
        let recusada = tela("Setup", vec![
            texto("Install the Avast Free Antivirus (sponsored offer)"),
            radio("I accept", false),
            radio("I decline", true),
            b("< Back"),
            b("Next >"),
            b("Cancel"),
        ]);
        assert_eq!(decidir(&recusada, None, &m), Some(Acao::Apertar(4)));
        // Só aceitar e seguir, sem recusa: não aceita.
        let sem_recusa = tela("Setup", vec![texto("Make Yandex your home page and install the browser?"), b("Accept")]);
        assert_eq!(decidir(&sem_recusa, None, &m), None);
        let parada = Memoria { parada: Duration::from_secs(7), ..Default::default() };
        assert_eq!(decidir(&sem_recusa, None, &parada), None, "nem como o único botão livre");
        // A licença na mesma tela de uma oferta continua aceita.
        let licenca = tela("Setup", vec![
            texto("Opera Browser is included in this offer."),
            radio("I accept the license agreement", false),
            radio("I do not accept the license agreement", true),
            b("Next >"),
        ]);
        assert_eq!(decidir(&licenca, None, &m), Some(Acao::Marcar(1, true)));
        let nada_marcado = tela("Setup", vec![
            texto("Opera Browser is included in this offer."),
            radio("I accept the license agreement", false),
            radio("I do not accept the license agreement", false),
            b("Next >"),
        ]);
        assert_eq!(decidir(&nada_marcado, None, &m), Some(Acao::Marcar(1, true)), "recusar a oferta não é recusar a licença");
    }

    #[test]
    fn caixas_de_atalho_e_licenca_ficam() {
        let m = Memoria::default();
        let t = tela("Setup", vec![caixa("Create a Start Menu shortcut", true), caixa("Criar atalho na Área de Trabalho", true), b("Next >")]);
        assert_eq!(decidir(&t, None, &m), Some(Acao::Apertar(2)));
        let t = tela("Setup", vec![caixa("Install DirectX", true), b("Next >")]);
        assert_eq!(decidir(&t, None, &m), Some(Acao::Marcar(0, false)));
        let t = tela("Setup", vec![caixa("I accept the terms in the License Agreement", false), b("Next >")]);
        assert_eq!(decidir(&t, None, &m), Some(Acao::Marcar(0, true)));
    }

    /// A página da pasta do InstallShield só mostra o caminho: o Procurar, uma vez; a
    /// janela que ele abre tem o campo; de volta, com a pasta escolhida, o Next.
    #[test]
    fn pasta_so_escrita_vai_pelo_procurar_uma_vez() {
        let destino = Some("D:\\Jogos\\FFXIV");
        let pagina = |caminho: &str| {
            tela("FINAL FANTASY XIV ONLINE - InstallShield Wizard", vec![
                texto("Setup will install FINAL FANTASY XIV ONLINE in the following folder."),
                texto("Destination Folder"),
                texto(caminho),
                b("&Browse..."),
                b("< &Back"),
                b("&Next >"),
                b("Cancel"),
            ])
        };
        let m = Memoria::default();
        let antes = pagina("C:\\Program Files (x86)\\SquareEnix\\FINAL FANTASY XIV - A Realm Reborn");
        assert_eq!(decidir(&antes, destino, &m), Some(Acao::Apertar(3)), "o Procurar");
        assert_eq!(decidir(&antes, None, &m), Some(Acao::Apertar(5)), "sem pasta da Tungsten, segue");
        let pedida = Memoria { pasta_pedida: true, ..Default::default() };
        assert_eq!(decidir(&antes, destino, &pedida), Some(Acao::Apertar(5)), "uma vez só: nada de vaivém");
        assert_eq!(decidir(&pagina("D:\\Jogos\\FFXIV"), destino, &m), Some(Acao::Apertar(5)), "já é a pasta");
        let escolher = tela("Choose Folder", vec![
            texto("Please select the installation folder."),
            texto("&Path:"),
            campo("C:\\Program Files (x86)\\SquareEnix\\FINAL FANTASY XIV - A Realm Reborn"),
            b("OK"),
            b("Cancel"),
        ]);
        assert_eq!(decidir(&escolher, destino, &pedida), Some(Acao::Escrever(2, "D:\\Jogos\\FFXIV".into())));
        let escolhida = tela("Choose Folder", vec![texto("Please select the installation folder."), texto("&Path:"), campo("D:\\Jogos\\FFXIV"), b("OK"), b("Cancel")]);
        assert_eq!(decidir(&escolhida, destino, &pedida), Some(Acao::Apertar(3)));
        // O menu Iniciar do Inno tem Procurar e um campo que não é caminho: nada de Procurar.
        let menu = tela("Setup", vec![texto("Select Start Menu Folder"), campo("Jogo"), b("B&rowse..."), b("&Next >")]);
        assert_eq!(decidir(&menu, destino, &m), Some(Acao::Apertar(3)));
    }
}
