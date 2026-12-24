# Controller artwork provenance

The Xbox and PlayStation button PNGs are original files from **Valve's Steam
Input glyph set**, distributed with the Steam client in
`controller_base/images/api/{dark,light}/`. They are not AI-generated, traced from
controller illustrations, rendered with a substitute font, or recolored by
Vitrine. The provider of this set is Valve, not a Sony or Microsoft art SDK.

[Valve's developer documentation](https://partner.steamgames.com/doc/features/steam_controller/getting_started_for_devs)
describes the official glyph set in the client. The
[gamepad emulation documentation](https://partner.steamgames.com/doc/features/steam_controller/steam_input_gamepad_emulation_bestpractices)
explains device-specific glyph display.

The source PNGs are preserved byte-for-byte in `controller-originals/` in the
source repository. `controller-provenance.json` records their relative Steam
paths and SHA-256 digests. Xbox face buttons use `shared_color_button_*`;
PlayStation face buttons use `ps_color_outlined_button_*`. Shoulder, trigger,
menu, view/create and directional images come from the same set.

The files are packed without scaling or palette modification into one atlas.
Microsoft DirectXTex texconv prepares the premultiplied-alpha BC7 transport
format offline. Compression is lossy; the original PNGs remain unchanged.
The shader applies only opacity, preserving the source colors.

Artwork and trademarks remain the property of their respective owners.
This provenance record does not claim an MIT/CC license for Valve's artwork
or endorsement by Valve, Microsoft or Sony.
