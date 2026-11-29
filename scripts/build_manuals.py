"""Gera os dois manuais HTML autocontidos a partir das skins e deste conteúdo.

Execute: python scripts/build_manuals.py
Não usa rede, fotografias, fontes externas ou bibliotecas adicionais.
"""
from pathlib import Path
import html
import json
from module_guides import HP_GUIDE, TI_GUIDE

ROOT = Path(__file__).resolve().parents[1]


def esc(value):
    return html.escape(str(value), quote=True)


FUNCTIONS = {
    "ON": "Liga ou desliga a calculadora. A HP mantém sua memória contínua; desligar a TI limpa sua RAM.",
    "USER": "Alterna o teclado USER da HP, que utiliza as atribuições feitas por ASN.",
    "PRGM": "Entra ou sai da edição de programas FOCAL. As teclas passam a gravar instruções na memória.",
    "ALPHA": "Alterna a entrada alfanumérica. Na HP, use as letras azuis ou digite pelo teclado do PC enquanto ALPHA estiver ativo.",
    "Σ+": "Acumula a observação atual nos registradores estatísticos. Os cálculos seguintes usam os acumuladores da calculadora.",
    "Σ−": "Retira uma observação dos acumuladores estatísticos; use para corrigir uma entrada.",
    "1/x": "Calcula o recíproco do valor apresentado. Zero não possui recíproco.",
    "y^x": "Eleva a base y ao expoente x. Na HP, entre com a base, ENTER, o expoente e esta função; na TI, use base, função, expoente, =.",
    "√x": "Calcula a raiz quadrada do valor apresentado.",
    "x^2": "Eleva o valor apresentado ao quadrado.",
    "LOG": "Calcula o logaritmo na base 10 de um argumento positivo.",
    "10^x": "Calcula 10 elevado ao valor apresentado.",
    "LN": "Calcula o logaritmo natural de um argumento positivo.",
    "lnx": "Calcula o logaritmo natural. Na TI, INV seguido de lnx calcula a função exponencial inversa.",
    "log": "Calcula o logaritmo decimal na TI; é a função secundária de lnx.",
    "e^x": "Calcula a exponencial natural do valor apresentado.",
    "x⇄y": "Troca os conteúdos de X e Y na pilha RPN, sem fazer uma operação aritmética.",
    "R↓": "Rola a pilha RPN para baixo, permitindo consultar ou reorganizar seus valores.",
    "CLΣ": "Limpa os acumuladores estatísticos. Faça isso antes de iniciar uma nova amostra independente.",
    "%": "Calcula uma porcentagem usando X como percentual e Y como base na HP.",
    "SIN": "Calcula o seno usando a unidade angular selecionada.",
    "COS": "Calcula o cosseno usando a unidade angular selecionada.",
    "TAN": "Calcula a tangente usando a unidade angular selecionada.",
    "sin": "Calcula o seno na TI, usando Deg, Rad ou Grad conforme a seleção atual.",
    "cos": "Calcula o cosseno na TI, usando a unidade angular atual.",
    "tan": "Calcula a tangente na TI, usando a unidade angular atual.",
    "SIN^-1": "Calcula o arco seno; o ângulo resultante usa a unidade angular selecionada.",
    "COS^-1": "Calcula o arco cosseno; o ângulo resultante usa a unidade angular selecionada.",
    "TAN^-1": "Calcula o arco tangente; o ângulo resultante usa a unidade angular selecionada.",
    "XEQ": "Executa um rótulo ou uma função. Para um nome, pressione XEQ, ALPHA, digite o nome e finalize com ALPHA.",
    "ASN": "Atribui uma função ou programa a uma tecla USER. Informe o nome solicitado e a tecla de destino pelo procedimento da HP.",
    "STO": "Armazena o valor apresentado no registrador indicado. Para R00, use STO, 0, 0.",
    "RCL": "Recupera o conteúdo do registrador indicado. Para R00, use RCL, 0, 0.",
    "LBL": "Insere um rótulo na programação HP. Use dois dígitos para um rótulo numérico ou ALPHA para um nome global.",
    "GTO": "Desvia para um endereço ou rótulo, conforme o modelo e o argumento informado. Na HP, GTO .000 retorna ao início do programa atual.",
    "SST": "Avança um passo. Em edição, percorre a memória; fora da edição, executa pelo firmware. Quando o depurador está suspenso, avança até o próximo despacho.",
    "BST": "Volta uma posição na consulta ou edição do programa; não desfaz cálculos já executados.",
    "ENTER ↑": "Separa números na entrada RPN e duplica X na pilha. Não é uma tecla de resultado como = na TI.",
    "CATALOG": "Consulta os catálogos da HP: CAT 1 para programas, CAT 2 para extensões e CAT 3 para funções internas.",
    "CHS": "Inverte o sinal do número ou do expoente que está sendo digitado.",
    "ISG": "Incrementa o contador de laço e pode saltar a instrução seguinte. O registrador e o formato do contador determinam o limite e o incremento.",
    "EEX": "Inicia a entrada do expoente decimal. Exemplo: 1, EEX, 3 representa 1000.",
    "RTN": "Retorna de uma subrotina HP. Sem uma chamada pendente, encerra a execução do programa.",
    "←": "Apaga o último caractere durante uma entrada. Na edição de programas HP, pode apagar a instrução da posição atual.",
    "CLx/A": "Limpa X ou o conteúdo ALPHA, conforme o modo da HP.",
    "−": "Subtrai: Y − X na HP; operador de subtração de uma expressão na TI.",
    "+": "Soma: Y + X na HP; operador de adição de uma expressão na TI.",
    "×": "Multiplica: Y × X na HP; operador de multiplicação de uma expressão na TI.",
    "÷": "Divide: Y ÷ X na HP; operador de divisão de uma expressão na TI.",
    "x=y ?": "Testa se X é igual a Y. Em um programa HP, se o teste for falso, a próxima instrução é saltada.",
    "x≤y ?": "Testa se X é menor ou igual a Y; um resultado falso salta a instrução seguinte do programa HP.",
    "x>y ?": "Testa se X é maior que Y; um resultado falso salta a instrução seguinte do programa HP.",
    "x=0 ?": "Testa se X é zero; um resultado falso salta a instrução seguinte do programa HP.",
    "SF": "Ativa o flag HP indicado pelos dois dígitos seguintes.",
    "CF": "Desativa o flag HP indicado pelos dois dígitos seguintes.",
    "FS?": "Testa se o flag HP está ativo. Em programa, o resultado determina se a instrução seguinte será executada ou saltada.",
    "BEEP": "Solicita o sinal sonoro à ROM. A reprodução de áudio não é um recurso documentado deste aplicativo.",
    "P→R": "Converte coordenadas polares em retangulares, usando o par de valores e a unidade angular da calculadora.",
    "R→P": "Converte coordenadas retangulares em polares.",
    "FIX": "Seleciona apresentação decimal fixa. O argumento determina as casas exibidas; a apresentação não equivale a arredondar a memória.",
    "SCI": "Seleciona apresentação científica na HP, com o número de casas solicitado.",
    "ENG": "Seleciona apresentação de engenharia na HP, com expoentes múltiplos de três.",
    "π": "Introduz a constante pi.",
    "LAST x": "Recupera o valor guardado em LAST X pela última operação que atualizou esse registrador.",
    "VIEW": "Exibe o conteúdo do registrador solicitado na HP, sem usar RCL para colocá-lo em X.",
    "R/S": "Inicia ou interrompe a execução. Em uma pergunta do programa, confirma a entrada. Na pausa exata do depurador, continua a partir da instrução suspensa.",
    "2nd": "Seleciona a legenda secundária da próxima tecla na TI. O prefixo é tratado pela ROM.",
    "INV": "Seleciona a variante inversa de funções da TI que a possuem. Não equivale a trocar o sinal do número.",
    "CE": "Limpa a entrada atual da TI; permite corrigir um número durante um cálculo.",
    "CP": "Limpa a área de programas da TI. Use somente quando quiser descartar a programação gravada.",
    "CLR": "Limpa o cálculo/entrada da TI, conforme o estado atual. Não é a ação de carregar um arquivo nem a de limpar o papel.",
    "LRN": "Entra ou sai do modo Learn da TI. As teclas passam a gravar códigos nativos na memória de programas.",
    "Pgm": "Seleciona um programa da biblioteca conectada para uma chamada pelas teclas originais. Pgm 00 seleciona a RAM.",
    "x⇄t": "Troca o valor apresentado com o registrador t da TI, usado também nas comparações programadas.",
    "Ins": "Insere uma posição na edição de programas TI; as instruções seguintes são deslocadas.",
    "CMs": "Limpa os registradores de memória da TI pelo firmware.",
    "Exc": "Troca o valor apresentado com o registrador indicado na TI.",
    "SUM": "Soma o valor apresentado ao registrador indicado, sem substituir essa soma por uma expressão digitada.",
    "Prd": "Multiplica o registrador indicado pelo valor apresentado na TI.",
    "Ind": "Seleciona endereçamento indireto na TI para uma operação que aceita esse modo.",
    "Del": "Remove uma posição na edição TI e desloca as instruções seguintes.",
    "EE": "Inicia a entrada de um expoente decimal na TI.",
    "Eng": "Seleciona o formato de engenharia da TI, com expoentes múltiplos de três.",
    "(": "Abre um agrupamento na expressão algébrica da TI.",
    ")": "Fecha um agrupamento na expressão algébrica da TI.",
    "Fix": "Seleciona a quantidade de casas decimais apresentada pela TI.",
    "Int": "Obtém a parte inteira do número na TI.",
    "|x|": "Calcula o valor absoluto, retirando o sinal negativo.",
    "Pause": "Insere ou executa uma pausa temporizada da TI. É diferente de suspender a CPU em um ponto de parada.",
    "x=t": "Comparação programada entre o valor apresentado e t. A sequência inclui o destino exigido pela TI.",
    "x≥t": "Comparação programada de maior ou igual entre o valor apresentado e t, com desvio conforme o argumento.",
    "Nop": "Instrução sem operação útil; ocupa uma posição de programa TI.",
    "Op": "Solicita uma operação especial da TI. O código numérico seguinte seleciona a operação.",
    "Deg": "Seleciona graus sexagesimais para funções trigonométricas na TI.",
    "Rad": "Seleciona radianos para funções trigonométricas na TI.",
    "Grad": "Seleciona grados: uma volta completa corresponde a 400 grados.",
    "SBR": "Chama uma subrotina TI. INV, SBR faz o retorno correspondente.",
    "Lbl": "Grava um rótulo TI: em LRN, use 2nd, SBR e a tecla ou identificação do rótulo.",
    "x̄": "Calcula a média a partir dos acumuladores estatísticos da TI.",
    "RST": "Reposiciona a TI no início do programa sem apagar seus passos.",
    "St flg": "Define o estado de um flag programável da TI, conforme o argumento e o prefixo INV.",
    "If flg": "Testa um flag da TI em uma sequência de desvio programado.",
    "D.MS": "Converte a representação angular entre decimal e graus/minutos/segundos, conforme o prefixo INV.",
    "Write": "Grava programas ou dados pelo leitor de cartões TI, conforme a sequência original e o cartão virtual inserido.",
    "Dsz": "Decrementa o contador indicado e decide o desvio pelo teste de zero, conforme a sequência programada.",
    "Adv": "Avança o papel da impressora TI conectada.",
    "Prt": "Imprime o valor pela PC-100C conectada; na TI, use 2nd e +/−.",
    "List": "Solicita uma listagem à impressora TI, usando o procedimento e os argumentos da ROM.",
    "+/−": "Inverte o sinal da entrada ou do expoente na TI.",
    "=": "Conclui a expressão algébrica na TI. A HP-41CV utiliza ENTER e operadores RPN em seu lugar.",
    "·": "Introduz o separador decimal na entrada de números.",
}


