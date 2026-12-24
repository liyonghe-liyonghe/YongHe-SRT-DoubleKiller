# 全量覆盖率（含 Instrumented E2E 合并）—— Windows 桌面会话
# 用法：pwsh -File scripts/coverage_e2e.ps1
# 步骤：
#   1) cargo llvm-cov --workspace --no-report（Rust 单测/集成测试 + CLI 单元测试覆盖率）
#   2) 以 RUSTFLAGS="-C instrument-coverage --cfg=coverage" + TAURI_CONFIG 覆盖（远程调试端口）+
#      feature coverage-hook 构建 debug 应用（dev 构建读取 devUrl=http://127.0.0.1:1420）
#   3) 启动本地静态服务器（dist/）与预置配置（临时字幕目录），运行 e2e/cdp/run_e2e.mjs，优雅关闭应用使 profraw 落盘
#   4) 把 E2E profraw 并入 target/llvm-cov-target，运行 cargo llvm-cov report --object <instr exe>
# 产出：target/coverage-summary.txt / target/coverage-full.lcov / target/coverage-e2e.profraw
param(
    [string]$Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path,
    [int]$CdpPort = 9222,
    [switch]$Offline
)
$ErrorActionPreference = "Stop"
$Root = (Resolve-Path $Root).Path
$cargoNet = @()
if ($Offline) { $cargoNet = @("--offline") }
$pyExe = "python"
$pyArgs = @()
try {
    & python --version 2>$null | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "no python" }
} catch {
    $pyExe = "py"
    $pyArgs = @("-3.12")
}
$tmp = Join-Path $env:TEMP "srt_coverage_e2e"
New-Item -ItemType Directory -Force $tmp | Out-Null
$fixture = Join-Path $tmp "subs"
Get-ChildItem $fixture -Force -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $fixture | Out-Null
$body = "1`r`n00:00:01,000 --> 00:00:02,000`r`n他说：好的好的好的好的！`r`n`r`n2`r`n00:00:03,000 --> 00:00:05,000`r`n普通字幕。`r`n"
Set-Content -Path (Join-Path $fixture "demo.srt") -Value $body -Encoding UTF8

$cfgDir = Join-Path $env:APPDATA "com.srtcleaner.tauri"
New-Item -ItemType Directory -Force $cfgDir | Out-Null
$cfgFile = Join-Path $cfgDir "config.json"
$cfgBackup = Join-Path $cfgDir "config.json.bak_cov"
if (Test-Path $cfgFile) { Copy-Item $cfgFile $cfgBackup -Force }
@{ schema_version = "3.0.0"; dirs = @($fixture); lang = "zh-CN" } | ConvertTo-Json -Depth 5 | Set-Content $cfgFile -Encoding UTF8
Write-Host ("[cov] preset config -> " + $cfgFile + " (dirs=" + $fixture + ")")

