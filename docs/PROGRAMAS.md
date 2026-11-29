# Programar pelas teclas

Não há editor de comandos próprio nem janela de programação. Use as teclas do painel.

## HP-41CV: elevar ao quadrado

Com a memória de programas vazia:

1. Pressione PRGM.
2. Pressione a tecla amarela e STO: aparece LBL. Digite 00.
3. Pressione ENTER e ×.
4. Pressione a tecla amarela e EEX para inserir RTN.
5. Pressione PRGM para sair.
6. Pressione a tecla amarela e RCL para GTO, depois ponto e 000.
7. Digite 3 e pressione R/S. Resultado: 9,0000 (o ponto ou vírgula depende da configuração).

SST avança pela listagem em PRGM. A tecla amarela seguida de SST faz BST.
A seta para trás apaga a instrução atual quando não há entrada numérica em andamento.
Uma instrução nova é inserida depois da posição atual.

Para nomear um programa, use LBL, ALPHA, o nome e ALPHA. Para executá-lo,
use XEQ, ALPHA, o nome e ALPHA. O teclado do PC permite digitar as letras
diretamente enquanto ALPHA está ativo; no mouse, use as legendas azuis.

Para chamar funções fora do painel, use XEQ, ALPHA, o nome e ALPHA.
Por exemplo, FACT calcula o fatorial; SIZE pede três dígitos para redistribuir memória.
STO/RCL pedem dois dígitos. A tecla amarela durante esse pedido seleciona IND.

## TI-59: elevar ao quadrado

Com a calculadora recém-ligada:

1. Pressione LRN.
2. Pressione x² e R/S.
3. Pressione LRN para sair.
4. Pressione RST.
5. Digite 2 e pressione R/S. Resultado: 4.

O programa é armazenado como códigos nativos 33 e 91 nas posições 000 e 001.
LRN e SST permitem verificar a listagem no próprio visor. BST volta um passo.

Para criar uma rotina chamada pela tecla A: LRN, 2nd, SBR (Lbl), A, x², R/S, LRN.
Digite um argumento e pressione A. O reconhecimento do rótulo e a execução
são feitos pela ROM, assim como INV SBR para retorno, GTO, flags e DSZ.

## Janela e arquivos

Arraste uma parte do gabinete fora das teclas para mover. O botão direito abre
zoom, sempre no topo, copiar visor, ligar/desligar e sair. Os painéis de registradores, impressora e programas são alternados por F2, F3 e F4,
ou pelo menu. Todos ficam acoplados à mesma janela: foco, movimento, minimizar
e fechar valem para a calculadora inteira. O desenho do gabinete mantém o tamanho
selecionado; a janela aumenta para acomodar os painéis.

F2 mostra os registradores da memória em tempo real, somente para leitura.

F3 mostra e conecta a impressora. Na TI, digite 5, 2nd e +/− (Prt): o papel
mostra o valor. O botão PRINT equivale ao botão da PC-100C; ADV avança papel.
Ative TRACE para acompanhar as operações.

Na HP, digite 2 e ENTER; use XEQ, ALPHA, PRX, ALPHA para imprimir X.
PRA imprime ALPHA, PRSTK imprime a pilha, e PRBUF descarrega o buffer.
Há seleção MAN/NORM/TRACE e botões PRINT/ADV. Os comandos passam pelo módulo
82143A original, não por uma cópia do visor. Recolher o papel não desconecta
o periférico; desmarque Conectada no painel para desconectar.

A saída textual é salva em `HP41CV.printer.txt` ou `TI59.printer.txt` ao lado
do executável. Colunas gráficas da HP aparecem no papel, mas não no arquivo de texto.

Para cartão de leitura, coloque os
bytes de um cartão em `TI59.card` e escolha Inserir cartão quando a máquina
solicitar. Para gravar, escolha Inserir cartão em branco; depois ejete pelo menu.
O conteúdo gravado substitui `TI59.card`. Esse arquivo é um cartão bruto do núcleo,
não uma listagem textual de programas.

## Salvar e carregar programas

Na calculadora, use Ctrl+S para salvar e Ctrl+O para carregar. As duas ações
também estão no menu do botão direito. O diálogo do Windows permite escolher
a pasta e o nome do arquivo; a pasta escolhida é lembrada por calculadora.

* HP-41CV: extensão `.hp41prog`. Guarda o conjunto inteiro de programas,
  atribuições USER, SIZE, flags e estado nativo de edição. A área de dados
  e a pilha são preservadas da sessão em que o arquivo é carregado, respeitando
  a capacidade do SIZE salvo.