def description(name, hp):
    if name.isdigit():
        return f"Introduz o dígito {name}; também fornece argumentos numéricos de registradores, rótulos e funções."
    if name in ["A", "B", "C", "D", "E", "A′", "B′", "C′", "D′", "E′"] and not hp:
        return f"Chama a rotina identificada por {name}, no programa ou biblioteca selecionados. As funções dessa tecla dependem do programa carregado."
    if not name:
        return "Tecla amarela: seleciona a função impressa em amarelo da próxima tecla HP."
    return FUNCTIONS[name]  # Uma legenda nova exige uma descrição, sem texto substituto.


COMMON = [
    ("comece", "Comece por aqui", """
<p>Este é o manual do aplicativo em Rust. Ele reúne o uso da calculadora, exemplos pelas teclas e os recursos de inspeção do emulador. A matemática e os programas são executados pela ROM original.</p>
<p>Abra o manual por <kbd>F1</kbd> ou pelo botão direito, <strong>Manual ilustrado (F1)</strong>. O conteúdo está embutido no executável e abre no navegador padrão. A leitura, a busca e o mapa de teclas funcionam sem internet; somente os links das fontes externas precisam de conexão.</p>
<div class="note">O mapa abaixo é uma consulta: clicar nele explica uma tecla, mas não envia comandos à calculadora aberta. Os exemplos devem ser digitados no aplicativo.</div>
<p>Arraste o gabinete fora das teclas para mover a calculadora. O botão direito abre zoom, sempre no topo, ajustes do visor, módulos e arquivos. Os painéis F2, F3 e F4 pertencem à mesma janela da calculadora e acompanham seu movimento e foco.</p>
"""),
    ("atalhos", "Teclado do PC e visor", """
<table><thead><tr><th>Atalho</th><th>Ação</th></tr></thead><tbody>
<tr><td>F1</td><td>Abrir este manual.</td></tr><tr><td>F2</td><td>Mostrar ou recolher os registradores.</td></tr>
<tr><td>F3</td><td>Mostrar o painel da impressora; confira a opção Conectada.</td></tr><tr><td>F4</td><td>Mostrar ou recolher os programas.</td></tr>
<tr><td>Ctrl+S / Ctrl+O</td><td>Salvar / carregar programas.</td></tr><tr><td>Espaço</td><td>R/S: executar, interromper ou responder a um programa.</td></tr>
<tr><td>Seta para baixo / cima</td><td>SST / BST.</td></tr><tr><td>Enter</td><td>ENTER na HP; = na TI.</td></tr>
<tr><td>Backspace</td><td>Seta de apagamento na HP; CE na TI.</td></tr><tr><td>Esc</td><td>Cancelamento pela tecla de apagamento na HP; CLR na TI.</td></tr>
<tr><td>F / P / S / R / E / C</td><td>Tecla amarela ou 2nd / PRGM ou LRN / STO / RCL / EEX ou EE / troca de sinal. Na HP com ALPHA ativo, as letras são texto.</td></tr>
<tr><td>Ctrl+Q</td><td>Fechar o aplicativo.</td></tr></tbody></table>
<p>Números, ponto ou vírgula decimal, +, −, *, / e os demais operadores disponíveis podem ser digitados pelo PC. Use o mouse para as teclas sem atalho. Na HP, <kbd>A</kbd> alterna ALPHA quando ele está desativado; com ALPHA ativo, as letras são inseridas, e o botão ALPHA do painel encerra a entrada.</p>
<h3>Legibilidade</h3><p>O menu <strong>Visor em negrito</strong> engrossa os segmentos. O controle de intensidade vai de 20% a 150%; 100% é o padrão. A roda do mouse sobre o vidro aumenta ou diminui a intensidade em incrementos de 5 pontos percentuais. Fora do visor, ela não ajusta a intensidade. As preferências são salvas separadamente para cada calculadora.</p>
"""),
    ("arquivos", "Salvar, carregar e preservar programas", """
<p>Use Ctrl+S para salvar o conjunto de programas e Ctrl+O para carregar. Escolha a pasta e o nome no diálogo do Windows. A pasta usada fica lembrada por calculadora. Antes da operação, ligue a máquina, pare a execução e termine as entradas pendentes. A suspensão exata do depurador precisa ser encerrada pelo controle Parar antes de salvar ou carregar.</p>
<p>O carregamento apresenta uma confirmação com a partição e os registradores que deixarão de caber. Confirmar substitui os programas atuais. Cancelar conserva a memória. Os registradores de dados que continuam disponíveis são preservados; memória recém-devolvida aos dados na TI começa zerada.</p>
<p>Os arquivos têm formato próprio, versão e verificação de integridade. Não edite seu conteúdo como um editor de programas. Para alterar um programa, use PRGM/LRN e as teclas originais, e salve novamente. Arquivos incompletos, alterados ou pertencentes ao outro modelo são recusados.</p>
"""),
    ("depurar", "Listagem, execução e pontos de parada", """
<p>Abra F4. A seta dourada indica o passo observado. <strong>Seguir passo atual</strong> mantém esse passo na área de leitura. Desmarque para consultar outro trecho. <strong>Copiar listagem</strong> copia o conteúdo listado para a área de transferência. A edição continua pelas teclas; clicar no texto não altera o programa.</p>
<table><thead><tr><th>Controle</th><th>Comportamento</th></tr></thead><tbody>
<tr><td>Executar</td><td>Em parada normal, envia R/S no cursor real. Em um ponto de parada, libera a execução preservando exatamente o estado suspenso.</td></tr>
<tr><td>Pausar</td><td>Envia R/S e espera a ROM aceitar a interrupção. Uma operação longa pode terminar antes dessa pausa.</td></tr>
<tr><td>Parar</td><td>Interrompe pelo procedimento nativo e retorna ao início: GTO .000 na HP, RST na TI. Não apaga o programa.</td></tr>
<tr><td>Avançar 1</td><td>Em parada normal, usa SST. No depurador suspenso, deixa a ROM executar até o próximo despacho, respeitando saltos e testes.</td></tr></tbody></table>
<h3>Pausa exatamente antes do passo</h3><ol><li>Clique em um passo executável para marcar o ponto vermelho.</li><li>Execute pelo painel ou pelas teclas originais.</li><li>Ao chegar ao ponto, o processador fica suspenso antes da instrução. Abra F2 para inspecionar os registradores.</li><li>Use Executar para continuar ou Avançar 1 para executar o passo atual e parar no seguinte.</li></ol>
<p>Pausar por R/S e parar em um ponto vermelho têm comportamentos distintos: o ponto vermelho suspende a CPU no limite da instrução, sem mudar registradores ou contador. O avanço pode chegar a um rótulo distante por causa de um desvio. Se o programa terminar, a máquina volta à parada normal.</p>
<p>Durante a suspensão exata, R/S também continua e SST também avança. Para editar, use Parar primeiro. As marcas pertencem à sessão e são limpas ao editar/carregar programas ou trocar módulos. Limpar pontos remove as marcas, mas não retoma sozinho um processador já suspenso.</p>
<h3>Programas em ROM</h3><p>A caixa de origem consulta RAM ou ROM sem reposicionar a calculadora. Escolher uma rotina em <strong>Ir para programa…</strong> somente desloca a listagem: para chamá-la, use XEQ na HP ou Pgm/SBR na TI. Durante uma execução, a listagem acompanha a origem real. Pontos em ROM também suspendem antes do passo.</p>
"""),
    ("registradores", "Inspecionar registradores em F2", """
<p>O painel lê a memória real sem executar RCL nem modificar o cálculo. Na HP, mostra pilha, LAST X, registradores internos, flags e dados. Na TI, mostra registradores internos, estado e dados disponíveis na partição atual. Uma posição ocupada por programa é identificada como programa.</p>
<p>Escolha <strong>Decimal</strong> ou <strong>Hexadecimal</strong>. Decimal interpreta os números BCD de dados/pilha. Os registradores internos são apresentados como inteiros sem sinal, porque nem sempre contêm um número da calculadora. Hexadecimal mostra os nibbles brutos com prefixo 0x e largura fixa. Conteúdo sem representação numérica BCD continua identificado em hexadecimal na visão decimal.</p>
<p>A base selecionada fica salva por calculadora. Alterar a visualização não converte nem regrava os valores. Para comparar estados antes e depois de uma instrução, mantenha F2 e F4 abertos e use um ponto de parada com Avançar 1.</p>
"""),
    ("problemas", "Quando algo não acontece como esperado", """
<dl><dt>Executar ou Avançar estão desabilitados.</dt><dd>Saia de PRGM/LRN, conclua o número do registrador, o rótulo ou outro argumento e aguarde a sequência anterior terminar. Na HP, saia de ALPHA quando não houver uma pergunta de programa em andamento.</dd>
<dt>A rotina da ROM está na tela, mas Executar roda outro trecho.</dt><dd>A origem da listagem é uma consulta. Chame a rotina pelas teclas originais; o botão Executar usa o cursor real, não a linha consultada.</dd>
<dt>Não consigo trocar um módulo.</dt><dd>Encerre a execução e a suspensão do depurador com Parar e termine os prefixos no teclado. A troca fica bloqueada enquanto o código está em uso.</dd>
<dt>O papel está vazio.</dt><dd>Abra F3, ative Conectada e use PRINT ou o comando de impressão do modelo. Apenas mostrar o painel não garante que um programa tenha enviado caracteres.</dd>
<dt>O programa parece pular uma linha ao avançar.</dt><dd>Testes condicionais e desvios mudam o próximo endereço. A listagem acompanha essa decisão da ROM; BST não desfaz a execução.</dd>
<dt>O arquivo não carrega.</dt><dd>Confira o modelo, a extensão e a integridade. Não renomeie um arquivo da outra calculadora para tentar convertê-lo.</dd></dl>
"""),
]

