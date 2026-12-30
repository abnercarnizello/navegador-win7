# Baixa os motores das fontes oficiais, confere o SHA-256 publicado e extrai.
# Uso: . motores.ps1; Get-Motores @('supermium') pasta. Traz também a contagem de memória por pasta do motor.

function Get-FonteFirefox {
    $raiz = 'https://archive.mozilla.org/pub/firefox/releases/'
    $pagina = (Invoke-WebRequest $raiz).Content
    $versao = [regex]::Matches($pagina, '/(115\.\d+(?:\.\d+)?)esr/') |
        ForEach-Object { [version]$_.Groups[1].Value } | Sort-Object -Unique | Select-Object -Last 1
    if (-not $versao) { throw 'nenhuma versão 115 ESR na listagem da Mozilla' }
    $arquivo = "win32/pt-BR/Firefox Setup ${versao}esr.exe"
    $resumo = Invoke-WebRequest "$raiz${versao}esr/SHA256SUMS"
    $somas = $resumo.Content -is [byte[]] ? [Text.Encoding]::UTF8.GetString($resumo.Content) : $resumo.Content
    $linha = $somas -split "`r?`n" | Where-Object { $_.EndsWith("  $arquivo") } | Select-Object -First 1
    if (-not $linha) { throw "SHA256SUMS não traz $arquivo" }
    @{ Nome = 'firefox'; Versao = "${versao}esr"; Sha256 = ($linha -split '\s+')[0]
       Url = "$raiz${versao}esr/" + $arquivo.Replace(' ', '%20'); Destino = Join-Path $base 'firefox.exe' }
}

function Get-FonteGitHub([string]$nome, [string]$repo, [string]$padrao, [string]$arquivo) {
    $cabecalho = @{ Accept = 'application/vnd.github+json' }
    if ($env:GITHUB_TOKEN) { $cabecalho.Authorization = "Bearer $env:GITHUB_TOKEN" }
    $versoes = Invoke-RestMethod "https://api.github.com/repos/$repo/releases?per_page=15" -Headers $cabecalho
    foreach ($v in $versoes | Where-Object { -not $_.draft -and -not $_.prerelease }) {
        $pacote = $v.assets | Where-Object name -Match $padrao | Select-Object -First 1
        if (-not $pacote) { Write-Host "$nome $($v.tag_name) sem o pacote pedido: $($v.assets.name -join ', ')"; continue }
        if ($pacote.digest -notmatch '^sha256:([0-9a-f]{64})$') { throw "$($pacote.name) sem SHA-256 publicado" }
        Write-Host "$nome $($v.tag_name) de $($v.published_at): $($pacote.name), $([math]::Round($pacote.size / 1MB)) MB"
        return @{ Nome = $nome; Versao = $v.tag_name; Sha256 = $Matches[1]
                  Url = $pacote.browser_download_url; Destino = Join-Path $base $arquivo }
    }
    throw "nenhuma versão de $nome com o pacote pedido"
}
function Get-FonteSupermium { Get-FonteGitHub supermium win32ss/supermium '_(32|x86)_nonsetup\.zip$' supermium.zip }
function Get-FonteSupermium64 { Get-FonteGitHub supermium64 win32ss/supermium '_(64|x64)_nonsetup\.zip$' supermium64.zip }
# Só para comparar: o Chromium da época do último Edge que roda no Windows 7. Sem correções desde 2023.
function Get-FonteChromium109 {
    @{ Nome = 'chromium109'; Versao = '109, compilação 1070054'
       Sha256 = '21796533e57b51ed8c6d20918a8735b2c0c794522255a1e34183e2d48ed9e19d'
       Url = 'https://commondatastorage.googleapis.com/chromium-browser-snapshots/Win_x64/1070054/chrome-win.zip'
       Destino = Join-Path $base 'chromium109.zip' }
}

function Test-I386([string]$exe) {
    $b = [IO.File]::ReadAllBytes($exe)
    [BitConverter]::ToUInt16($b, [BitConverter]::ToInt32($b, 0x3C) + 4) -eq 0x14C
}