* TI-59: extensão `.ti59prog`. Guarda todos os passos da partição de programas,
  inclusive zeros, rótulos e endereços absolutos, e a divisão entre programas
  e dados. O carregamento posiciona a máquina no passo 000, fora de LRN.

A calculadora precisa estar ligada, com o programa parado e sem teclas
pendentes. É possível salvar enquanto se edita em PRGM/LRN.

Antes de carregar, aparece uma janela de confirmação. Ela identifica o modelo,
a partição e os registradores com valores que deixarão de caber. Cancelar mantém
os programas atuais. Confirmar substitui o conjunto de programas; os registradores
que continuam disponíveis conservam seus valores. Ao reduzir a área de programas
na TI, os novos registradores de dados começam zerados.

Os arquivos são JSON com versão e verificação de integridade; os códigos nativos
permanecem intactos. Arquivos incompletos, alterados ou de outra calculadora são
recusados antes de mudar a memória. Para reabrir um arquivo, use Carregar programas
na calculadora correspondente.

## Listagem de programas (F4)

O painel lista o conteúdo nativo da memória. Na HP, mostra linhas FOCAL, rótulos,
números, textos ALPHA e END. Na TI, cada linha mantém o endereço absoluto e o
código original; durante uma chamada à biblioteca ou a um subprograma ROM,
o cabeçalho identifica a origem e o painel acompanha essa memória.

O passo atual fica em dourado, com uma seta. A opção Seguir passo atual desloca
a listagem quando o cursor muda; pode ser desmarcada para inspecionar outro trecho.
SST e BST continuam sendo as teclas da calculadora. A listagem só lê a memória;
a edição permanece em PRGM/LRN pelas teclas originais. Copiar listagem copia
o texto visível para a área de transferência.

A execução mantém a velocidade do núcleo. Instruções concluídas entre dois
quadros de tela podem não aparecer individualmente; o destaque corresponde
ao ponteiro observado, sem inserir pausas artificiais no programa.

## Controles de execução no painel

O painel F4 tem quatro botões:

* Executar envia R/S no cursor atual. Depois de uma pausa, retoma dali.
* Pausar envia R/S e conserva a posição e o estado do programa.
* Parar interrompe com R/S e volta ao início: GTO .000 na HP, RST na TI.
  Mantém o programa e os valores calculados. Na HP, sai de ALPHA se necessário
  para poder digitar a sequência GTO .000.
* Avançar 1 envia SST. Na TI, um desvio com argumento pode exigir mais de um
  SST para ler o endereço, exatamente como na tecla física. O botão continua
  disponível nessas etapas da leitura do programa.

Saia de PRGM/LRN para usar os controles. Prefixos e argumentos digitados
manualmente também precisam ser concluídos primeiro. O texto abaixo dos botões
mostra se a máquina está parada, executando, em pausa ou terminando um comando.
Os botões ficam temporariamente desabilitados enquanto uma sequência de teclas
está sendo processada.

Pausar não congela o processador: o firmware continua recebendo R/S até conseguir
interromper. Uma função longa ou um periférico pode demorar a consultar o teclado,
como na calculadora original. O núcleo continua executando durante essa espera.


Pontos de parada: clique em uma linha de F4 para marcar ou remover. A execução fica suspensa exatamente antes do passo, com os processadores, a memória, a fila do teclado e os periféricos preservados. Executar continua do mesmo ponto; Avançar 1 deixa a ROM executar o passo atual e suspende no próximo despacho (ou termina, se o programa chegar ao fim). O passo seguinte depende dos saltos e testes reais da ROM. Na TI, cada byte listado, incluindo prefixos e argumentos, continua sendo um passo; na HP, entradas numéricas e argumentos agrupados na listagem formam uma instrução. R/S e SST na calculadora também continuam ou avançam quando o depurador está suspenso. Para editar, primeiro use Parar. Sem suspensão, os controles e as teclas continuam executando as sequências originais. As marcas são da sessão e são limpas ao editar/carregar programas.

Em F2, Decimal mostra os valores numéricos BCD da pilha/memória; Hexadecimal mostra seus nibbles brutos, com largura fixa e prefixo 0x. Registradores internos do processador são inteiros sem sinal nas duas bases, pois seu conteúdo não tem sempre o formato de um número da calculadora. Dados não numéricos continuam identificados como HEX na visualização decimal. A seleção é salva nas preferências de cada calculadora; mudar a base não modifica a máquina.
