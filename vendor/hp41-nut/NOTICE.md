# Nut e Coconut LCD

`src/nut.rs` é uma tradução para Rust do modelo `hp41-nut.js`, obtido em
https://emulators.org/emulator/hp41c/src/hp41-nut.js em 28/11/2026.
O cabeçalho declara GPL-3.0 e atribui o comportamento ao Nonpareil de Eric Smith.
A referência original foi preservada em `reference.js`; a licença GPLv3 está
na raiz deste projeto. A tradução acrescenta memória CV e snapshots Serde.

O dump GFF vem do Nonpareil, `ncd/41c/41-gff.rom`, e conserva seu cabeçalho,
atribuição e condições próprias. Firmware não deve ser confundido com a licença
do código do emulador.
