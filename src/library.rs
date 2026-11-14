//! A biblioteca de jogos, em arrays paralelos.
//!
//! POR QUE NÃO UM VETOR DE STRUCTS: montar a tela lê, para cada cartão visível,
//! o título, o subtítulo e as horas — e ignora o resto. Num vetor de structs,
//! cada cartão traz para o cache o registro inteiro, incluindo os campos que
//! não serão lidos. Em arrays paralelos, uma linha de cache de títulos é só
//! título, e cabem dezenas dela. Com centenas de cartões por tela, é a
//! diferença entre percorrer a biblioteca inteira uma vez ou várias.
//!
//! O texto é o caso chato: `String` é ponteiro, e um array de ponteiros
//! devolve o problema pelo outro lado. Por isso os nomes vivem num único
//! `String` corrido e o array guarda só o intervalo de bytes de cada um —
//! um `u32` de início e um de fim. Percorrer é sequencial de novo.

use std::ops::Range;

/// De onde o título veio. O Omakade mostra isso no subtítulo do cartão.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Xbox,
    Steam,
    Local,
    Classics,
    /// Titulo de uma fonte de catalogo: ainda nao esta instalado, esta
    /// disponivel para baixar.
    Catalogue,
    /// Port por recompilação (aba Recomp), já construído a partir da cópia da pessoa.
    Recomp,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Xbox => "Xbox",
            Source::Steam => "Steam",
            Source::Local => "Local",
            Source::Classics => "Clássicos",
            Source::Recomp => "Recomp",
            Source::Catalogue => "Catálogo",
        }
    }
}

/// O estado de conclusão que o Omakade mostra na pílula do canto da capa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Completion {
    None,
    Backlog,
    Playing,
    Completed,
    Abandoned,
}

impl Completion {
    pub fn label(self) -> &'static str {
        match self {
            Completion::None => "",
            Completion::Backlog => "BACKLOG",
            Completion::Playing => "PLAYING",
            Completion::Completed => "COMPLETED",
            Completion::Abandoned => "ABANDONED",
        }
    }
}

/// Arrays paralelos: o índice `i` é o mesmo jogo em todos eles.
#[derive(Default)]
pub struct Library {
    /// Todos os nomes concatenados. Nunca é lido inteiro; serve de lastro para
    /// os intervalos abaixo.
    names: String,
    title_span: Vec<(u32, u32)>,

    pub source: Vec<Source>,
    pub minutes: Vec<u32>,
    pub last_played: Vec<u64>,
    pub favorite: Vec<bool>,
    pub completion: Vec<Completion>,
    /// Conquistas desbloqueadas e totais. Zero em ambos quando o título não
    /// tem conquistas conhecidas — o cartão então não desenha a barra.
    pub unlocked: Vec<u16>,
    pub total: Vec<u16>,
    /// `titleId` do Xbox, quando existe. É a chave de tudo do lado do Xbox:
    /// conquistas, presença e estatísticas.
    pub title_id: Vec<u64>,
    /// Fatia do vetor de capas, ou -1 quando a arte ainda não chegou. Guardado
    /// como inteiro com sinal e não como opção para caber no mesmo percurso
    /// sequencial dos outros arrays.
    pub cover: Vec<i32>,
    /// Endereços de arte, concatenados, com um intervalo por jogo.
    ///
    /// Mesma técnica dos nomes, e pelo mesmo motivo: um vetor de `String` seria
    /// um vetor de ponteiros, e percorrer viraria um salto por entrada. Aqui a
    /// chave é o endereço da arte, que é o que o cache usa — guardá-la junto do
    /// jogo evita ter que reencontrar de qual lista ele veio.
    cover_keys: String,
    cover_span: Vec<(u32, u32)>,
    /// Alvos da acao principal, no mesmo esquema dos nomes.
    target_keys: String,
    target_span: Vec<(u32, u32)>,
    /// Percentual de download deste titulo, 0 a 100. `SEM_DOWNLOAD` quando nao
    /// ha download nenhum.
    ///
    /// UM ARRAY PARALELO E NAO UM `Option` NO CARTAO: o desenho percorre estes
    /// vetores em sequencia, e um `Option<f32>` por jogo seria um salto por
    /// entrada num laco que hoje e linear. `u8` porque a barra do cartao tem
    /// poucos pixels de largura — nenhuma casa decimal apareceria.
    pub baixando: Vec<u8>,
    /// O console do jogo ("PlayStation 2", "Nintendo Switch"), vazio nos de PC. É o que
    /// manda o jogo do catálogo para a aba Clássicos e o que o filtro de console dela lê.
    pub plataforma: Vec<&'static str>,
}

