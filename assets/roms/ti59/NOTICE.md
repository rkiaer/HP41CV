# Firmware TI-59

Os arquivos foram obtidos do diretório `roms/` de https://github.com/tinue/Calc-U-59,
commit `dc848c8455070f57f1859ac0290de2ad1090aee8`.

Os cabeçalhos originais identificam copyright Texas Instruments, 1977, e a
leitura pelo Datamath Calculator Museum. A Master Library é a imagem TMC0541.

Esses arquivos são firmware de terceiros, não coberto pela GPLv3 do núcleo
Calc-U-59 nem pela licença do código Rust deste projeto. O projeto de origem
também os identifica como inclusão separada, sem licença concedida por ele.

Os textos dos dumps foram preservados. O aplicativo os lê para construir a ROM,
as constantes e a biblioteca dentro da máquina emulada.


TMC0542.txt (Applied Statistics -2-) e TMC0543.txt (Investment -3-): dumps
originais do Datamath Calculator Museum, preservados sem alterações, obtidos de
https://github.com/tinue/TI-59-ROM/tree/5e40964f5e7bafaae722e055de8641afd5b56eac/dumps/modules
Os cabeçalhos identificam copyright Texas Instruments, 1977. A seleção de
biblioteca troca somente os 5000 bytes de ROM do módulo, sem recompilar ou
substituir o firmware de sistema.
