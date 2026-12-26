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
    /// O jogo na Steam (zero: não sei). É por ele que as listas (`listas.rs`) acham o jogo.
    pub appid: Vec<u32>,
    /// Quanto o jogo vale na ordem escolhida para o Catálogo, e o número que a capa mostra
    /// nela (a nota). Calculados em `ordenar_catalogo`, uma vez por troca.
    pub peso: Vec<u32>,
    pub selo: Vec<u8>,
}

/// O nome reduzido a um número, só com letras e algarismos, sem caixa: "Sekiro™: Shadows Die
/// Twice" e "Sekiro Shadows Die Twice" dão o mesmo. `None` quando não sobra nada.
fn so_as_letras(nome: &str) -> Option<u64> {
    let mut soma = 0xcbf2_9ce4_8422_2325u64;
    let mut letras = 0;
    for c in nome.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase) {
        soma = (soma ^ c as u64).wrapping_mul(0x0000_0100_0000_01b3);
        letras += 1;
    }
    (letras > 0).then_some(soma)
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
        "ns2" | "switch2" => "Nintendo Switch 2",
        "ps1" | "psx" => "PlayStation",
        "ps2" => "PlayStation 2",
        "ps3" => "PlayStation 3",
        "ps4" => "PlayStation 4",
        "ps5" => "PlayStation 5",
        "psp" | "psx_psp" => "PSP",
        "psv" | "vita" => "PS Vita",
        "x360" | "xbox360" | "xbox 360" => "Xbox 360",
        "xbox" => "Xbox",
        "xone" | "xbo" => "Xbox One",
        "wii" => "Wii",
        "wiiu" => "Wii U",
        "gc" | "ngc" | "gamecube" => "GameCube",
        "nds" => "Nintendo DS",
        "3ds" | "n3ds" => "Nintendo 3DS",
        "dc" | "dreamcast" => "Dreamcast",
        "n64" => "Nintendo 64",
        "snes" => "Super Nintendo",
        "nes" => "NES",
        "gba" => "Game Boy Advance",
        // Cada um no seu, como nos emuladores: o instalado de Game Boy Color ficava num
        // filtro, e o mesmo jogo nas fontes, no do Game Boy.
        "gb/gbc" | "gb" => "Game Boy",
        "gbc" => "Game Boy Color",
        "3do" | "3do m2" => "3DO",
        "mame" | "arcade" | "hyperspin" => "Arcade",
        "sega mega drive/genesis" | "genesis" | "megadrive" | "md" => "Mega Drive",
        "sega saturn" | "saturn" => "Sega Saturn",
        "sega cd/mega cd" | "sega cd" => "Sega CD",
        "sega game gear" => "Game Gear",
        "sega master system" => "Master System",
        "sega sg-1000" => "SG-1000",
        "atari 2600" => "Atari 2600",
        "atari jaguar" => "Atari Jaguar",
        "turbografx" | "nec pce" => "PC Engine",
        "nec pc engine cd-turbografx-cd" => "PC Engine CD",
        _ => "Outros consoles",
    }
}