HP = [
    ("calcular", "Calcular com a pilha RPN", """
<p>A HP-41CV recebe os operandos antes do operador. X é o número apresentado; Y fica logo acima, seguido de Z e T. ENTER separa as entradas. Em uma operação binária, a ROM usa Y e X e coloca o resultado em X.</p>
<div class="example"><h3>Somar e multiplicar</h3><p><kbd>2</kbd> <kbd>ENTER</kbd> <kbd>3</kbd> <kbd>+</kbd> → <samp>5</samp></p><p>Para (2 + 3) × 4, continue com <kbd>4</kbd> <kbd>×</kbd> → <samp>20</samp>.</p></div>
<p>Na subtração, a ordem é Y − X; na divisão, Y ÷ X. Assim, 10 ENTER 4 − resulta em 6, e 10 ENTER 4 ÷ resulta em 2,5. x⇄y troca os dois operandos; R↓ rola a pilha. LAST X recupera o argumento guardado pela operação anterior quando ela atualiza esse registrador.</p>
<h3>Potências, raízes e trigonometria</h3><p>9, √x produz 3. Para 2³, digite 2, ENTER, 3, tecla amarela, 1/x (y^x). Para seno de 30 graus, selecione DEG por XEQ/ALPHA e use 30, SIN; o resultado é 0,5. RAD e GRAD selecionam as outras unidades. Verifique a unidade antes de comparar resultados trigonométricos.</p>
<p>CHS muda o sinal; EEX inicia o expoente decimal. FIX, SCI e ENG são funções amarelas seguidas do argumento de apresentação. Mudar o formato altera o visor, não a precisão do valor guardado.</p>
"""),
    ("memoria", "Memória, ALPHA e funções pelo nome", """
<p>STO 00 armazena X em R00; RCL 00 o recupera. Os dois dígitos pertencem ao número do registrador. O registrador de dados não é uma posição da pilha. A memória disponível para dados depende de SIZE e divide espaço com os programas.</p>
<div class="example"><h3>Guardar uma constante</h3><p><kbd>1</kbd> <kbd>2</kbd> <kbd>STO</kbd> <kbd>0</kbd> <kbd>0</kbd> guarda 12 em R00. Depois, RCL 00 recupera esse valor.</p></div>
<p>Para uma função fora do painel, pressione XEQ, ALPHA, digite o nome e termine com ALPHA. Exemplo: 5, XEQ ALPHA FACT ALPHA calcula 120. XEQ ALPHA SIZE ALPHA solicita três dígitos para redimensionar a área de dados. Um programa pode depender de um SIZE mínimo; consulte suas instruções antes de reduzi-lo.</p>
<p>ALPHA também permite textos e nomes de programas. No teclado do PC, as letras são enviadas como ALPHA enquanto esse modo está ativo. No painel, use as legendas azuis. ASN atribui funções a teclas USER; USER alterna o uso dessas atribuições. CAT 1 consulta programas, CAT 2 os módulos e CAT 3 as funções internas.</p>
"""),
    ("programar", "Gravar um programa pelas teclas", """
<p>PRGM alterna a edição FOCAL. Uma nova instrução é inserida depois da posição atual. SST percorre as instruções; tecla amarela, SST faz BST. A seta de apagamento pode retirar a instrução atual quando não houver uma entrada numérica em andamento.</p>
<div class="example"><h3>Exemplo: elevar ao quadrado</h3><p>Comece com a memória de programas vazia ou em uma posição escolhida para a nova rotina.</p><ol><li>PRGM.</li><li>Tecla amarela, STO (LBL), 0, 0.</li><li>ENTER, ×.</li><li>Tecla amarela, EEX (RTN).</li><li>PRGM para sair.</li><li>Tecla amarela, RCL (GTO), ponto, 0, 0, 0.</li><li>3, R/S. O resultado é 9.</li></ol><pre>LBL 00
ENTER↑
×
RTN</pre></div>
<h3>Rótulos e subrotinas</h3><p>Para um nome global, use LBL, ALPHA, nome, ALPHA. XEQ chama o programa ou subrotina; RTN retorna. GTO transfere a execução. Testes como x=0? saltam a instrução seguinte quando falsos. ISG e DSE usam registradores de controle de laço; eles não são substituídos pelos botões do depurador.</p>
<p>As linhas FOCAL podem conter vários bytes. Entradas numéricas e argumentos aparecem agrupados. No depurador, Avançar 1 vai até o início da próxima instrução da listagem. A execução continua sendo feita pela ROM, incluindo desvios e retornos.</p>
"""),
    ("modulos", "Math/Stat, Surveying e Financeiro", """
<p>No botão direito, abra Módulos e bibliotecas. Ative as opções desejadas. Math/Stat usa as páginas 8 e 9 da porta 1; Surveying usa A na porta 2; Financeiro usa C na porta 3. Os três podem coexistir. A seleção fica salva e a troca limpa os pontos de parada. A impressora permanece na página 6.</p>
<table><thead><tr><th>Módulo</th><th>Consulta e exemplos de entradas</th></tr></thead><tbody>
<tr><td>Math/Stat</td><td>Math-1D e Stat-1B. A listagem inclui rotinas de matrizes, equações e estatística. Com zero em X, XEQ COSH produz 1 pela ROM Math.</td></tr>
<tr><td>Surveying</td><td>Survey-1B. Entradas como TRAV, COMP, CURVE e COORD. As rotinas fazem perguntas e podem exigir SIZE e dados próprios.</td></tr>
<tr><td>Financeiro</td><td>Financial Decisions Pac, Finance-1D: MONEY, NPV, IRR, MIRR, AMORT, SL, DB, SOYD, BOND e DAYS.</td></tr></tbody></table>
<p>Use CAT 2 para localizar funções e XEQ/ALPHA para chamá-las. Em F4, selecione a página ROM e Ir para programa… para consultar o código e preparar pontos de parada. As entradas auxiliares com asterisco fazem parte dos próprios módulos; siga o manual do pacote para usá-las.</p>
<div class="example"><h3>Financeiro: dias entre duas datas</h3><p>No formato americano (flag 28 ativa), chame XEQ ALPHA DAYS ALPHA. Em CLR?, R/S confirma a limpeza dos dados usados pelo programa. Responda DATE1=? com 5.011975 e R/S; DATE2=? com 11.121980 e R/S. Em 365?, pressione R/S. O resultado é DAYS=2022. Esse exemplo foi testado com a ROM original. No formato europeu, as datas são DD.MMYYYY. DAYS exige pelo menos SIZE 018.</p></div>
"""),
    ("impressora", "Impressora HP 82143A", """
<p>Abra F3 e ative Conectada. A conexão instala o módulo original 82143A e usa seu periférico de impressão. MAN, NORM e TRACE selecionam o modo da impressora. PRINT aciona o botão físico emulado; ADV avança o papel.</p>
<div class="example"><p>Digite 2, ENTER e execute XEQ ALPHA PRX ALPHA. A impressora recebe o valor de X. PRA imprime ALPHA; PRSTK imprime a pilha; PRBUF descarrega o buffer.</p></div>
<p>Copiar papel envia a saída textual à área de transferência. Limpar papel limpa a saída mostrada. Recolher o painel não desconecta o módulo: para desconectar, desmarque Conectada. O texto é mantido em HP41CV.printer.txt ao lado do executável; gráficos podem aparecer no papel sem representação equivalente nesse arquivo.</p>
"""),
    ("persistencia", "Arquivos da HP-41CV", """
<p>A memória contínua é gravada em HP41CV.nut.json ao lado do executável. Esse estado inclui RAM e programação; não é o arquivo para trocar programas entre calculadoras. Para arquivar programas, use Ctrl+S e a extensão .hp41prog.</p>
<p>O arquivo .hp41prog guarda o conjunto de programas, atribuições USER, SIZE, flags e estado nativo de edição. Ao carregar, a pilha e os registradores de dados compatíveis vêm da sessão atual. Os módulos conectados na sessão são preservados; um programa que chama XROM ainda precisa do módulo correspondente.</p>
<p>Preferências ficam em HP41CV.settings.json e a saída textual da impressora em HP41CV.printer.txt. O manual é materializado como manual/HP41CV.html. Não há leitor de cartões HP, HP-IL ou leitor de códigos de barras conectado nesta versão.</p>
"""),
]