$srv = $null
$app = $null
$oldRf = $env:RUSTFLAGS
$oldTc = $env:TAURI_CONFIG
$oldTd = $env:CARGO_TARGET_DIR
$oldPf = $env:LLVM_PROFILE_FILE
$oldCi = $env:CARGO_INCREMENTAL
try {
    Push-Location $Root
    Write-Host "[cov] 1/4 cargo llvm-cov --workspace --no-report"
    # 清掉上一次覆盖率构建残留对象：cargo llvm-cov report 会自动把 target/llvm-cov-target 里所有旧测试二进制一并传入，
    # 旧/新源码行号不一致时同一文件会被计两次（行数虚增、覆盖率被稀释）
    & cargo llvm-cov clean --workspace 2>&1 | Out-Null
    & cargo llvm-cov --workspace --no-report @cargoNet
    if ($LASTEXITCODE -ne 0) { throw "cargo llvm-cov --no-report failed" }

    Write-Host "[cov] 2/4 build instrumented app"
    & npm.cmd run build | Out-Null
    & node e2e/cdp/build_config.mjs | Out-Null
    $env:TAURI_CONFIG = Get-Content "e2e/cdp/.tauri.e2e.gen.json" -Raw
    $env:RUSTFLAGS = "-C instrument-coverage --cfg=coverage"
    $env:CARGO_TARGET_DIR = (Join-Path $Root "target\e2e-cov")
    # 插桩构建必须关闭增量编译，否则复用增量缓存可能产生重复覆盖率映射（行数/区域数虚增）
    $env:CARGO_INCREMENTAL = "0"
    & cargo build -p yonghe-srt-doublekiller --bin yonghe-srt-doublekiller --features coverage-hook @cargoNet
    if ($LASTEXITCODE -ne 0) { throw "instrumented app build failed" }

    Write-Host "[cov] 3/4 serve dist + run E2E"
    $srvArgs = @() + $pyArgs + @("-m", "http.server", "1420", "--bind", "127.0.0.1", "--directory", "dist")
    $srv = Start-Process -FilePath $pyExe -ArgumentList $srvArgs -PassThru -WindowStyle Hidden
    Start-Sleep -Seconds 2
    Get-ChildItem $tmp -Filter "e2e_*.profraw" -ErrorAction SilentlyContinue | Remove-Item -Force
    $env:LLVM_PROFILE_FILE = (Join-Path $tmp "e2e_%p_%m.profraw")
    $app = Start-Process -FilePath (Join-Path $Root "target\e2e-cov\debug\yonghe-srt-doublekiller.exe") -WorkingDirectory $Root -PassThru
    Start-Sleep -Seconds 6
    $env:E2E_EXPECT_DIR = "subs"
    & node e2e/cdp/run_e2e.mjs
    if ($LASTEXITCODE -ne 0) {
        $logDir = Join-Path $env:LOCALAPPDATA "com.srtcleaner.tauri\logs"
        if (Test-Path $logDir) {
            Get-ChildItem $logDir -File | Sort-Object LastWriteTime -Descending | Select-Object -First 1 | ForEach-Object {
                Write-Host ("[cov] app log: " + $_.FullName)
                Get-Content $_.FullName -Tail 40 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host ("  " + $_) }
            }
        }
        throw "E2E failed"
    }
    $closed = $app.CloseMainWindow()
    $exited = $app.WaitForExit(8000)
    Write-Host ("[cov] close window=$closed exited=$exited profile=" + $env:LLVM_PROFILE_FILE)
    if (-not $exited) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue }
    Start-Sleep -Seconds 1
    $profiles = Get-ChildItem $tmp -Filter "e2e_*.profraw" | Sort-Object Length -Descending
    if (-not $profiles -or $profiles.Count -lt 1) {
        Write-Host ("[cov] files under tmp: " + ((Get-ChildItem $tmp -Force -ErrorAction SilentlyContinue | ForEach-Object { $_.Name }) -join ', '))
        throw "E2E profraw not generated"
    }
    $covTarget = Join-Path $Root "target\llvm-cov-target"
    Get-ChildItem $covTarget -Filter "e2e*.profraw" -ErrorAction SilentlyContinue | Remove-Item -Force
    Copy-Item $profiles[0].FullName (Join-Path $covTarget "e2e.profraw") -Force
    Copy-Item $profiles[0].FullName (Join-Path $Root "target\coverage-e2e.profraw") -Force

    Write-Host "[cov] 4/4 report (merged E2E object)"
    # 报告阶段必须清除上面为 instrumented 构建设置的环境变量，否则 cargo-llvm-cov 会去 e2e-cov\llvm-cov-target 找 profraw
    $env:CARGO_TARGET_DIR = $null
    $env:RUSTFLAGS = $null
    $env:TAURI_CONFIG = $null
    $env:CARGO_INCREMENTAL = $null
    $instrExe = Join-Path $Root "target\e2e-cov\debug\yonghe-srt-doublekiller.exe"
    $summary = & cargo llvm-cov report --summary-only --object $instrExe 2>&1
    if ($LASTEXITCODE -ne 0) { throw "cargo llvm-cov report failed: $summary" }
    $summary | Out-File -FilePath (Join-Path $Root "target\coverage-summary.txt") -Encoding UTF8
    & cargo llvm-cov report --lcov --output-path (Join-Path $Root "target\coverage-full.lcov") --object $instrExe | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "cargo llvm-cov report --lcov failed" }
    $summary | Select-Object -Last 6
    Write-Host "[cov] done -> target/coverage-summary.txt"
} finally {
    if ($app -and -not $app.HasExited) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue }
    if ($srv -and -not $srv.HasExited) { Stop-Process -Id $srv.Id -Force -ErrorAction SilentlyContinue }
    if (Test-Path $cfgBackup) { Move-Item $cfgBackup $cfgFile -Force } elseif (Test-Path $cfgFile) { Remove-Item $cfgFile -Force }
    $env:RUSTFLAGS = $oldRf
    $env:TAURI_CONFIG = $oldTc
    $env:CARGO_TARGET_DIR = $oldTd
    $env:LLVM_PROFILE_FILE = $oldPf
    $env:CARGO_INCREMENTAL = $oldCi
    Pop-Location -ErrorAction SilentlyContinue
}
