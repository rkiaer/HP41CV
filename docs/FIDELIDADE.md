# Fidelidade e validação

## Aplicativos

HP41CV e TI59 são executáveis separados, com uma janela nativa por calculadora.
Os painéis F2 (registradores), F3 (impressora) e F4 (programas) ocupam áreas
acopladas ao lado do gabinete, sem criar outros viewports. O gabinete mantém
a escala; a área total da janela acompanha os painéis habilitados.
As dimensões de referência são 79 × 144 mm e 81 × 162 mm; 100% usa 96/25,4 pontos
lógicos por mm. Centímetros reais dependem da escala e calibração do monitor.

## HP-41CV

O aplicativo executa a ROM GFF, com processador Nut e controlador LCD Coconut
implementados em Rust. A matriz física recebe as 39 teclas. Matemática BCD,
ALPHA, flags, ASN/USER, catálogo, memória, compactação e programação são
responsabilidade do firmware. O visor desenha diretamente os mapas de segmentos
e anunciadores emitidos pelo controlador. A RAM completa é persistida.

O núcleo comportamental em `src/hp41.rs` permanece como referência e tem testes
próprios; ele não é o núcleo usado por HP41CV.exe.

Os cinco testes de `tests/nut_rom.rs` verificam inicialização, aritmética RPN,
28 sequências matemáticas por teclas, capacidade CV, fila de entrada e um programa
gravado com LBL/ENTER/×/RTN, executado por R/S e restaurado da RAM serializada.
Os vetores D-R e %CH continuam cobertos somente pelo núcleo de referência.

O módulo 82143A na página 6 e seu periférico NPIC/Helios foram acrescentados.
Não há HP-IL, leitor de códigos de barras ou leitor de cartões HP conectados. Não foi feita comparação exaustiva de todas as instruções
do processador nem campanha de medições com uma calculadora física.

## TI-59

As 45 teclas chegam à matriz do TMC0501 portado do Calc-U-59 para Rust.
Não há chamadas FFI, biblioteca C++ ou build.rs na compilação do aplicativo. As ROMs de sistema,
constantes e Master Library tratam funções secundárias, INV, matemática BCD,
partição de memória, edição, programação, flags, DSZ e subrotinas.
O visor mantém as 12 posições físicas, pontuação e piscar. Desligar limpa a RAM.

Os testes verificam 16 sequências matemáticas, códigos nativos gravados em LRN,
execução, rótulos por 2nd/SBR, INV, fila de teclado, partição inicial e desligamento.
A impressora PC-100C tem janela de papel, conexão, TRACE, PRINT e ADV.
Prt e Adv continuam acessíveis pelas teclas originais. Uma leitura/gravação
completa de cartão e os 25 programas da Master Library ainda não têm regressão
local completa. A velocidade e a persistência visual dos LEDs não foram calibradas
fisicamente. A impressão usa os caracteres enviados pela ROM; não simula o
aquecimento e desgaste dos pontos do papel térmico.

## Registradores e impressoras

F2 abre um painel acoplado seguindo o padrão de conteúdo da HP-12C: pilha T/Z/Y/X/LSTx,
flags e memória dinâmica da HP; RAM compartilhada e registradores internos
hexadecimais da TI. Valores de dados são formatados a partir dos dígitos BCD,
sem conversão intermediária em f64. A inspeção não executa teclas nem modifica a CPU.

Na HP, PRX, PRA, PRBUF, ACCOL e demais comandos são executados pela ROM 82143A;
o periférico recebe os bytes via SELPF 9. A janela representa texto, justificação,
modo largo e colunas gráficas de 168 pontos. O texto usa uma fonte monoespaçada
do aplicativo, sem alegação de reproduzir o desenho térmico de cada caractere.
Os testes verificam PRX, PRA, ACCOL/PRBUF, PRINT e modo NORM pelo caminho do firmware.
Na TI, os testes verificam Prt, PRINT e ADV e o conteúdo do papel.

## Comparação do porte TI com C++

`tests/ti_rust_trace.rs` reproduz uma referência congelada de 1.056 checkpoints
gerados pelo núcleo C++ antes da troca: 986.308 instruções adicionais à
inicialização. Cada checkpoint compara controles e hash dos registradores A–E,
barramento Sout, SCOM e os 120 registradores de RAM. As sequências incluem
matemática, programação, armazenamento, matriz de teclado e impressora conectada.
A referência é um arquivo JSON; os testes e a compilação não executam C++.
A comparação cobre essas sequências, não constitui prova exaustiva do processador.