TI = [
    ("calcular", "Calcular pelo sistema algébrico", """
<p>A TI-59 recebe expressões com operadores e usa = para concluir o cálculo. Parênteses agrupam os termos. Não aplique o procedimento ENTER da HP à TI: aqui Enter no teclado do PC envia =.</p>
<div class="example"><h3>Expressões simples</h3><p><kbd>2</kbd> <kbd>+</kbd> <kbd>3</kbd> <kbd>=</kbd> → <samp>5</samp>.</p><p><kbd>(</kbd> <kbd>2</kbd> <kbd>+</kbd> <kbd>3</kbd> <kbd>)</kbd> <kbd>×</kbd> <kbd>4</kbd> <kbd>=</kbd> → <samp>20</samp>.</p></div>
<p>x², √x e 1/x atuam sobre o valor apresentado. y^x recebe a base antes da função e o expoente depois. +/− troca o sinal, enquanto EE inicia o expoente decimal. CE permite corrigir a entrada; CLR limpa o cálculo conforme o estado da máquina.</p>
<h3>2nd e INV</h3><p>2nd seleciona a legenda secundária da próxima tecla. INV seleciona a variante inversa quando ela existe: por exemplo, INV lnx calcula a exponencial natural. Os dois prefixos têm funções diferentes. Termine um prefixo ou argumento antes de usar os controles do painel.</p>
<p>Para seno de 30 graus, use 2nd, × (Deg), 3, 0, 2nd, x² (sin). O resultado é 0,5. Rad e Grad selecionam radianos e grados. Verifique a unidade angular e o formato de apresentação antes de comparar os valores de um exemplo.</p>
"""),
    ("memoria", "Registradores e partição da memória", """
<p>STO 00 armazena o valor em R00 e RCL 00 o recupera. SUM soma ao registrador indicado; Prd multiplica; Exc troca o registrador com o valor apresentado. CMs limpa os registradores pelo firmware. x⇄t troca o valor com t, usado nas comparações de programas.</p>
<p>Programas e dados compartilham a RAM. O número de registradores disponíveis depende da partição; não trate toda a RAM como se fosse exclusivamente de dados. Em F2, posições ocupadas por programas aparecem como programa. Op e seus argumentos permitem operações especiais da ROM, incluindo controle de memória: consulte a tabela original antes de escolher um código.</p>
<p>Desligar a TI-59 limpa sua RAM, como no modelo original. Salve os programas em .ti59prog antes de desligar se quiser reutilizá-los. As preferências e a biblioteca escolhida são mantidas pelo aplicativo, mas isso não é memória contínua dos programas TI.</p>
"""),
    ("programar", "Gravar um programa em LRN", """
<p>LRN alterna o modo Learn. As teclas passam a gravar códigos nativos. SST percorre os passos, BST volta, Ins insere e Del remove uma posição. RST reposiciona no começo sem apagar os passos. CP limpa programas: não o confunda com CLR ou RST.</p>
<div class="example"><h3>Exemplo: elevar ao quadrado</h3><ol><li>Com a calculadora recém-ligada, pressione LRN.</li><li>Pressione x² e R/S.</li><li>LRN para sair e RST para voltar ao início.</li><li>Digite 2 e pressione R/S. O resultado é 4.</li></ol><pre>000  33  x²
001  91  R/S</pre></div>
<h3>Rótulo na tecla A</h3><p>Grave LRN, 2nd, SBR (Lbl), A, x², R/S, LRN. Depois, digite um argumento e pressione A. O reconhecimento do rótulo e a execução pertencem à ROM. SBR chama uma subrotina; INV SBR faz o retorno. GTO, as comparações x=t e x≥t, flags e Dsz permitem controlar o fluxo.</p>
<p>Uma linha da listagem corresponde a um byte nativo, inclusive prefixos e argumentos. No SST normal, um comando com endereço pode exigir várias etapas. Na suspensão do depurador, Avançar 1 pausa antes do próximo byte despachado; por isso pode parar em um argumento antes de o desvio estar completo.</p>
"""),
    ("modulos", "Master Library, Estatística e Investimentos", """
<p>Abra Módulos e bibliotecas no botão direito. Escolha Master Library, Estatística (Applied Statistics, módulo 2) ou Investimentos (Investment, módulo 3). Uma biblioteca fica conectada por vez. A escolha é salva por aplicativo e troca somente a ROM da biblioteca, preservando a área de programas e os dados da RAM.</p>
<p>A troca executa Pgm 00 e RST para retornar à RAM e não reaproveitar o cursor da biblioteca anterior. Ela fica bloqueada enquanto o código está em execução ou suspenso e limpa os pontos de parada.</p>
<div class="example"><h3>Chamar uma biblioteca</h3><p>2nd, LRN (Pgm), 0, 1 seleciona Pgm 01. SBR, = executa o diagnóstico: 1 identifica Master, 2 Estatística e 3 Investimentos. Para calcular, selecione o programa desejado e siga a inicialização específica descrita abaixo. Pgm nn não atribui sozinho o mesmo significado a todas as teclas em todas as bibliotecas.</p></div>
<p>Em F4, selecione a biblioteca e use Ir para programa… para localizar Pgm 01, Pgm 02 e os demais endereços do diretório. O começo da ROM contém dados: quantidade de programas e ponteiros. Esses dados ficam identificados como diretório e não aceitam pontos de parada. A listagem mantém os endereços da biblioteca inteira.</p>
"""),
    ("impressora", "Impressora TI PC-100C", """
<p>Abra F3, ative Conectada e selecione TRACE se quiser acompanhar as operações. PRINT aciona o botão de impressão emulado; ADV avança papel. A ROM envia os caracteres que aparecem no papel.</p>
<div class="example"><p>Digite 5, 2nd, +/− (Prt). A impressão recebe o valor. 2nd, ponto (Adv) avança o papel. List pede a listagem de programa pela sequência original da TI.</p></div>
<p>Copiar papel copia o texto e Limpar papel retira a saída do painel. Recolher o painel não desconecta a impressora. O texto é salvo em TI59.printer.txt ao lado do executável. O aplicativo não simula desgaste nem aquecimento do papel térmico.</p>
"""),
    ("cartoes", "Cartões virtuais e arquivos da TI-59", """
<p>Ctrl+S salva o conjunto de programas como .ti59prog. O arquivo mantém todos os passos da partição, inclusive zeros e endereços absolutos, além da divisão entre programas e dados. Carregar restaura a programação no passo 000, fora de LRN, após a confirmação.</p>
<h3>Leitor de cartões</h3><p>O menu também oferece Inserir cartão TI59.card, Inserir cartão em branco e Ejetar e salvar cartão. TI59.card fica ao lado do executável e contém os bytes brutos do cartão virtual do núcleo. Ele não é uma listagem de texto e não é intercambiável com .ti59prog.</p>
<p>Para ler, prepare o arquivo TI59.card e insira-o quando a sequência da ROM pedir um cartão. Para gravar, insira um cartão em branco, use a sequência original de Write para a região desejada e depois ejete e salve pelo menu. O arquivo salvo substitui TI59.card. A leitura/gravação depende da sequência e da região de memória usadas pelo programa.</p>
<p>Preferências ficam em TI59.settings.json; o papel em TI59.printer.txt; o manual em manual/TI59.html. O aplicativo não restaura automaticamente a RAM da TI ao reabrir: use o arquivo de programas salvo.</p>
"""),
]