function Get-Motores([string[]]$Motor, [string]$base) {
    $fontes = @(foreach ($m in $Motor) {
        switch ($m) {
            firefox { Get-FonteFirefox } supermium { Get-FonteSupermium }
            supermium64 { Get-FonteSupermium64 } chromium109 { Get-FonteChromium109 }
        }
    })
    $fontes | ForEach-Object -Parallel {
        $ProgressPreference = 'SilentlyContinue'
        Invoke-WebRequest $_.Url -OutFile $_.Destino -MaximumRetryCount 3 -RetryIntervalSec 5
    }
    foreach ($f in $fontes) {
        if (-not (Test-Path $f.Destino)) { throw "não baixou: $($f.Url)" }
        $soma = (Get-FileHash $f.Destino -Algorithm SHA256).Hash
        if ($soma -ne $f.Sha256) { throw "SHA-256 de $($f.Nome) não confere: $soma, publicado $($f.Sha256)" }
        $pasta = Join-Path $base $f.Nome
        # O instalador do Firefox é um 7z autoextraível: sai só a pasta core, sem instalar.
        $partes = $f.Nome -eq 'firefox' ? @('core') : @()
        & 7z x $f.Destino "-o$pasta" -y @partes | Out-Null
        if ($LASTEXITCODE) { throw "7z falhou em $($f.Nome)" }
        $programa = $f.Nome -eq 'firefox' ? 'firefox.exe' : 'chrome.exe'
        $exe = Get-ChildItem $pasta -Recurse -File -Filter $programa | Select-Object -First 1
        if (-not $exe) {
            Get-ChildItem $pasta -Recurse -File -Filter *.exe | ForEach-Object { Write-Host $_.FullName }
            throw "$programa não está no pacote de $($f.Nome)"
        }
        if ((Test-I386 $exe.FullName) -ne ($f.Nome -in 'firefox', 'supermium')) { throw "$($f.Nome) não é da arquitetura esperada" }
        Write-Host "$($f.Nome) $($f.Versao), SHA-256 conferido: $($f.Sha256)"
        # Barra no fim: a pasta "firefox" não pode casar com "firefox-outra".
        @{ Nome = $f.Nome; Versao = $f.Versao; Sha256 = $f.Sha256; Exe = $exe.FullName
           Pasta = $exe.DirectoryName + [IO.Path]::DirectorySeparatorChar }
    }
}

# ---------- Processos ----------

# A pasta do motor foi criada por este script, então tudo o que roda dela é nosso. Isso vale mais que
# seguir pai e filho: o firefox.exe inicial termina e deixa os outros sem pai.
function Get-ProcessosDe([string]$pasta) {
    @(Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -and
        $_.ExecutablePath.StartsWith($pasta, [StringComparison]::OrdinalIgnoreCase) })
}

function Stop-Motor([string]$pasta) {
    foreach ($tentativa in 1..20) {
        $vivos = Get-ProcessosDe $pasta
        if (-not $vivos) { return }
        $vivos | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Milliseconds 500
    }
    throw 'o motor não encerrou'
}

function Get-Tipo([string]$linha) {
    if ($linha -match '--utility-sub-type=[\w.]*?(\w+)(?=\s|$)') { return $Matches[1] }
    if ($linha -match '--type=([\w-]+)') { return $Matches[1] }
    if ($linha -match '-contentproc\b.*\s(\w+)\s*$') { return $Matches[1] }
    'principal'
}

function Get-Amostra([string]$pasta) {
    $contador = @{}
    Get-CimInstance Win32_PerfRawData_PerfProc_Process | ForEach-Object { $contador[[int]$_.IDProcess] = $_.WorkingSetPrivate }
    $lista = foreach ($p in Get-ProcessosDe $pasta) {
        $id = [int]$p.ProcessId
        $vivo = Get-Process -Id $id -ErrorAction SilentlyContinue
        if (-not $vivo -or -not $contador.ContainsKey($id)) { continue }  # terminou no meio da leitura
        [ordered]@{ tipo = Get-Tipo $p.CommandLine
                    privada_mb = [math]::Round($vivo.PrivateMemorySize64 / 1MB, 1)
                    ws_privado_mb = [math]::Round($contador[$id] / 1MB, 1) }
    }
    $lista = @($lista)
    if (-not $lista) { throw 'o motor fechou antes da medição' }
    [ordered]@{ processos = $lista.Count
                privada_mb = [math]::Round(($lista | ForEach-Object { $_.privada_mb } | Measure-Object -Sum).Sum, 1)
                ws_privado_mb = [math]::Round(($lista | ForEach-Object { $_.ws_privado_mb } | Measure-Object -Sum).Sum, 1)
                detalhe = $lista }
}
