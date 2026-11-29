# Módulos e bibliotecas

Abra o menu do botão direito e escolha **Módulos e bibliotecas**.

Na HP-41CV, Math/Stat ocupa as páginas 8 e 9 da porta 1; Surveying ocupa a página A da porta 2. Financial Decisions Pac (Financeiro) ocupa a página C da porta 3. Os três podem permanecer conectados juntos. A impressora continua na página 6. Para localizar as funções, use CAT 2 ou chame-as por XEQ e ALPHA, como no aparelho original. Exemplo: com zero em X, XEQ COSH produz 1 usando o programa da ROM Math-1D.

Na TI-59, escolha Master Library, Estatística (Applied Statistics, módulo 2) ou Investimentos (Investment, módulo 3). Só uma biblioteca fica conectada por vez. As chamadas continuam pelas teclas Pgm, SBR e A–E, conforme as instruções de cada biblioteca. Pgm 01, SBR = chama a inicialização original. A seleção não substitui os programas nem os registradores de dados da RAM. Ao trocar, Pgm 00 e RST do firmware retornam à RAM e ao início, para não usar uma posição da biblioteca anterior.

Para trocar módulos, pare o programa e conclua qualquer argumento no teclado. O menu fica desabilitado durante execução, operação pendente ou suspensão por ponto de parada. Na HP, a troca aplica um ciclo ON/OFF original para atualizar o catálogo. As preferências de cada executável guardam a seleção para a próxima abertura.

## Listagem e depuração

Em F4, a caixa de origem permite consultar RAM ou ROM sem executar o programa. Na HP, selecione Math, Stat, Surveying ou Financeiro e use **Ir para programa…** para localizar um rótulo global. Na TI, selecione a biblioteca conectada e use **Ir para programa…** para localizar Pgm 01, Pgm 02 etc. Os endereços são os da biblioteca inteira. A tabela inicial aparece identificada como dados do diretório e não aceita pontos de parada. Os passos de ROM são de leitura: clique somente para marcar ou remover pontos de parada.

Durante a execução, a listagem acompanha automaticamente a origem real, inclusive chamadas da RAM para a ROM. Os pontos ficam separados por origem e endereço. A HP usa o início da instrução FOCAL em ROM; a TI usa o byte que será despachado, incluindo prefixos e argumentos. Executar continua e Avançar 1 suspende antes do próximo passo. As rotinas originais continuam no Nut/TMC0501 em Rust. A troca de módulos limpa os pontos para evitar marcas aplicadas a código diferente.

Na HP, esta seleção inicial inclui programas FOCAL; não apresenta a implementação em microcódigo do sistema como uma listagem de passos de usuário. Programas em arquivo continuam separados dos módulos: carregar um .hp41prog preserva os módulos conectados na sessão.

## Procedência

- HP: Math/Stat Pac (Math-1D e Stat-1B), Surveying Pac (Survey-1B), imagens MOD1 originais distribuídas no [V41](https://www.hpcalc.org/details/3696).
- TI: dumps TMC0542 e TMC0543 do Datamath Calculator Museum, preservados no [TI-59-ROM](https://github.com/tinue/TI-59-ROM/tree/5e40964f5e7bafaae722e055de8641afd5b56eac/dumps/modules).

Os cabeçalhos e avisos de origem das ROMs estão em assets/roms. As licenças dos emuladores não são atribuídas às imagens do firmware.


## Financial Decisions Pac na HP-41CV

Ative **Financeiro · porta 3** no menu de módulos. A ROM Finance-1D oferece MONEY,
NPV, IRR, MIRR, AMORT, SL, DB, SOYD, BOND e DAYS, acessíveis por CAT 2 ou XEQ/ALPHA.
Em F4, selecione Financeiro e use Ir para programa para localizar a rotina e marcar
pontos antes dos passos. A seleção fica salva, como os demais módulos.

Exemplo do [manual original, páginas 44–45](https://literature.hpcalc.org/community/hp41-pac-financial-en.pdf):
com o formato americano de datas (flag 28 ativa), XEQ ALPHA DAYS ALPHA apresenta CLR?.
R/S confirma a limpeza dos dados do programa. Em DATE1=?, digite 5.011975 e R/S;
em DATE2=?, digite 11.121980 e R/S. Em 365?, pressione R/S. Resultado: DAYS=2022.
No formato europeu, as datas são DD.MMYYYY. O programa exige pelo menos SIZE 018.
O teste repete a sequência pelas teclas originais e verifica os prompts e o resultado.