CSS = """
:root{--bg:#eef0f2;--paper:#fff;--ink:#25282c;--muted:#59616c;--line:#d4d9df;--gold:#8b6012;--blue:#17639b;--head:#dac99c;color-scheme:light}
:root[data-theme=dark]{--bg:#111418;--paper:#1c2128;--ink:#ecedf0;--muted:#b0bac6;--line:#39424e;--gold:#edc579;--blue:#8fcaff;--head:#c4b182;color-scheme:dark}
*{box-sizing:border-box}html{scroll-behavior:smooth;scroll-padding-top:1rem}body{margin:0;background:var(--bg);color:var(--ink);font:16px/1.65 'Segoe UI',system-ui,sans-serif}a{color:var(--blue)}button,input{font:inherit}button,a,input,[role=button]{touch-action:manipulation}button{cursor:pointer}button:focus-visible,a:focus-visible,input:focus-visible,[role=button]:focus-visible{outline:3px solid #2f94e5;outline-offset:3px}header{background:linear-gradient(135deg,#e5d8b3,var(--head));color:#26231e;border-bottom:5px solid #292723}header .inner{max-width:1120px;margin:auto;padding:36px 28px}header p{max-width:65ch}header a{color:#234960}.eyebrow{font-size:.8rem;letter-spacing:.12em;text-transform:uppercase}h1{font-size:clamp(2rem,5vw,3.4rem);line-height:1.12;margin:.3em 0}h2{font-size:1.7rem;line-height:1.25;margin:0 0 1rem}h3{font-size:1.15rem;line-height:1.4;margin:1.5rem 0 .6rem}p{margin:.8rem 0}main{max-width:850px;min-width:0}section{background:var(--paper);border:1px solid var(--line);border-radius:12px;padding:28px;margin-bottom:20px;scroll-margin-top:20px}.layout{max-width:1180px;margin:28px auto;padding:0 20px;display:grid;grid-template-columns:240px minmax(0,1fr);gap:24px}aside{position:sticky;top:20px;align-self:start;max-height:calc(100vh - 40px);overflow:auto}nav a{display:block;padding:7px 10px;text-decoration:none;border-left:2px solid var(--line);font-size:.94rem}nav a:hover{background:var(--paper);border-color:var(--gold)}.tools{display:flex;gap:8px;flex-wrap:wrap;margin:18px 0 0}.tools button,aside button{border:1px solid #78756c;border-radius:6px;padding:7px 13px;background:#fff9;color:#252525}.search{margin:0 0 20px}.search label{display:block;font-weight:600}.search input{width:100%;padding:10px;border:1px solid var(--line);border-radius:6px;background:var(--paper);color:var(--ink)}#searchStatus{font-size:.85rem;color:var(--muted);min-height:1.5em}kbd{display:inline-block;font:600 .85rem Consolas,monospace;background:#292d33;color:#fff;border:1px solid #555f6c;border-radius:4px;padding:2px 7px;margin:2px;box-shadow:0 2px #111}pre{overflow:auto;border-left:3px solid var(--gold);padding:12px;background:var(--bg);font:14px/1.7 Consolas,monospace}samp{font:600 1.1em Consolas,monospace;color:var(--gold)}.example{border:1px solid var(--line);border-left:4px solid var(--gold);padding:2px 18px 14px;border-radius:6px;margin:18px 0}.note{background:var(--bg);border-left:3px solid var(--blue);padding:14px 18px;margin:20px 0}.muted{color:var(--muted);font-size:.9rem}table{border-collapse:collapse;width:100%;font-size:.94rem;display:block;overflow:auto}th,td{border-bottom:1px solid var(--line);padding:10px;text-align:left;vertical-align:top}th{background:var(--bg)}dt{font-weight:600;margin-top:16px}dd{margin:5px 0 16px}li{margin:.4em 0}.keyboard{display:grid;grid-template-columns:minmax(180px,.8fr) minmax(180px,1fr);gap:24px;align-items:start}.keyboard svg{width:100%;max-height:580px;display:block}.key{cursor:pointer}.key:hover rect,.key:focus rect,.key[aria-pressed=true] rect{stroke:#72b6ed;stroke-width:.65}.key text{pointer-events:none}.inspector{position:sticky;top:20px;border:1px solid var(--line);border-radius:8px;padding:16px;min-height:200px}.inspector h3{margin-top:0}details{border-top:1px solid var(--line);padding:8px 0}summary{cursor:pointer;color:var(--blue)}.keys-table{font-size:.9rem}.keys-table td:first-child{white-space:nowrap}footer{max-width:1140px;margin:20px auto;padding:10px 24px 36px;color:var(--muted);font-size:.9rem}[hidden]{display:none!important}
@media(max-width:800px){.layout{grid-template-columns:1fr}aside{position:static;max-height:none}nav{display:flex;overflow:auto;gap:4px}nav a{white-space:nowrap;border:1px solid var(--line);border-radius:5px}.keyboard{grid-template-columns:minmax(160px,.8fr) minmax(160px,1fr)}}
@media(max-width:480px){section{padding:18px}.keyboard{grid-template-columns:1fr}.keyboard svg{max-height:520px}.inspector{position:static}h2{font-size:1.4rem}}
@media print{html{scroll-behavior:auto}body{background:white;color:black;font-size:10pt}.layout{display:block;margin:0;padding:0;max-width:none}main{max-width:none}aside,.tools,.inspector,.screen-only{display:none!important}header .inner{padding:12px}h1{font-size:25pt}section{border:0;border-bottom:1px solid #aaa;border-radius:0;padding:14px 0;break-inside:auto;margin:0}section[hidden],details>*{display:block!important}h2,h3{break-after:avoid}.keyboard{display:block}.keyboard svg{max-height:390px}table{display:table}a{color:inherit}pre{white-space:pre-wrap}.note{background:white}kbd{background:white;color:black;box-shadow:none}}
"""