/// Console de agora: o jogo de mesmo nome na Steam é o mesmo jogo, e a arte em pé da loja
/// serve. Nos de antes não: o "God of War" do PS2 não é o de 2018, e o "Dead Space" do PS3
/// não é o refeito em 2023.
pub fn console_de_agora(console: &str) -> bool {
    matches!(console, "PlayStation 4" | "PlayStation 5" | "Nintendo Switch" | "Nintendo Switch 2" | "Xbox One")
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
        out.appid[n] = self.appid[i]; out.peso[n] = self.peso[i]; out.selo[n] = self.selo[i];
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
        self.appid.clear();
        self.peso.clear();
        self.selo.clear();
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
        self.appid.push(if source == Source::Steam { title_id as u32 } else { 0 });
        self.peso.push(0);
        self.selo.push(0);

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
        /* O NOME EM MINÚSCULAS É FEITO UMA VEZ POR JOGO, e não dentro da comparação. Lá
         * dentro eram duas cópias por comparação, e com o catálogo inteiro são dois milhões
         * de comparações. Medido com cem mil nomes: 692 ms antes, 69 agora (build de teste),
         * e a grade parava esse tempo toda vez que a lista era refeita (catálogo publicado,
         * download que começa ou termina, conta do Xbox). A ordem é a mesma, e continua
         * estável. */
        order.sort_by_cached_key(|&i| self.title(i as usize).to_ascii_lowercase());
        order
    }

    /// Põe os jogos de `outra` no fim desta, de uma vez.
    pub fn emendar(&mut self, outra: &Library) {
        fn textos(de: &str, onde: &[(u32, u32)], para: &mut String, aonde: &mut Vec<(u32, u32)>) {
            let base = para.len() as u32;
            para.push_str(de);
            aonde.extend(onde.iter().map(|&(a, b)| (a + base, b + base)));
        }
        textos(&outra.names, &outra.title_span, &mut self.names, &mut self.title_span);
        textos(&outra.cover_keys, &outra.cover_span, &mut self.cover_keys, &mut self.cover_span);
        textos(&outra.target_keys, &outra.target_span, &mut self.target_keys, &mut self.target_span);
        self.source.extend_from_slice(&outra.source);
        self.minutes.extend_from_slice(&outra.minutes);
        self.last_played.extend_from_slice(&outra.last_played);
        self.favorite.extend_from_slice(&outra.favorite);
        self.completion.extend_from_slice(&outra.completion);
        self.unlocked.extend_from_slice(&outra.unlocked);
        self.total.extend_from_slice(&outra.total);
        self.title_id.extend_from_slice(&outra.title_id);
        self.cover.extend_from_slice(&outra.cover);
        self.baixando.extend_from_slice(&outra.baixando);
        self.plataforma.extend_from_slice(&outra.plataforma);
        self.appid.extend_from_slice(&outra.appid);
        self.peso.extend_from_slice(&outra.peso);
        self.selo.extend_from_slice(&outra.selo);
    }

    /// `sorted_by_title` depois de um `emendar` em `base`, com a ordem dos emendados já
    /// pronta: ordena só os de antes e intercala os dois.
    pub fn ordem_emendada(&self, base: usize, emendados: &[u32]) -> Vec<u32> {
        let nome = |i: u32| self.title(i as usize).bytes().map(|b| b.to_ascii_lowercase());
        let mut antes: Vec<u32> = (0..base as u32).collect();
        antes.sort_by_cached_key(|&i| self.title(i as usize).to_ascii_lowercase());
        let mut ordem = Vec::with_capacity(base + emendados.len());
        let mut resto = antes.into_iter().peekable();
        for i in emendados.iter().map(|i| i + base as u32) {
            // No empate, o de antes primeiro: a ordenação é estável.
            while let Some(a) = resto.next_if(|&a| nome(a).le(nome(i))) { ordem.push(a); }
            ordem.push(i);
        }
        ordem.extend(resto);
        ordem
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
                 * fica com os de PC. O que saiu para os dois tem um cartão em cada um, com a
                 * capa e as opções de download daquela versão (ver `sources::group_by_game`). */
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
        // O Catálogo sai na ordem escolhida. A ordenação é estável: quem empata (e quem não
        // tem o dado) continua em ordem alfabética.
        if source == Some(Source::Catalogue) { visible.sort_by_key(|&i| std::cmp::Reverse(self.peso[i as usize])); }
        if mode==Mode::Recent{visible.sort_by_key(|&i|std::cmp::Reverse(self.last_played[i as usize]));}
        visible
    }

    /// O jogo está no disco e abre? Steam instalada, jogo da conta Microsoft baixado,
    /// aplicativo Xbox instalado, executável local (não o instalador de um repack) e clássicos.
    /// Quanto do jogo já veio, enquanto ele baixa.
    pub fn vindo(&self, i: usize) -> Option<u8> {
        self.baixando.get(i).copied().filter(|&p| p <= 100)
    }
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

    /// O jogo instalado sem número da Steam (local, Xbox) ganha o do jogo de mesmo nome no
    /// catálogo. Devolve quantos jogos da pessoa têm número.
    ///
    /// O catálogo tem mais de cem mil títulos e isto roda no laço: cada um custa uma passada
    /// pelas letras, sem alocar, e só quando falta número em algum jogo da pessoa.
    pub fn casar_com_o_catalogo(&mut self) -> usize {
        let mut faltam: std::collections::HashMap<u64, Vec<usize>> = Default::default();
        let mut com_numero = 0;
        for i in 0..self.len() {
            if self.source[i] == Source::Catalogue { continue; }
            if self.appid[i] > 0 { com_numero += 1; }
            else if matches!(self.source[i], Source::Local | Source::Xbox) {
                if let Some(nome) = so_as_letras(self.title(i)) { faltam.entry(nome).or_default().push(i); }
            }
        }
        if !faltam.is_empty() {
            for i in 0..self.len() {
                if self.source[i] != Source::Catalogue || self.appid[i] == 0 { continue; }
                let Some(donos) = so_as_letras(self.title(i)).and_then(|nome| faltam.remove(&nome)) else { continue };
                for dono in donos {
                    self.appid[dono] = self.appid[i];
                    com_numero += 1;
                }
                if faltam.is_empty() { break; }
            }
        }
        com_numero
    }

    /// Recalcula o peso e o selo dos jogos do catálogo para a ordem escolhida.
    pub fn ordenar_catalogo(&mut self, ordem: crate::listas::Ordem, dados: &crate::listas::Dados) {
        let hoje = crate::listas::hoje();
        for i in 0..self.len() {
            if self.source[i] == Source::Catalogue {
                self.peso[i] = dados.valor(ordem, self.appid[i], hoje);
                self.selo[i] = dados.selo(ordem, self.appid[i]);
            }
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
mod ordem_por_nome {
    use super::*;

    /// A ordem de antes, com a comparação que copiava os dois nomes a cada vez.
    fn como_era(lib: &Library) -> Vec<u32> {
        let mut order: Vec<u32> = (0..lib.len() as u32).collect();
        order.sort_by(|&a, &b| lib.title(a as usize).to_ascii_lowercase().cmp(&lib.title(b as usize).to_ascii_lowercase()));
        order
    }

    #[test]
    fn a_ordem_e_a_mesma_de_antes_e_o_catalogo_grande_nao_para_a_grade() {
        let mut lib = Library::default();
        for nome in ["Hades", "hades", "HADES", "Ábaco", "abaco", "Zelda", "", "10 Second Ninja", "2048", "Éden", "Hades II", "hades ii"] {
            lib.push(nome, Source::Catalogue, 0, 0);
        }
        assert_eq!(lib.sorted_by_title(), como_era(&lib), "empates na ordem de entrada, como antes");

        // O tamanho do catálogo de verdade.
        let mut grande = Library::default();
        let mut semente = 0x9e37_79b9_7f4a_7c15u64;
        for _ in 0..100_000 {
            let mut nome = String::new();
            for _ in 0..(8 + (semente % 24) as usize) {
                semente ^= semente << 13;
                semente ^= semente >> 7;
                semente ^= semente << 17;
                nome.push((b"abcdefgh ABCDEFGH:0123"[(semente % 22) as usize]) as char);
            }
            grande.push(&nome, Source::Catalogue, 0, 0);
        }
        let inicio = std::time::Instant::now();
        let nova = grande.sorted_by_title();
        let agora = inicio.elapsed();
        let inicio = std::time::Instant::now();
        let velha = como_era(&grande);
        let antes = inicio.elapsed();
        assert_eq!(nova, velha);
        eprintln!("ordem por nome de 100 mil: {agora:?} agora, {antes:?} antes");
        assert!(agora < antes, "{agora:?} contra {antes:?}");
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
        // A ordem escolhida vale só para o Catálogo; empate e quem não tem o dado, de A a Z.
        let abc = [lib.push("Abzu", Source::Catalogue, 0, 0), lib.push("Braid", Source::Catalogue, 0, 0)];
        lib.peso[pc] = 7;
        let ordem = lib.sorted_by_title();
        let grade = |lib: &Library| lib.filtered(&ordem, "", Mode::All, Some(Source::Catalogue), None).into_iter().map(|i| i as usize).collect::<Vec<_>>();
        assert_eq!(grade(&lib), vec![pc, abc[0], abc[1]]);
        lib.peso[pc] = 0;
        assert_eq!(grade(&lib), vec![abc[0], abc[1], pc]);
        // O jogo local ganha o número do mesmo nome no catálogo; o que não está lá, não.
        let meu = lib.push("BRAID™", Source::Local, 0, 0);
        let so_meu = lib.push("Jogo que só eu tenho", Source::Local, 0, 0);
        lib.appid[abc[1]] = 26800;
        assert_eq!(lib.casar_com_o_catalogo(), 1);
        assert_eq!((lib.appid[meu], lib.appid[so_meu]), (26800, 0));
        assert_eq!(console_do_codigo("PC"), "");
        assert_eq!(console_do_codigo("psx_psp"), "PSP");
        assert_eq!(console_do_codigo("Sega Mega Drive/Genesis"), "Mega Drive");
        assert_eq!(console_do_codigo("Tiger Gizmondo"), "Outros consoles");
        assert_eq!((console_do_codigo("gb"), console_do_codigo("GBC")), ("Game Boy", "Game Boy Color"));
        // Todo console dos emuladores e das fontes tem de ter o nome dele no LaunchBox: é dele
        // que saem a capa e a ficha.
        for s in crate::emulators::System::ALL {
            assert!(crate::launchbox_fichas::plataforma_do_codigo(s.label()).is_some(), "{}", s.label());
        }
        for c in ["ns", "ns2", "ps1", "ps2", "ps3", "ps4", "ps5", "psp", "psx_psp", "psv", "x360", "xbox", "xone", "wii", "wiiu", "gc", "nds", "3ds",
            "dc", "n64", "snes", "nes", "gba", "gb/gbc", "gb", "gbc", "3do", "mame", "sega mega drive/genesis", "sega saturn", "sega cd/mega cd",
            "sega game gear", "sega master system", "sega sg-1000", "atari 2600", "atari jaguar", "turbografx", "nec pc engine cd-turbografx-cd"] {
            assert!(crate::launchbox_fichas::plataforma_do_codigo(c).is_some(), "{c}");
        }
    }
}
