# Referência TI-59 do núcleo C++

`ti59-cpp-trace.json` foi gerado antes da substituição do núcleo em 28/11/2026.
Origem: Calc-U-59 commit dc848c8455070f57f1859ac0290de2ad1090aee8, GPLv3,
Martin Erzberger. O código original está preservado em vendor/ti59-core.
A ponte bridge.cpp acrescenta ti_reference_snapshot; a rotina geradora
foi preservada em generate_fixture.rs.txt na mesma pasta.

Cada evento é aplicado após a inicialização original de 30.000 instruções.
Os 1.056 checkpoints cobrem mais 986.308 instruções. `control` contém PC, KR,
SR, fA, fB, EXT, PREG, flags, endereço da biblioteca, R5, contador de dígitos,
endereço SCOM, endereço RAM, operação RAM e posição de leitura da biblioteca.

`hash` é FNV-1a 64-bit sobre inteiros u16 little-endian: controles, A/B/C/D/E,
Sout, SCOM[16][16] e RAM[120][16]. Ordem dos nibbles: índice baixo primeiro.
A lista de eventos inclui passos individuais, teclas pressionadas/soltas e
conexão da impressora. Nenhum programa é colocado diretamente na RAM.

Os testes do aplicativo apenas leem o JSON e executam Rust. Os arquivos C++
servem para auditoria da origem e não integram a compilação normal.