JS = """
const keys=JSON.parse(document.getElementById('keyData').textContent);
const info=document.getElementById('keyInfo');
function selectKey(index){
 const key=keys[index];
 info.replaceChildren();
 const title=document.createElement('h3');title.textContent=key.name;info.append(title);
 for(const pair of key.explanations){const p=document.createElement('p');const b=document.createElement('strong');b.textContent=pair[0]+': ';p.append(b,document.createTextNode(pair[1]));info.append(p);}
 document.querySelectorAll('.key').forEach(el=>el.setAttribute('aria-pressed',String(Number(el.dataset.key)===index)));
}
document.querySelectorAll('.key').forEach(el=>{el.addEventListener('click',()=>selectKey(Number(el.dataset.key)));el.addEventListener('keydown',e=>{if(e.key==='Enter'||e.key===' '){e.preventDefault();selectKey(Number(el.dataset.key));}});});
selectKey(0);
function normalize(s){return s.normalize('NFD').replace(/[\\u0300-\\u036f]/g,'').toLowerCase();}
const search=document.getElementById('search');const sections=[...document.querySelectorAll('main section')];
const texts=sections.map(s=>normalize(s.textContent));
search.addEventListener('input',()=>{const words=normalize(search.value).trim().split(/\\s+/).filter(Boolean);let count=0;sections.forEach((s,i)=>{s.hidden=!words.every(w=>texts[i].includes(w));if(!s.hidden)count++;});document.getElementById('searchStatus').textContent=words.length?count+' seções encontradas':'';document.getElementById('noResults').hidden=count!==0;});
document.getElementById('clearSearch').addEventListener('click',()=>{search.value='';search.dispatchEvent(new Event('input'));search.focus();});
document.querySelectorAll('nav a').forEach(a=>a.addEventListener('click',()=>{search.value='';search.dispatchEvent(new Event('input'));}));
document.getElementById('print').addEventListener('click',()=>window.print());
const root=document.documentElement;const theme=document.getElementById('theme');
function applyTheme(value){root.dataset.theme=value;theme.textContent=value==='dark'?'Tema claro':'Tema escuro';}
let saved;try{saved=localStorage.getItem('calculator-manual-theme');}catch(e){}
applyTheme(saved||((window.matchMedia&&window.matchMedia('(prefers-color-scheme: dark)').matches)?'dark':'light'));
theme.addEventListener('click',()=>{const value=root.dataset.theme==='dark'?'light':'dark';applyTheme(value);try{localStorage.setItem('calculator-manual-theme',value);}catch(e){}});
"""