## Fontes e testes

Os valores esperados são identidades matemáticas e exemplos de uso, sem medições
inventadas em aparelhos físicos. Testes de ROM inserem programas pelas teclas;
não escrevem instruções diretamente na memória.

* HP Nut/LCD: https://emulators.org/emulator/hp41c/src/hp41-nut.js
* ROM GFF e matriz: https://github.com/brouhaha/nonpareil/tree/main/ncd/41c
* Núcleo TI: https://github.com/tinue/Calc-U-59
* Manual HP-41CV: https://literature.hpcalc.org/community/hp41cv-om-en.pdf
* Material TI-59: https://ti58c.phweb.me/download/archives/How_to_Use_TI-59.pdf

## Arquivos de programas

`src/program_file.rs` salva códigos nativos, sem passagem pelo interpretador
comportamental. Na HP, a organização da RAM, os ponteiros, flags e atribuições
USER vêm da imagem Nut; os dados e a pilha atuais são preservados no carregamento,
com remapeamento por R00/R01… quando SIZE muda. Na TI, cada passo mantém os dois
dígitos BCD e a partição original; SCOM[9]/SCOM[13] recebem a partição e o cache
SCOM[10] é invalidado. RST é executado pela ROM após carregar.

Os testes em `tests/program_files.rs` cobrem gravação por teclas, execução após
restauração, rótulos ALPHA e TI, salvar em PRGM, preservação de pilha e dados,
SIZE/partição diferentes, aviso de registradores afetados, gravação e substituição
do arquivo no disco, rejeição de versão, corrupção, modelo incorreto e teclado
pendente. O seletor de arquivos e a confirmação são verificados no Windows.

## Listagem e cursor nativos

`src/program_listing.rs` decodifica os bytes FOCAL da RAM HP da cortina R00
até o END inferior. Não usa o codec RAW comportamental do núcleo de referência,
que tem diferenças conhecidas em relação aos códigos físicos. O ponteiro vem
dos quatro nibbles inferiores de RAM[12] (registrador b). Em PRGM, a ROM indica
o byte anterior à instrução; durante RUN e PSE, o byte consumido pertence à
instrução em execução. PSE é identificado pelo flag 54.

Na TI, SCOM[0][4..7] fornece passo/registrador e SCOM[0][3] identifica RAM,
biblioteca ou subprograma ROM. O observador lê o contador no despacho 0x0837
e o endereço de biblioteca na leitura 0x082F. A observação não altera registradores,
flags, memória ou tempo do processador; a referência C++ continua sendo testada.

Os testes verificam decodificação, memória inalterada pela inspeção, SST/BST,
destaque em PSE e despacho dos passos TI durante execução. A geometria dos
painéis é verificada para as oito combinações de visibilidade; só existe um
viewport de aplicação. A listagem amostra o estado por quadro e não desacelera
o firmware para mostrar instruções que executam entre quadros.

