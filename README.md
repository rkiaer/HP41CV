# HP-41CV e TI-59

Dois programas independentes para Windows: `HP41CV.exe` e `TI59.exe`.
Cada calculadora tem uma única janela: gabinete vetorial e painéis acoplados de
programas, registradores e impressora. O gabinete mantém sua escala. Recolhendo
os painéis, a janela volta ao contorno da calculadora. Não há fotografias.

A HP executa a ROM GFF em um processador Nut implementado em Rust. A TI executa
as ROMs de sistema e Master Library no núcleo TMC0501 portado do Calc-U-59 para Rust, sem FFI nem compilação de C++. As funções e a programação são executadas
pelo firmware, a partir das posições físicas das teclas.

## Usar

F1 ou **Manual ilustrado (F1)** no menu abre o manual do modelo no navegador,
como na HP-12C. O HTML é embutido, funciona offline e contém mapa vetorial
clicável das teclas, busca, exemplos, programas, módulos e depuração.
É gravado em `manual/HP41CV.html` ou `manual/TI59.html` ao lado do executável;
se a pasta não permitir escrita, usa AppData ou a pasta temporária.

Abra um dos executáveis. Arraste o gabinete fora das teclas para mover a janela.
O botão direito abre zoom, visor em negrito, copiar visor, sempre no topo, ligar/desligar e sair.
“Visor em negrito” engrossa os segmentos para facilitar a leitura. No mesmo menu,
use Contraste do visor (HP) ou Brilho do visor (TI), de 20% a 150%; 100% restaura
a intensidade padrão. A roda do mouse sobre o visor também ajusta a intensidade:
para cima aumenta, para baixo diminui, em incrementos de 5 pontos percentuais.
As opções são salvas separadamente para cada calculadora.
Os painéis movem, recebem foco e minimizam junto com a calculadora.
100% corresponde a 96 pontos lógicos por polegada; o tamanho físico depende do monitor.

Números e operadores funcionam pelo teclado do PC. Enter é ENTER na HP e = na TI.
Na HP: F é a tecla amarela, A é ALPHA, P é PRGM, S é STO, R é RCL.
Com ALPHA ativo, digite as letras ou use as legendas azuis no painel.
Ctrl+S salva os programas em arquivo; Ctrl+O carrega com confirmação antes de
substituir os atuais. Use `.hp41prog` na HP e `.ti59prog` na TI.
Espaço é R/S; Ctrl+Q fecha. Todas as teclas originais estão acessíveis pelo mouse.

A HP mantém RAM, programas e flags em `HP41CV.nut.json` ao lado do executável.
F2 alterna o painel de registradores. F3 mostra e conecta a impressora: PC-100C
na TI e 82143A na HP. F4 alterna a listagem de programas, com destaque do passo
indicado pela ROM. Clique no passo para marcar um ponto de parada: a execução
fica suspensa antes dele. Executar continua e Avançar 1 executa até o próximo
passo, seguindo os saltos da ROM. Fora do depurador, os controles usam R/S e SST;
Parar retorna ao início. Em F2, escolha Decimal ou Hexadecimal; a preferência
é salva por calculadora. A edição continua pelas teclas originais.
Os painéis pertencem à mesma janela e podem ser recolhidos
pelo × no cabeçalho. As opções também estão no menu do botão direito.
Recolher o papel não desconecta a impressora.

Cada calculadora guarda sua própria configuração. Desligar a TI apaga sua RAM,
como no aparelho original; cartões podem ser usados pelo menu.

O menu **Módulos e bibliotecas** conecta Math/Stat, Surveying e Financeiro na HP ou seleciona
Master Library, Estatística e Investimentos na TI. Em F4, escolha a origem da
listagem e marque pontos de parada nos programas em ROM. Veja [módulos e bibliotecas](docs/MODULOS.md).

Veja [programação pelas teclas](docs/PROGRAMAS.md) e
[escopo e validação](docs/FIDELIDADE.md). Há [arquivos de exemplo](examples/programas/README.md)
para testar o carregamento nas duas calculadoras.

## Compilar e testar

Execute `./compilar.ps1` em PowerShell com Rust instalado. No alvo Windows/MSVC,
o linker do Visual Studio Build Tools ou equivalente precisa estar disponível.
O projeto não compila código C ou C++. O script testa, compila em release e copia os dois executáveis
para a pasta do projeto. Os comandos equivalentes são:

```powershell
cargo test -p calculadoras-classicas --tests
cargo build --release --bins
```

As ROMs estão incorporadas aos executáveis. Consulte `NOTICE`,
`vendor/PROVENANCE.md` e os avisos em `assets/roms` para procedência e licenças.


Os manuais HTML são gerados por `python scripts/build_manuals.py` a partir das
skins vetoriais e dos textos desse script. Depois de regenerar, compile os
executáveis para incorporar a versão nova. O mapa não envia teclas ao emulador.
