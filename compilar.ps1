$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$taskCargo = Join-Path $PSScriptRoot '.tools\cargo\bin\cargo.exe'
if (Test-Path -LiteralPath $taskCargo) {
    $env:CARGO_HOME = Join-Path $PSScriptRoot '.tools\cargo'
    $env:RUSTUP_HOME = Join-Path $PSScriptRoot '.tools\rustup'
} else {
    $taskCargo = (Get-Command cargo -ErrorAction Stop).Source
}
& $taskCargo test -p calculadoras-classicas --tests
if ($LASTEXITCODE -ne 0) { throw 'Os testes falharam.' }
& $taskCargo build --release -p calculadoras-classicas
if ($LASTEXITCODE -ne 0) { throw 'A compilação falhou.' }
Copy-Item -LiteralPath 'target\release\HP41CV.exe' -Destination 'HP41CV.exe' -Force
Copy-Item -LiteralPath 'target\release\TI59.exe' -Destination 'TI59.exe' -Force
Write-Host 'Prontos: HP41CV.exe e TI59.exe'