Referências de formato e ponteiros:
* [Inside the HP-41](https://literature.hpcalc.org/community/hp41-inside.pdf), programa e registrador b.
* [Synthetic Quick Reference Guide](https://literature.hpcalc.org/community/hp41-synthetic-qrg.pdf), tabela de instruções.
* ROM TI-59 comentada do Calc-U-59, em references/calc-u-59/rom/TI59-commented.asm, 0837 e 08B1.

## Controles de execução

`src/execution.rs` descreve comandos e estados do painel. As máquinas transformam
os pedidos em pressões e liberações de teclas físicas. Nenhum comando do painel
escreve contador de programa, flags, pilha ou instruções diretamente na memória.
Executar e Pausar usam R/S, Avançar usa SST, e Parar acrescenta GTO .000 ou RST.
A pausa conserva o estado do interpretador e de suas subrotinas.

R/S tem prioridade na fila TI durante RUN; aguardar a varredura ociosa antes de
entregá-lo impediria a interrupção. Os pedidos do painel mantêm R/S pressionado
até o firmware aceitar a parada, respeitando também a duração mínima da tecla.
Não há congelamento da CPU ou limite artificial de passos para implementar pausa.

Os testes `tests/execution_controls.rs` verificam SST, pausa e retomada em laços,
retorno ao início, preservação de valores e programa, bloqueio em PRGM/LRN,
condicionais HP, argumentos de GTO na TI e parada de programa HP que ativou ALPHA.
O avanço TI mantém o comportamento de SST em operandos; não injeta um salto
diretamente no contador.


Pontos de parada: clique em uma linha de F4 para marcar ou remover. A execução fica suspensa exatamente antes do passo, com os processadores, a memória, a fila do teclado e os periféricos preservados. Executar continua do mesmo ponto; Avançar 1 deixa a ROM executar o passo atual e suspende no próximo despacho (ou termina, se o programa chegar ao fim). O passo seguinte depende dos saltos e testes reais da ROM. Na TI, cada byte listado, incluindo prefixos e argumentos, continua sendo um passo; na HP, entradas numéricas e argumentos agrupados na listagem formam uma instrução. R/S e SST na calculadora também continuam ou avançam quando o depurador está suspenso. Para editar, primeiro use Parar. Sem suspensão, os controles e as teclas continuam executando as sequências originais. As marcas são da sessão e são limpas ao editar/carregar programas.

Em F2, Decimal mostra os valores numéricos BCD da pilha/memória; Hexadecimal mostra seus nibbles brutos, com largura fixa e prefixo 0x. Registradores internos do processador são inteiros sem sinal nas duas bases, pois seu conteúdo não tem sempre o formato de um número da calculadora. Dados não numéricos continuam identificados como HEX na visualização decimal. A seleção é salva nas preferências de cada calculadora; mudar a base não modifica a máquina.

O depurador observa o XCUTE da ROM HP GFF em 0x015B (0533 octal), após a busca do byte e antes de decodificar a operação, com o interpretador em execução e endereço RAM correspondente ao início da linha. Referência: [listagem VASM GFF, XCUTE](https://literature.hpcalc.org/community/hp41-vasm-gff-remake.pdf). Na TI-59, observa STEP_DISPATCH em 0x0837 nas origens RAM, biblioteca e subprograma ROM; a biblioteca usa o endereço capturado na busca em 0x082F. A suspensão ocorre antes de chamar cycle/step, sem reescrever PC, flags ou registradores. O avanço consome o despacho corrente uma única vez, inclusive em saltos para o mesmo endereço.


Módulos: a HP mapeia os words originais MOD1 em 0x8000/0x9000 (Math/Stat) e 0xA000 (Surveying). A tabela FAT delimita o conteúdo FOCAL apresentado na listagem. XCUTE em 0x015B também observa o endereço ROM de R12 quando S10 está ativo, suspendendo antes do passo, com origem distinta da RAM. Na TI, o seletor substitui somente a ROM da biblioteca. Os pontos usam o endereço capturado em LIB.IN/STEP_DISPATCH e são limpos na troca. Há testes de execução de COSH, suspensão/avanço em Math e Surveying, seleção das bibliotecas preservando RAM, chamadas Pgm/SBR e suspensão/avanço nas duas bibliotecas TI. Consulte docs/MODULOS.md e os avisos das imagens.


Financial Decisions Pac: Finance-1D original (ROM ID 4) na página C, porta 3,
com coexistência de Math/Stat, Surveying e impressora. Testes verificam catálogo,
persistência e suspensão/avanço antes de MONEY, além da sequência DAYS do manual:
01/05/1975 a 12/11/1980, calendário real, resultado 2022 dias. O fim da listagem
FOCAL é limitado pelo END após a última entrada FAT, excluindo o rodapé da ROM.


Manual integrado: F1 e a entrada Manual ilustrado no menu materializam o HTML
embutido do modelo e o abrem no navegador padrão, seguindo o projeto HP-12C.
São páginas autocontidas, com SVG a partir da skin, descrições das 39/45 teclas,
busca, sumário e impressão. Não usam fotos, fontes remotas ou scripts externos.
Os testes validam os mapas, as âncoras internas e a extração por modelo. O mapa
é somente de consulta e não altera a máquina em execução. F1 ignora repetição
automática da tecla para não abrir várias abas ao mantê-la pressionada.
