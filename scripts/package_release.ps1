param([string]$Version = '0.1.0')
$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw 'Use uma versão no formato 0.1.0.' }
$projectRoot = Split-Path $PSScriptRoot -Parent
$output = Join-Path $projectRoot ".tools\releases\v$Version"
$staging = Join-Path $output ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $staging -Force | Out-Null
foreach ($name in @('HP41CV.exe', 'TI59.exe')) {
    Copy-Item -LiteralPath (Join-Path $projectRoot "target\release\$name") -Destination $staging
    Copy-Item -LiteralPath (Join-Path $staging $name) -Destination $output -Force
}
foreach ($name in @('LICENSE', 'NOTICE')) {
    Copy-Item -LiteralPath (Join-Path $projectRoot $name) -Destination $staging
}
Copy-Item -LiteralPath (Join-Path $projectRoot 'docs\manual') -Destination $staging -Recurse
Copy-Item -LiteralPath (Join-Path $projectRoot 'examples') -Destination $staging -Recurse
$licenseRoot = Join-Path $staging 'licencas'
foreach ($component in @('hp41-core', 'hp41-nut', 'ti59-core')) {
    $destination = Join-Path $licenseRoot $component
    New-Item -ItemType Directory -Path $destination -Force | Out-Null
    Get-ChildItem -LiteralPath (Join-Path $projectRoot "vendor\$component") -File |
        Where-Object { $_.Name -match '^(LICENSE|NOTICE)' } |
        Copy-Item -Destination $destination
}
foreach ($component in @('hp41cv', 'ti59')) {
    Copy-Item -LiteralPath (Join-Path $projectRoot "assets\roms\$component\NOTICE.md") -Destination (Join-Path $licenseRoot "ROM-$component.txt")
}
@"
HP-41CV e TI-59 — versão $Version para Windows de 64 bits

Extraia todos os arquivos em uma pasta com permissão de escrita.
Abra HP41CV.exe ou TI59.exe. Não é necessário instalar Rust nem compilar.
Cada calculadora usa sua própria janela e seus próprios arquivos de estado.

F1: manual no navegador (também disponível na pasta manual).
F2: registradores. F3: impressora. F4: listagem de programas.
Botão direito: opções do visor, módulos e bibliotecas.
Ctrl+S / Ctrl+O: salvar e carregar programas.

Os manuais funcionam sem internet e incluem exemplos e instruções dos módulos.
Veja a pasta examples para programas de exemplo.
A TI apaga sua RAM ao desligar: salve seus programas antes.

Código-fonte desta versão: https://github.com/rkiaer/HP41CV/tree/v$Version
Licença e créditos: LICENSE, NOTICE e pasta licencas.
"@ | Set-Content -LiteralPath (Join-Path $staging 'LEIA-ME.txt') -Encoding utf8
$zip = Join-Path $output "HP41CV-TI59-v$Version-windows-x64.zip"
Compress-Archive -Path (Join-Path $staging '*') -DestinationPath $zip -Force
foreach ($name in @('HP41CV.html', 'TI59.html')) {
    Copy-Item -LiteralPath (Join-Path $staging "manual\$name") -Destination $output -Force
}
$downloads = @($zip) + @('HP41CV.exe', 'TI59.exe', 'HP41CV.html', 'TI59.html' | ForEach-Object { Join-Path $output $_ })
$downloads | ForEach-Object {
    $hash = Get-FileHash -LiteralPath $_ -Algorithm SHA256
    '{0}  {1}' -f $hash.Hash.ToLowerInvariant(), (Split-Path $_ -Leaf)
} | Set-Content -LiteralPath (Join-Path $output 'SHA256SUMS.txt') -Encoding ascii
Write-Output $output
