# HP-41CV e TI-59

<table>
  <tr><th>HP-41CV</th><th>TI-59</th></tr>
  <tr>
    <td align="center"><img src="docs/images/hp41cv.jpg" alt="HP-41CV em execução, com gabinete vetorial, visor LCD e teclas nas posições originais" width="310"></td>
    <td align="center"><img src="docs/images/ti59.jpg" alt="TI-59 em execução, com gabinete vetorial, visor vermelho e teclas nas posições originais" width="310"></td>
  </tr>
</table>

Dois programas independentes para Windows: `HP41CV.exe` e `TI59.exe`.
Baixe o [pacote pronto para Windows de 64 bits](https://github.com/rkiaer/HP41CV/releases/latest).
Extraia o ZIP em uma pasta com permissão de escrita e abra a calculadora desejada.
O pacote inclui os dois executáveis e os manuais; não é necessário instalar Rust nem compilar.

Cada calculadora tem uma única janela: gabinete vetorial e painéis acoplados de
programas, registradores e impressora. O gabinete mantém sua escala. Recolhendo
os painéis, a janela volta ao contorno da calculadora. Não há fotografias.

A HP executa a ROM GFF em um processador Nut implementado em Rust. A TI executa
as ROMs de sistema e Master Library no núcleo TMC0501 portado do Calc-U-59 para Rust, sem FFI nem compilação de C++. As funções e a programação são executadas
pelo firmware, a partir das posições físicas das teclas.

## Exemplos em tela

As imagens são capturas dos aplicativos em execução. Os gabinetes são desenhados
em Rust; não são fotografias das calculadoras.

### HP-41CV: programação, registradores e impressão

![HP-41CV com listagem de um programa ENTER e multiplicação, pilha de registradores e impressora HP 82143A](docs/images/hp41cv-paineis.jpg)

A listagem mostra uma rotina de quadrado com `ENTER↑` e `×`, gravada pelas teclas.
À direita estão a pilha e a impressora HP 82143A, com uma impressão do valor 6.
Os painéis fazem parte da janela da calculadora. F2, F3 e F4 permitem recolhê-los.

### TI-59: executar um programa pelas teclas originais

![TI-59 após calcular o quadrado de 2, com resultado 4, listagem, registradores e painel da impressora PC-100C](docs/images/ti59-paineis.jpg)

Para reproduzir em uma sessão com a memória de programas vazia:

1. Pressione `LRN`, `x²`, `R/S`, `LRN` para gravar o programa.
2. Pressione `RST`, digite `2` e pressione `R/S`.
3. O visor apresenta `4`. F4 mostra os passos `000 x²` e `001 R/S`.

Clique em um passo da listagem para marcar um ponto de parada. A execução pausa
antes dele, permitindo inspecionar os registradores com F2 ou avançar uma instrução.
Há também [programas de exemplo para carregar](examples/programas/README.md)
e os manuais integrados, acessíveis por F1, com instruções dos módulos.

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

## Publicar uma nova versão

O [GitHub Actions](https://github.com/rkiaer/HP41CV/actions/workflows/release.yml)
roda os testes no Windows, regenera os manuais, compila os dois executáveis e
publica uma release quando uma tag no formato `vX.Y.Z` é enviada ao GitHub.
O pacote contém ZIP, executáveis, manuais e hashes SHA-256. A publicação só ocorre
depois que os testes, a compilação e a verificação dos arquivos passam.

Depois de enviar as alterações para `main`, por exemplo:

```powershell
git tag -a v0.1.1 -m "Versão 0.1.1"
git push origin v0.1.1
```

A tag deve apontar para um commit que contenha o workflow. Para escrever notas
próprias, inclua `docs/releases/v0.1.1.md` antes de criar a tag; sem esse arquivo,
o fluxo gera as instruções de download automaticamente. Uma release já publicada
é preservada: para substituir uma versão, crie outra tag.

O botão **Run workflow** na página do Actions permite testar a compilação e obter
o pacote como artefato, sem publicar uma release. Não é necessário cadastrar
um token pessoal: a publicação usa o `GITHUB_TOKEN` fornecido pelo GitHub.
