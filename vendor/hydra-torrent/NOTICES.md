# Motor de torrent de reserva: libtorrent

`hydra_torrent_bridge.dll` é a ponte de libtorrent 2.1.1 do projeto
[Hydra](https://github.com/hydralauncher/hydra) (MIT, `LICENSE-Hydra-MIT.txt`), no commit
registrado em `provenance.json`, **modificada aqui**: aceita arquivo `.torrent`, guarda o que
já conferiu e os contatos da rede de pares, e muda ajustes de velocidade. O código está em
`native/torrent`, e `scripts/build-torrent-bridge.bat` compila com a versão travada em
`native/torrent/vcpkg.json`. `trackers.json` é a lista de trackers de reserva do Hydra, sem
mudança. A libtorrent e as demais dependências da DLL estão em `THIRD_PARTY_NOTICES.txt`.

A DLL não tem assinatura digital. O Matrix confere o SHA-256 dela antes de cada uso e na
hora de empacotar.
