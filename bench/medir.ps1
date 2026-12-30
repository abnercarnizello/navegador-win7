#Requires -Version 7
<#
Mede a memória dos motores com duas janelas abertas: Firefox ESR 115 (32 bits), Supermium (32 e 64) e Chromium 109.
As configurações "realocado" repetem o que acontece num Windows 7 em que a chrome.dll não acha lugar fixo na
memória: cada processo fica com a sua cópia (ferramentas/forca_realocacao.py).
-Motor mede só um deles (o workflow roda os dois em paralelo).
Pensado para o windows-latest do GitHub Actions. Só encerra processos dos motores que ele mesmo extraiu.
Saída: tabela em $GITHUB_STEP_SUMMARY (ou na tela) e bench/resultado.json.
#>
param([int]$Repeticoes = 2, [ValidateSet('firefox', 'supermium', 'supermium64', 'chromium109')][string[]]$Motor = @('supermium', 'supermium64'))

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$instantes = 20, 45
$porta = 8765

$temp = $env:RUNNER_TEMP ? $env:RUNNER_TEMP : [IO.Path]::GetTempPath()
$base = Join-Path $temp "medir-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
$null = New-Item -ItemType Directory $base

# Janelas de topo visíveis cujo programa está dentro de uma pasta: devolve os títulos.
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class Janelas {
    delegate bool Visita(IntPtr h, IntPtr p);
    [DllImport("user32")] static extern bool EnumWindows(Visita v, IntPtr p);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
    [DllImport("kernel32")] static extern IntPtr OpenProcess(uint acesso, bool herda, uint pid);
    [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32", CharSet = CharSet.Unicode)]
    static extern bool QueryFullProcessImageNameW(IntPtr h, uint modo, StringBuilder s, ref uint n);

    static string Programa(uint pid) {
        IntPtr p = OpenProcess(0x1000, false, pid);  // PROCESS_QUERY_LIMITED_INFORMATION
        if (p == IntPtr.Zero) return "";
        var s = new StringBuilder(1024); uint n = 1024;
        bool ok = QueryFullProcessImageNameW(p, 0, s, ref n);
        CloseHandle(p);
        return ok ? s.ToString() : "";
    }

    public static string[] Titulos(string pasta) {
        var achados = new List<string>();
        EnumWindows((h, _) => {
            var classe = new StringBuilder(64);
            GetClassNameW(h, classe, 64);
            string c = classe.ToString();
            if (!IsWindowVisible(h) || (c != "MozillaWindowClass" && c != "Chrome_WidgetWin_1")) return true;
            uint pid; GetWindowThreadProcessId(h, out pid);
            if (!Programa(pid).StartsWith(pasta, StringComparison.OrdinalIgnoreCase)) return true;
            var titulo = new StringBuilder(512);
            GetWindowTextW(h, titulo, 512);
            // O balão de tradução é uma janela à parte, não uma página.
            if (titulo.Length > 0 && titulo.ToString() != "Translate this page?") achados.Add(titulo.ToString());
            return true;
        }, IntPtr.Zero);
        return achados.ToArray();
    }
}
'@

. (Join-Path $PSScriptRoot '../ferramentas/motores.ps1')

# ---------- Processos ----------

function Start-Motor([string]$exe, [string[]]$argumentos) {
    # Pelo shell, como um duplo clique: sem herdar a entrada e a saída redirecionadas do Actions.
    Start-Process $exe -ArgumentList ($argumentos | ForEach-Object { $_.Contains(' ') ? "`"$_`"" : $_ })
}

function Wait-Ate([scriptblock]$condicao, [int]$segundos, [string]$oque) {
    $limite = [Diagnostics.Stopwatch]::StartNew()
    while (-not (& $condicao)) {
        if ($limite.Elapsed.TotalSeconds -gt $segundos) { throw "passou de $segundos s esperando $oque" }
        Start-Sleep -Milliseconds 50
    }
}

function Measure-Configuracao($config, $motor, $paginas, [int[]]$em) {
    $pasta = $motor.Pasta
    if (Get-ProcessosDe $pasta) { throw 'sobrou processo da execução anterior' }
    # Na pasta temporária do usuário, como numa instalação comum: em D:\a\_temp o serviço de rede do Supermium não subiu.
    $perfil = Join-Path ([IO.Path]::GetTempPath()) "perfil-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    $null = New-Item -ItemType Directory $perfil
    if ($motor.Nome -eq 'firefox') {
        $config.Prefs | Set-Content (Join-Path $perfil 'user.js') -Encoding utf8NoBOM
        $comuns = @('-profile', $perfil)
        $abrir = { param($url) @('-new-window', $url) }
    } else {
        $comuns = @("--user-data-dir=$perfil") + $config.Flags
        # A casca abre em --app; o navegador comum, em janela com abas.
        $modo = $config.Nome -like '*enxuto*' ? '--app=' : '--new-window '
        $abrir = { param($url) "$modo$url" -split ' ' }
    }
    try {
        $livre = Get-LivreMB
        $relogio = [Diagnostics.Stopwatch]::StartNew()
        Start-Motor $motor.Exe ($comuns + (& $abrir $paginas[0].Url))
        Wait-Ate { [Janelas]::Titulos($pasta).Count -ge 1 } 60 'a primeira janela'
        $janela = $relogio.Elapsed.TotalSeconds
        # Espera a agenda antes de cobri-la com a outra janela: coberta, ela poderia nem chegar a pintar.
        Wait-Ate { [Janelas]::Titulos($pasta) | Where-Object { $_.Contains($paginas[0].Titulo) } } 60 'a agenda pronta'
        # A segunda chamada só repassa o endereço ao motor já aberto.
        Start-Motor $motor.Exe ($comuns + (& $abrir $paginas[1].Url))
        Wait-Ate {
            $titulos = [Janelas]::Titulos($pasta)
            $titulos.Count -ge 2 -and -not ($paginas | Where-Object {
                $t = $_.Titulo; -not ($titulos | Where-Object { $_.Contains($t) }) })
        } 60 "as duas páginas prontas"
        $pronto = $relogio.Elapsed.TotalSeconds
        $amostras = foreach ($s in $em) {
            $falta = $s * 1000 - $relogio.ElapsedMilliseconds
            if ($falta -lt 0) { throw "as páginas só ficaram prontas depois de $s s" }
            Start-Sleep -Milliseconds $falta
            $a = Get-Amostra $pasta
            $a.queda_livre_mb = [math]::Round($livre - (Get-LivreMB))
            $a
        }
        $quantas = [Janelas]::Titulos($pasta).Count
        if ($quantas -ne 2) { throw "esperava 2 janelas no fim, havia $quantas" }
        [ordered]@{ janela_s = [math]::Round($janela, 2); paginas_prontas_s = [math]::Round($pronto, 2)
                    amostras = @($amostras) }
    } catch {
        Write-Host "  janelas: $([Janelas]::Titulos($pasta) -join ' | ')"
        Get-ProcessosDe $pasta | ForEach-Object { Write-Host "  $($_.ProcessId) $(Get-Tipo $_.CommandLine)" }
        throw
    } finally {
        Stop-Motor $pasta
        Remove-Item $perfil -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# Memória disponível: a queda dela conta também o que os processos dividem entre si.
function Get-LivreMB { (Get-CimInstance Win32_PerfRawData_PerfOS_Memory).AvailableBytes / 1MB }

function Get-Mediana([double[]]$v) {
    $o = @($v | Sort-Object)
    $m = [math]::Floor($o.Count / 2)
    $meio = $o.Count % 2 ? $o[$m] : ($o[$m - 1] + $o[$m]) / 2
    [math]::Round($meio, 2)
}

# ---------- Execução ----------

$motores = @{}
foreach ($m in Get-Motores $Motor $base) {
    $motores[$m.Nome] = $m
    if ($m.Nome -like 'supermium*') {
        $copia = $m.Pasta.TrimEnd('\') + '-realocado'
        Copy-Item $m.Pasta $copia -Recurse
        & python (Join-Path $PSScriptRoot '../ferramentas/forca_realocacao.py') $copia | Write-Host
        if ($LASTEXITCODE) { throw 'não consegui forçar a realocação' }
        $motores["$($m.Nome)-realocado"] = @{ Nome = $m.Nome; Versao = "$($m.Versao) realocado"; Sha256 = $m.Sha256
            Pasta = "$copia\"; Exe = Join-Path $copia 'chrome.exe' }
    }
}

# Só para não aparecer aba ou pergunta de primeira execução, igual nas duas configurações do motor.
$prefsNeutras = @(
    'user_pref("browser.aboutwelcome.enabled", false);'
    'user_pref("browser.shell.checkDefaultBrowser", false);'
    'user_pref("browser.startup.homepage_override.mstone", "ignore");'
    'user_pref("datareporting.policy.dataSubmissionPolicyBypassNotification", true);')
$flagsNeutras = @('--no-first-run', '--no-default-browser-check')
$prefsEnxutas = Get-Content (Join-Path $PSScriptRoot '../motores/firefox.js')
$flagsEnxutas = @(Get-Content (Join-Path $PSScriptRoot '../motores/supermium.txt') | Where-Object { $_ -match '^--' })

# GPU e rede dentro do processo principal: menos cópias do motor. As páginas seguem isoladas, no sandbox.
$junto = @('--in-process-gpu', '--enable-features=NetworkServiceInProcess2', '--disable-breakpad')

$configs = @(
    @{ Nome = 'Firefox ESR 115 padrão'; Motor = 'firefox'; Prefs = $prefsNeutras }
    @{ Nome = 'Firefox ESR 115 enxuto'; Motor = 'firefox'; Prefs = $prefsNeutras + $prefsEnxutas }
    @{ Nome = 'Supermium 32 enxuto'; Motor = 'supermium'; Flags = $flagsNeutras + $flagsEnxutas }
    @{ Nome = 'Supermium 32 enxuto, realocado'; Motor = 'supermium-realocado'; Flags = $flagsNeutras + $flagsEnxutas }
    @{ Nome = 'Supermium 32 enxuto, junto, realocado'; Motor = 'supermium-realocado'; Flags = $flagsNeutras + $flagsEnxutas + $junto }
    @{ Nome = 'Supermium 64 enxuto'; Motor = 'supermium64'; Flags = $flagsNeutras + $flagsEnxutas }
    @{ Nome = 'Supermium 64 enxuto, realocado'; Motor = 'supermium64-realocado'; Flags = $flagsNeutras + $flagsEnxutas }
    @{ Nome = 'Supermium 64 enxuto, junto, realocado'; Motor = 'supermium64-realocado'; Flags = $flagsNeutras + $flagsEnxutas + $junto }
    @{ Nome = 'Supermium 64 enxuto, junto, PC fraco, realocado'; Motor = 'supermium64-realocado'; Flags = $flagsNeutras + $flagsEnxutas + $junto + '--enable-low-end-device-mode' }
    @{ Nome = 'Supermium 64 enxuto, junto, sem GPU, realocado'; Motor = 'supermium64-realocado'; Flags = $flagsNeutras + $flagsEnxutas + $junto + '--disable-gpu' }
    @{ Nome = 'Chromium 109 padrão'; Motor = 'chromium109'; Flags = $flagsNeutras }
    @{ Nome = 'Chromium 109 enxuto'; Motor = 'chromium109'; Flags = $flagsNeutras + $flagsEnxutas }
) | Where-Object { ($_.Motor -replace '-realocado') -in $Motor }

$laudo = Join-Path $PSScriptRoot '../testes/Gerador_teste.html'
$laudo = (Resolve-Path $laudo).Path
$tituloLaudo = (Get-Content $laudo -Raw) -match '<title>\s*([^<]+?)\s*</title>' ? $Matches[1] : ''
# A agenda vem de http e o laudo de arquivo, como no uso real: os motores separam os dois em processos.
$paginas = @(
    @{ Url = "http://127.0.0.1:$porta/agenda.html"; Titulo = 'Agenda pronta' }
    @{ Url = ([uri]$laudo).AbsoluteUri; Titulo = $tituloLaudo }
)

$servidor = Start-Process python -PassThru -WindowStyle Hidden -ArgumentList @(
    '-m', 'http.server', $porta, '--bind', '127.0.0.1', '--directory', "`"$PSScriptRoot`"")
$resultados = [ordered]@{}
try {
    foreach ($i in 1..30) {
        try { $null = Invoke-WebRequest $paginas[0].Url; break } catch { if ($i -eq 30) { throw }; Start-Sleep 1 }
    }

    # Aquecimento, fora dos números: sem ele a primeira configuração de cada motor pagaria o disco frio.
    foreach ($nome in $Motor) {
        $c = $configs | Where-Object { $_.Motor -eq $nome } | Select-Object -First 1
        try { $null = Measure-Configuracao $c $motores[$nome] $paginas @() }
        catch { Write-Host "aquecimento de ${nome}: $_" }
    }

    foreach ($r in 1..$Repeticoes) {
        foreach ($c in $configs) {
            if (-not $resultados.Contains($c.Nome)) { $resultados[$c.Nome] = [ordered]@{ execucoes = @(); erros = @() } }
            Write-Host "[$r/$Repeticoes] $($c.Nome)"
            try { $resultados[$c.Nome].execucoes += Measure-Configuracao $c $motores[$c.Motor] $paginas $instantes }
            catch { $resultados[$c.Nome].erros += "$_"; Write-Host "  falhou: $_" }
        }
    }
} finally {
    Stop-Process -Id $servidor.Id -Force -ErrorAction SilentlyContinue
}

# ---------- Saída ----------

$so = Get-CimInstance Win32_OperatingSystem
$ram = [math]::Round($so.TotalVisibleMemorySize / 1MB, 1)
$nucleos = [Environment]::ProcessorCount
$limites = "Medido em $($so.Caption), $ram GB de RAM e $nucleos processadores lógicos, não num Windows 7 com 2 GB. " +
    'Vale para comparar as configurações entre si. Num PC com pouca memória o Windows recolhe páginas e os motores ' +
    'se contêm, então os valores absolutos mudam, e os tempos serão bem maiores.'

$linhas = @('## Memória com duas janelas abertas', '', $limites, '',
    "$(($motores.Values | ForEach-Object { "$($_.Nome) $($_.Versao)" }) -join ', '). Mediana de $Repeticoes execuções, perfil novo em cada uma. MB, soma de todos os processos do motor.", '',
    '| Configuração | Processos | Privada 20 s | Privada 45 s | WS privado 20 s | WS privado 45 s | Queda na memória livre | Janela (s) | Páginas prontas (s) |',
    '|---|---:|---:|---:|---:|---:|---:|---:|---:|')
$falhou = $false
foreach ($nome in $resultados.Keys) {
    $execucoes = @($resultados[$nome].execucoes)
    if ($resultados[$nome].erros) { $falhou = $true }
    if (-not $execucoes) { $linhas += "| $nome | falhou | | | | | | | |"; continue }
    $med = [ordered]@{ execucoes_validas = $execucoes.Count
        processos_45s = Get-Mediana ($execucoes | ForEach-Object { $_.amostras[1].processos })
        privada_20s_mb = Get-Mediana ($execucoes | ForEach-Object { $_.amostras[0].privada_mb })
        privada_45s_mb = Get-Mediana ($execucoes | ForEach-Object { $_.amostras[1].privada_mb })
        ws_privado_20s_mb = Get-Mediana ($execucoes | ForEach-Object { $_.amostras[0].ws_privado_mb })
        ws_privado_45s_mb = Get-Mediana ($execucoes | ForEach-Object { $_.amostras[1].ws_privado_mb })
        queda_livre_45s_mb = Get-Mediana ($execucoes | ForEach-Object { $_.amostras[1].queda_livre_mb })
        janela_s = Get-Mediana ($execucoes | ForEach-Object { $_.janela_s })
        paginas_prontas_s = Get-Mediana ($execucoes | ForEach-Object { $_.paginas_prontas_s }) }
    $resultados[$nome].mediana = $med
    $aviso = $execucoes.Count -lt $Repeticoes ? " ($($execucoes.Count) de $Repeticoes)" : ''
    $linhas += "| $nome$aviso | $($med.processos_45s) | $($med.privada_20s_mb) | $($med.privada_45s_mb) | $($med.ws_privado_20s_mb) | $($med.ws_privado_45s_mb) | $($med.queda_livre_45s_mb) | $($med.janela_s) | $($med.paginas_prontas_s) |"
}
$linhas += '', 'Privada: memória que o motor reservou para si (PrivateMemorySize64). WS privado: a parte dela que está na RAM.'
foreach ($nome in $resultados.Keys) { foreach ($e in $resultados[$nome].erros) { $linhas += "- ${nome}: $e" } }

[ordered]@{
    limitacoes = $limites
    maquina = [ordered]@{ sistema = $so.Caption; versao = $so.Version; ram_gb = $ram; processadores = $nucleos }
    motores = @($motores.Values | ForEach-Object { [ordered]@{ nome = $_.Nome; versao = $_.Versao; sha256 = $_.Sha256 } })
    repeticoes = $Repeticoes
    instantes_s = $instantes
    laudo = Split-Path $laudo -Leaf
    resultados = $resultados
} | ConvertTo-Json -Depth 10 | Set-Content (Join-Path $PSScriptRoot 'resultado.json') -Encoding utf8NoBOM

$linhas | Write-Host
foreach ($nome in $resultados.Keys) {
    foreach ($e in @($resultados[$nome].execucoes) | Select-Object -Last 1) {
        Write-Host "${nome}: $(($e.amostras[1].detalhe | ForEach-Object { "$($_.tipo) $($_.ws_privado_mb)" }) -join ', ')"
    }
}
if ($env:GITHUB_STEP_SUMMARY) { $linhas | Add-Content $env:GITHUB_STEP_SUMMARY -Encoding utf8NoBOM }
Remove-Item $base -Recurse -Force -ErrorAction SilentlyContinue
if ($falhou) { exit 1 }