def keyboard(skin, hp):
    width, height = skin["size"]
    glass = skin["display"]["glass"]
    svg = [f'<svg viewBox="0 0 {width} {height}" role="group" aria-label="Mapa interativo das teclas">',
           f'<rect width="{width}" height="{height}" rx="4" fill="#242424"/>',
           f'<text x="{width/2}" y="4" text-anchor="middle" fill="#e5d29c" font-size="1.9">{esc(skin["name"])}</text>',
           f'<rect x="{glass[0]}" y="{glass[1]}" width="{glass[2]}" height="{glass[3]}" fill="{"#b9c0a6" if hp else "#270b0c"}"/>',
           f'<text x="{glass[0]+3}" y="{glass[1]+glass[3]*.72}" fill="{"#283123" if hp else "#ff4c3b"}" font-size="5" font-family="monospace">0.0000</text>']
    data, rows = [], []
    for i, key in enumerate(skin["keys"]):
        main, upper, alpha = key["main"], key.get("upper", ""), key.get("alpha", "")
        name = main or "Tecla amarela"
        explanations = [("Função principal", description(main, hp))]
        if upper:
            explanations.append((f'{"Amarela" if hp else "2nd"} · {upper}', description(upper, hp)))
        if alpha:
            explanations.append(("ALPHA", f'Com ALPHA ativo, esta posição introduz “{alpha}”.'))
        data.append({"name": name, "explanations": explanations})
        x, y, w, h = key["rect"]
        fill = "#e2b132" if key.get("style") in ["shift", "gold"] or key["action"] == "SHIFT" else "#303235"
        svg += [f'<g class="key" data-key="{i}" role="button" tabindex="0" aria-pressed="false" aria-label="{esc(name + (", secundária " + upper if upper else ""))}">',
                f'<title>{esc(name)}</title><rect x="{x}" y="{y}" width="{w}" height="{h}" rx=".65" stroke="#080a0c" stroke-width=".3" fill="{fill}"/>',
                f'<text x="{x+w/2}" y="{y+h*.64}" text-anchor="middle" font-family="Arial,sans-serif" font-size="{min(2.4,w/max(len(main),1)*1.5)}" fill="{"#1d2025" if fill=="#e2b132" else "#f5f5ef"}">{esc(main)}</text>']
        if upper:
            svg.append(f'<text x="{x+w/2}" y="{y-.9}" text-anchor="middle" font-size="1.9" fill="#edc665">{esc(upper)}</text>')
        if alpha:
            svg.append(f'<text x="{x+w/2}" y="{y+h+1.9}" text-anchor="middle" font-size="1.8" fill="#8dc1e7">{esc(alpha)}</text>')
        svg.append('</g>')
        rows.append('<tr><td>'+esc(name)+'</td><td>'+''.join(f'<p><strong>{esc(a)}</strong> — {esc(b)}</p>' for a,b in explanations)+'</td></tr>')
    svg.append('</svg>')
    content = '<p>Clique em uma tecla para consultar suas funções. Tab percorre o mapa; Enter ou Espaço seleciona a tecla em foco.</p><div class="keyboard">'+''.join(svg)+'<div class="inspector" id="keyInfo" aria-live="polite"></div></div>'
    content += '<details><summary>Referência de todas as teclas</summary><table class="keys-table"><thead><tr><th>Tecla</th><th>Uso</th></tr></thead><tbody>'+''.join(rows)+'</tbody></table></details>'
    return content, data


