# EasyFPS — componentes de terceiros

Embutidos sem modificação no `vitrine_sensor.exe`:

| Arquivo | Origem | SHA-256 | Licença |
|---|---|---|---|
| `PawnIO_setup.exe` 2.2.0 | https://github.com/namazso/PawnIO.Setup/releases/tag/2.2.0 (assinado por namazso.eu) | `1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032` | PawnIO: GPL-2.0 com exceção; o instalador declara "This installer can be redistributed unmodified." |
| `AMDFamily17.bin` 0.2.11 | https://github.com/namazso/PawnIO.Modules/releases/tag/0.2.11 | `dae74615761b78bdf064dfb3e136252ddcc6fc727d88f14738d0e5800d427a91` | LGPL-2.1 (`PawnIO.Modules-COPYING.txt`); fonte em https://github.com/namazso/PawnIO.Modules/blob/main/AMDFamily17.p |
| `LpcIO.bin` 0.2.11 | https://github.com/namazso/PawnIO.Modules/releases/tag/0.2.11 | `b3896a1cab0d808fca31fe2ebcae045d59dac690da87b17c858bb8da357eb45e` | LGPL-2.1 (`PawnIO.Modules-COPYING.txt`); fonte em https://github.com/namazso/PawnIO.Modules/blob/main/LpcIO.p |

O instalador do PawnIO só roda quando a pessoa liga o EasyFPS e confirma o aviso do
Windows (UAC). O PawnIO fica instalado depois que a Vitrine é removida, porque outros
programas (LibreHardwareMonitor, OpenRGB, FanControl) também o usam; ele tem
desinstalador próprio em "Aplicativos instalados".

O controle das ventoinhas (`src/fan_nct.rs`) é um porte para Rust de partes de
`LibreHardwareMonitorLib/Hardware/Motherboard/Lpc/Nct677X.cs` e `LpcIO.cs` do
LibreHardwareMonitor (https://github.com/LibreHardwareMonitor/LibreHardwareMonitor), MPL-2.0,
Copyright (C) LibreHardwareMonitor and Contributors.