/// O nome do console a partir do código que a fonte do catálogo usa ("ns", "ps2",
/// "x360", "Sega Mega Drive/Genesis"…). Vazio para PC. Os nomes são os mesmos dos
/// emuladores (`emulators::System::label`), para o jogo baixado e o instalado caírem no
/// mesmo filtro.
pub fn console_do_codigo(codigo: &str) -> &'static str {
    let c = codigo.trim().to_ascii_lowercase();
    match c.as_str() {
        "" | "pc" | "windows" => "",
        "ns" | "switch" => "Nintendo Switch",
        "ns2" => "Nintendo Switch 2",
        "ps1" | "psx" => "PlayStation",
        "ps2" => "PlayStation 2",
        "ps3" => "PlayStation 3",
        "ps4" => "PlayStation 4",
        "ps5" => "PlayStation 5",
        "psp" | "psx_psp" => "PSP",
        "psv" | "vita" => "PS Vita",
        "x360" | "xbox 360" => "Xbox 360",
        "xbox" => "Xbox",
        "wii" => "Wii",
        "wiiu" => "Wii U",
        "gc" | "gamecube" => "GameCube",
        "nds" => "Nintendo DS",
        "3ds" => "Nintendo 3DS",
        "dc" | "dreamcast" => "Dreamcast",
        "n64" => "Nintendo 64",
        "snes" => "Super Nintendo",
        "nes" => "NES",
        "gba" => "Game Boy Advance",
        "gb/gbc" | "gb" | "gbc" => "Game Boy",
        "3do" | "3do m2" => "3DO",
        "mame" | "arcade" | "hyperspin" => "Arcade",
        "sega mega drive/genesis" | "genesis" | "megadrive" => "Mega Drive",
        "sega saturn" | "saturn" => "Sega Saturn",
        "sega cd/mega cd" | "sega cd" => "Sega CD",
        "sega game gear" => "Game Gear",
        "sega master system" => "Master System",
        "sega sg-1000" => "SG-1000",
        "atari 2600" => "Atari 2600",
        "atari jaguar" => "Atari Jaguar",
        "turbografx" | "nec pce" | "nec pc engine cd-turbografx-cd" => "PC Engine",
        _ => "Outros consoles",
    }
}

/// Nao ha download deste titulo. Escolhido fora da faixa 0..=100 de propósito:
/// zero seria "baixando, 0%", que e um estado de verdade e diferente.
pub const SEM_DOWNLOAD: u8 = 255;
/// Jogo da conta Microsoft que já está no disco (`xbox_loja`): o botão vira Jogar. Fica
/// fora de 0..=100, então nada o desenha como progresso.
pub const INSTALADO: u8 = 254;

impl Library {
    /// Copia um registro preservando favoritos, alvos e estado local.
    /// Usado somente ao atualizar a biblioteca, nunca por quadro.
    pub fn copy_entry(&self, i: usize, out: &mut Library) {
        let n = out.push(self.title(i), self.source[i], self.minutes[i], self.title_id[i]);
        out.last_played[n]=self.last_played[i];
        out.favorite[n] = self.favorite[i];
        out.completion[n] = self.completion[i];
        out.unlocked[n] = self.unlocked[i]; out.total[n] = self.total[i];
        out.cover[n] = self.cover[i]; out.baixando[n] = self.baixando[i];
        out.set_cover_key(n, self.cover_key(i)); out.set_target(n, self.target(i));
        out.plataforma[n] = self.plataforma[i];
    }
    pub fn len(&self) -> usize {
        self.title_span.len()
    }