def build(hp):
    model = "HP-41CV" if hp else "TI-59"
    filename = "HP41CV" if hp else "TI59"
    skin = json.loads((ROOT / "assets" / ("hp41cv.json" if hp else "ti59.json")).read_text(encoding="utf-8"))
    key_html, key_data = keyboard(skin, hp)
    common = dict((key, (title, text)) for key,title,text in COMMON)
    own = dict((key, (title, text)) for key,title,text in (HP if hp else TI))
    title, content = own["modulos"]
    own["modulos"] = (title, content + (HP_GUIDE if hp else TI_GUIDE))
    order = ["comece", "teclas", "calcular", "memoria", "atalhos", "programar", "arquivos", "depurar", "registradores", "modulos", "impressora", "persistencia" if hp else "cartoes", "problemas", "fontes"]
    sections = {**common, **own, "teclas": ("Mapa interativo do teclado", key_html)}
    sources = '<p>Este texto foi escrito para o aplicativo. Os manuais originais têm as tabelas completas de funções, flags, formatos de laço e instruções específicas de cada pacote. Links externos requerem internet.</p><ul>'
    if hp:
        sources += '<li><a href="https://literature.hpcalc.org/items/887">HP-41C/41CV Owner’s Handbook and Programming Guide</a>.</li><li><a href="https://literature.hpcalc.org/community/hp41-pac-financial-en.pdf">Financial Decisions Pac — manual original</a>.</li><li><a href="https://literature.hpcalc.org/community/hp41-pac-surveying-en.pdf">Surveying Pac — manual original</a>.</li><li><a href="https://www.hpcalc.org/details/3696">V41 — procedência das imagens MOD1 usadas no aplicativo</a>.</li>'
    else:
        sources += '<li><a href="https://www.ti59.com/ti58-59.pdf">TI Programmable 58/59 — manual original</a>.</li><li><a href="https://www.ti59.com/MasterLib.pdf">Master Library — manual original</a>.</li><li><a href="https://www.datamath.org/Sci/WEDGE/Modules.htm">Datamath — catálogo das bibliotecas e referências</a>.</li><li><a href="https://github.com/tinue/TI-59-ROM/tree/5e40964f5e7bafaae722e055de8641afd5b56eac">Procedência das imagens de ROM e bibliotecas</a>.</li>'
    sources += '</ul><p>O programa executa a ROM em um processador Rust. Não há validação exaustiva de todos os programas dos módulos contra um aparelho físico. Os exemplos de programação, inspeção, pausa e os casos de cálculo indicados como testados fazem parte da verificação do projeto.</p>'
    sections["fontes"] = ("Manuais originais e escopo", sources)
    nav = ''.join(f'<a href="#{key}">{esc(sections[key][0])}</a>' for key in order)
    body = ''.join(f'<section id="{key}" aria-labelledby="h-{key}"><h2 id="h-{key}">{esc(sections[key][0])}</h2>{sections[key][1]}</section>' for key in order)
    page = f'''<!doctype html>
<html lang="pt-BR"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'">
<title>Manual do emulador {model}</title><style>{CSS}</style></head><body>
<header><div class="inner"><div class="eyebrow">Manual integrado · aplicativo Rust</div><h1>{model}</h1><p>{'Pilha RPN, programação FOCAL e módulos originais.' if hp else 'Cálculo algébrico, programação pelas teclas e bibliotecas originais.'}</p><div class="tools"><button id="theme" type="button">Tema escuro</button><button id="print" type="button">Imprimir / salvar PDF</button><a href="#teclas">Consultar o teclado</a></div></div></header>
<div class="layout"><aside><div class="search"><label for="search">Buscar no manual</label><input id="search" type="search" placeholder="Ex.: programa, registrador, NPV" autocomplete="off"><div id="searchStatus" role="status"></div><button id="clearSearch" type="button">Limpar busca</button></div><nav aria-label="Sumário">{nav}</nav></aside><main><p id="noResults" hidden>Nenhuma seção corresponde à busca. Tente uma palavra ou limpe a busca.</p>{body}</main></div>
<footer>Manual do emulador {model}. Conteúdo, estilos e mapa vetorial incluídos neste arquivo; nenhuma conexão é necessária para a leitura.</footer>
<script type="application/json" id="keyData">{json.dumps(key_data,ensure_ascii=False).replace('</','<\\/')}</script><script>{JS}</script></body></html>'''
    target = ROOT / "docs" / "manual" / (filename + ".html")
    target.write_text(page, encoding="utf-8")
    print(f"{target.relative_to(ROOT)}: {len(page.encode('utf-8'))} bytes, {len(key_data)} teclas, {len(order)} seções")


if __name__ == "__main__":
    build(True)
    build(False)
