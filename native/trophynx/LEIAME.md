# TrophyNX no Tungsten

As conquistas dos jogos de Switch usam o motor de regras e as listas do
[TrophyNX](https://github.com/Imp3r1us/TrophyNX), de Imp3r1us, sob a GPL-2.0-or-later
(`LICENSE`).

- `upstream/`: os fontes do motor, sem nenhuma alteração (commit
  `a9b7b4e416896a83a4a8030f05803310e853d8bc`, versão 0.35.1).
- `listas/`: as listas de conquistas (`romfs/games` do mesmo commit). O app baixa as mais
  novas do canal `builds` do TrophyNX.
- `host.cpp` e `compat/`: o programa `trophynx_host.exe`, que lê a pasta de um save e
  responde em JSON. Também GPL-2.0-or-later.

O `trophynx_host.exe` é um programa separado: o Tungsten o executa e lê a saída dele. O
código-fonte completo é esta pasta, compilada pelo `build.rs`.