    pub fn is_empty(&self) -> bool {
        self.title_span.is_empty()
    }

    pub fn clear(&mut self) {
        self.names.clear();
        self.title_span.clear();
        self.source.clear();
        self.minutes.clear();
        self.last_played.clear();
        self.favorite.clear();
        self.completion.clear();
        self.unlocked.clear();
        self.total.clear();
        self.title_id.clear();
        self.cover.clear();
        self.cover_keys.clear();
        self.cover_span.clear();
        self.target_keys.clear();
        self.target_span.clear();
        self.baixando.clear();
        self.plataforma.clear();
    }

    pub fn push(&mut self, title: &str, source: Source, minutes: u32, title_id: u64) -> usize {
        let start = self.names.len() as u32;
        self.names.push_str(title);
        let end = self.names.len() as u32;

        self.title_span.push((start, end));
        self.source.push(source);
        self.minutes.push(minutes);
        self.last_played.push(0);
        self.favorite.push(false);
        self.completion.push(Completion::None);
        self.unlocked.push(0);
        self.total.push(0);
        self.title_id.push(title_id);
        self.cover.push(-1);
        self.cover_span.push((0, 0));
        self.target_span.push((0, 0));
        self.baixando.push(SEM_DOWNLOAD);
        self.plataforma.push("");

        self.title_span.len() - 1
    }

    pub fn title(&self, index: usize) -> &str {
        let (start, end) = self.title_span[index];
        &self.names[start as usize..end as usize]
    }

    pub fn hours(&self, index: usize) -> u32 {
        self.minutes[index] / 60
    }

    /// Percentual de conquistas, que é o que a barrinha do cartão mostra.
    pub fn progress(&self, index: usize) -> f32 {
        let total = self.total[index];
        if total == 0 {
            return 0.0;
        }
        self.unlocked[index] as f32 / total as f32
    }

    /// Ordem alfabética por título, que é o `SORT: TITLE` padrão do Omakade.
    /// Devolve os índices em vez de reordenar os arrays: reordenar invalidaria
    /// qualquer coisa que aponte para uma posição, e a ordem é só de exibição.
    pub fn sorted_by_title(&self) -> Vec<u32> {
        let mut order: Vec<u32> = (0..self.len() as u32).collect();
        order.sort_by(|&a, &b| {
            self.title(a as usize)
                .to_ascii_lowercase()
                .cmp(&self.title(b as usize).to_ascii_lowercase())
        });
        order
    }

    /// Índices que sobrevivem ao texto da busca, ao modo e à fonte escolhida.
    pub fn filtered(
        &self,
        order: &[u32],
        query: &str,
        mode: Mode,
        source: Option<Source>,
        console: Option<&str>,
    ) -> Vec<u32> {
        let needle = query.trim().to_ascii_lowercase();
        let mut visible: Vec<_> = order
            .iter()
            .copied()
            .filter(|&i| {
                let i = i as usize;
                let by_mode = match mode {
                    Mode::All => true,
                    Mode::Favorites => self.favorite[i],
                    Mode::Recent => self.last_played[i] > 0 || self.minutes[i] > 0,
                    Mode::Installed => self.instalado(i),
                };
                let by_text = needle.is_empty()
                    || self.title(i).to_ascii_lowercase().contains(&needle);
                /* A biblioteca reúne instalações; o catálogo só entra na sua aba. O JOGO DE
                 * CONSOLE DAS FONTES vai para os Clássicos, junto dos de emulador: o Catálogo
                 * fica com os de PC. */
                let console_do_jogo = self.plataforma[i];
                let by_source = match source {
                    None => self.source[i] != Source::Catalogue,
                    Some(Source::Classics) => self.source[i] == Source::Classics || (self.source[i] == Source::Catalogue && !console_do_jogo.is_empty()),
                    Some(Source::Catalogue) => self.source[i] == Source::Catalogue && console_do_jogo.is_empty(),
                    Some(wanted) => self.source[i] == wanted,
                };
                let by_console = console.is_none_or(|c| console_do_jogo == c);
                by_mode && by_text && by_source && by_console
            })
            .collect();
        if mode==Mode::Recent{visible.sort_by_key(|&i|std::cmp::Reverse(self.last_played[i as usize]));}
        visible
    }

