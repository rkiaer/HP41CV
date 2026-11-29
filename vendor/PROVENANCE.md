hp41-core foi copiado de https://github.com/talent-factory/hp41-calculator-emulator
Commit: 43758157df479ddaae813ef13085e4451c853c6b
Licença MIT, Copyright (c) 2026 Daniel Senften.
Alterações locais: interpretador com lotes limitados para a interface; busca de
rótulos locais por arquivo e globais de baixo para cima; END; literal ALPHA;
estado do bloco estatístico; desktop_base.rs com funções e endereços CV.
Os avisos e a licença MIT originais foram preservados.

O núcleo TI original em ti59-core vem de https://github.com/tinue/Calc-U-59,
commit dc848c8455070f57f1859ac0290de2ad1090aee8.
Copyright (C) 2026 Martin Erzberger, GPLv3. A implementação em src/tmc0501.rs
é um porte Rust do processador, SCOM, RAM, multiplexação, teclado, biblioteca,
cartões e saída textual da impressora. Não inclui os anéis de rastreamento,
depuração injetada nem variantes TI-58/58C do projeto original.

Os arquivos C++ são preservados somente como referência; não participam da
compilação. bridge.cpp ganhou uma exportação canônica usada para produzir
tests/fixtures/ti59-cpp-trace.json antes do porte. O gerador e o antigo build.rs
estão preservados como arquivos .txt. Os testes usam apenas os dados congelados.
ROMs são material separado, identificado em assets/roms/ti59/NOTICE.md.

O executável HP41CV usa src/nut.rs, tradução Rust GPL-3.0 de hp41-nut.js; hp41-core permanece somente como referência comportamental. Detalhes em hp41-nut/NOTICE.md. ROM GFF copiada do Nonpareil, com cabeçalho CC-BY-SA 3.0 preservado.

HP 82143A: protocolo NPIC e buffer de papel implementados em Rust a partir de
Nonpareil src/helios.c (Copyright 1995–2023 Eric Smith, GPL-3.0-only). O módulo
82143a.mod foi copiado sem alterações; seu cabeçalho atribui Hewlett-Packard e
declara public domain. A fonte de caracteres do Nonpareil não foi copiada.