    /// O jogo está no disco e abre? Steam instalada, jogo da conta Microsoft baixado,
    /// aplicativo Xbox instalado, executável local (não o instalador de um repack) e clássicos.
    pub fn instalado(&self, i: usize) -> bool {
        let alvo = self.target(i);
        match self.source[i] {
            Source::Catalogue => false,
            Source::Steam => !alvo.is_empty() && !alvo.starts_with(crate::steam_loja::PREFIXO),
            Source::Xbox if alvo.starts_with(crate::xbox_loja::PREFIXO) => self.baixando.get(i) == Some(&INSTALADO),
            Source::Xbox => !alvo.is_empty(),
            Source::Local => {
                let nome = alvo.to_ascii_lowercase();
                let nome = nome.rsplit(['/', '\\']).next().unwrap_or("");
                let instalador = nome.ends_with(".msi") || ((nome.contains("setup") || nome.contains("install")) && !nome.contains("unins"));
                !alvo.is_empty() && !instalador
            }
            Source::Classics => !alvo.is_empty(),
            Source::Recomp => !alvo.is_empty(),
        }
    }

    pub fn names_bytes(&self) -> usize {
        self.names.len()
    }

    pub fn span(&self, index: usize) -> Range<usize> {
        let (start, end) = self.title_span[index];
        start as usize..end as usize
    }
}

/// As abas do cabeçalho: ALL, FAVORITES, RECENT.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    All,
    Favorites,
    Recent,
    /// Só o que está no disco e abre: de qualquer loja.
    Installed,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::All, Mode::Installed, Mode::Favorites, Mode::Recent];

    pub fn label(self) -> &'static str {
        match self {
            Mode::All => "Todos",
            Mode::Favorites => "Favoritos",
            Mode::Recent => "Recentes",
            Mode::Installed => "Instalados",
        }
    }
}

/// Uma biblioteca de exemplo, para a interface ter o que desenhar antes de a
/// conta do Xbox estar conectada.
///
/// Ela não é enfeite: sem uma biblioteca densa não dá para medir o custo real
/// de montar a tela, e medir sem carga é medir nada. Os números de tempo e de
/// conquistas variam de propósito, para que cada cartão exercite um caminho
/// diferente do desenho (com pílula, sem pílula, favorito, barra cheia, vazia).
pub fn placeholder(count: usize) -> Library {
    const TITLES: [&str; 24] = [
        "Absolum",
        "Achilles: Legends Untold",
        "Achilles: Survivor",
        "ARMORED CORE VI FIRES OF RUBICON",
        "BattleBit Remastered",
        "BioShock Infinite",
        "Black Mesa",
        "Cave Story+",
        "Conquest Dark",
        "Cuphead",
        "Cyberpunk 2077",
        "DARK SOULS III",
        "Disco Elysium",
        "ELDEN RING",
        "Escape from Duckov",
        "FINAL FANTASY VII REBIRTH",
        "Geometry Dash",
        "Hades",
        "Halo Infinite",
        "Hi-Fi RUSH",
        "Forza Horizon 5",
        "Sea of Thieves",
        "Gears 5",
        "Ori and the Will of the Wisps",
    ];

    let mut library = Library::default();
    for i in 0..count {
        let base = TITLES[i % TITLES.len()];
        let title = if i < TITLES.len() {
            base.to_string()
        } else {
            format!("{base} {}", i / TITLES.len() + 1)
        };

        let source = if i % 3 == 0 { Source::Xbox } else { Source::Steam };
        let index = library.push(&title, source, (i as u32 * 37 % 9000) + 30, 0);

        library.favorite[index] = i % 11 == 0;
        library.completion[index] = match i % 7 {
            0 => Completion::Playing,
            1 => Completion::Completed,
            2 => Completion::Backlog,
            _ => Completion::None,
        };
        let total = ((i * 13) % 50 + 12) as u16;
        library.total[index] = total;
        library.unlocked[index] = (total as usize * (i % 10) / 9) as u16;
    }
    library
}

impl Library {
    /// Guarda o endereço da arte deste jogo.
    ///
    /// É a chave do cache de capas: quando quem publica troca a arte, o
    /// endereço muda e a cópia local se invalida sozinha.
    pub fn set_cover_key(&mut self, index: usize, key: &str) {
        let start = self.cover_keys.len() as u32;
        self.cover_keys.push_str(key);
        let end = self.cover_keys.len() as u32;
        self.cover_span[index] = (start, end);
    }

    pub fn cover_key(&self, index: usize) -> &str {
        let (start, end) = self.cover_span[index];
        &self.cover_keys[start as usize..end as usize]
    }
}

impl Library {
    /// Guarda o alvo da ação principal deste título.
    ///
    /// UM CAMPO SÓ PARA OS DOIS CASOS, e não dois campos, porque é um conceito
    /// só: "o que o botão grande abre". Num título de catálogo é o endereço
    /// magnético; num jogo instalado é o que o abre — `steam://` para Steam, o
    /// caminho da pasta de aplicativos para Xbox. Quem age não precisa saber de
    /// qual origem veio; precisa saber o que abrir.
    ///
    /// Mesma técnica dos nomes e das capas: um texto corrido com um intervalo
    /// por entrada. Guardar aqui, e não numa lista paralela, é o que faz o alvo
    /// sobreviver à reordenação — e a ordem muda toda vez que a pessoa troca de
    /// aba.
    pub fn set_target(&mut self, index: usize, uri: &str) {
        let start = self.target_keys.len() as u32;
        self.target_keys.push_str(uri);
        let end = self.target_keys.len() as u32;
        self.target_span[index] = (start, end);
    }

    pub fn target(&self, index: usize) -> &str {
        let (start, end) = self.target_span[index];
        &self.target_keys[start as usize..end as usize]
    }
}

#[cfg(test)]
mod consoles {
    use super::*;

    /// O jogo de console das fontes sai do Catálogo e entra nos Clássicos, e o filtro
    /// de console junta o baixado e o instalado pelo mesmo nome.
    #[test]
    fn console_vai_para_os_classicos_e_o_filtro_separa() {
        let mut lib = Library::default();
        let pc = lib.push("Hades", Source::Catalogue, 0, 0);
        let ps2 = lib.push("Okami", Source::Catalogue, 0, 0);
        lib.plataforma[ps2] = console_do_codigo("ps2");
        let ns = lib.push("Zelda", Source::Catalogue, 0, 0);
        lib.plataforma[ns] = console_do_codigo("ns");
        let rom = lib.push("Shadow of the Colossus", Source::Classics, 0, 0);
        lib.set_target(rom, "x");
        lib.plataforma[rom] = "PlayStation 2";
        let ordem = lib.sorted_by_title();
        let ids = |v: Vec<u32>| { let mut v: Vec<usize> = v.into_iter().map(|i| i as usize).collect(); v.sort(); v };
        assert_eq!(ids(lib.filtered(&ordem, "", Mode::All, Some(Source::Catalogue), None)), vec![pc]);
        assert_eq!(ids(lib.filtered(&ordem, "", Mode::All, Some(Source::Classics), None)), vec![ps2, ns, rom]);
        assert_eq!(ids(lib.filtered(&ordem, "", Mode::All, Some(Source::Classics), Some("PlayStation 2"))), vec![ps2, rom]);
        assert_eq!(console_do_codigo("PC"), "");
        assert_eq!(console_do_codigo("psx_psp"), "PSP");
        assert_eq!(console_do_codigo("Sega Mega Drive/Genesis"), "Mega Drive");
        assert_eq!(console_do_codigo("Tiger Gizmondo"), "Outros consoles");
    }
}
