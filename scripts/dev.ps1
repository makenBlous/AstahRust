<#
.SYNOPSIS
从仓库根目录的 .env 加载环境变量，预检本地工具链后启动 AstahRust 桌面开发模式.
#>
[CmdletBinding()]
param(
    # 透传给 tauri dev 的额外参数.
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$ForwardArgs
)

$ErrorActionPreference = "Stop"

# 兼容各种调用方式确定仓库根目录（scripts 目录的上一级）.
$root = Split-Path -Parent $PSScriptRoot
$envFile = Join-Path $root ".env"
$envExampleFile = Join-Path $root ".env.example"

# 若 .env 不存在且存在 .env.example，则自动复制初始化并提示.
if (-not (Test-Path -LiteralPath $envFile -PathType Leaf)) {
    if (Test-Path -LiteralPath $envExampleFile -PathType Leaf) {
        Copy-Item -LiteralPath $envExampleFile -Destination $envFile
        Write-Host "[dev.ps1] 未检测到 .env，现已自动从 .env.example 复制生成: $envFile" -ForegroundColor Yellow
    } else {
        throw "缺少 $envFile 且未找到模板文件 $envExampleFile，无法初始化本地环境配置."
    }
}

# 安全逐行读取 .env 并注入当前进程环境变量.
foreach ($rawLine in (Get-Content -LiteralPath $envFile -Encoding UTF8)) {
    $line = $rawLine.Trim()
    if ([string]::IsNullOrWhiteSpace($line) -or $line.StartsWith("#")) {
        continue
    }

    $eqIdx = $line.IndexOf("=")
    if ($eqIdx -le 0) {
        continue
    }

    $key = $line.Substring(0, $eqIdx).Trim()
    $val = $line.Substring($eqIdx + 1).Trim()

    # 去除值外围成对包裹的单引号或双引号.
    if ($val.Length -ge 2) {
        $firstChar = $val[0]
        $lastChar = $val[$val.Length - 1]
        if (($firstChar -eq '"' -and $lastChar -eq '"') -or ($firstChar -eq "'" -and $lastChar -eq "'")) {
            $val = $val.Substring(1, $val.Length - 2)
        }
    }

    if (-not [string]::IsNullOrWhiteSpace($key)) {
        [System.Environment]::SetEnvironmentVariable($key, $val, "Process")
    }
}

# 辅助函数：仅当目录存在且尚未位于 PATH 前段时，将其前置加入当前进程 PATH.
function Add-PathPrefixIfMissing {
    param(
        [string]$DirectoryPath
    )

    if ([string]::IsNullOrWhiteSpace($DirectoryPath)) {
        return
    }
    if (-not (Test-Path -LiteralPath $DirectoryPath -PathType Container)) {
        return
    }

    $normalizedTarget = [System.IO.Path]::GetFullPath($DirectoryPath).TrimEnd('\', '/')
    $currentEntries = @()
    if (-not [string]::IsNullOrWhiteSpace($env:PATH)) {
        $currentEntries = $env:PATH -split ';' | Where-Object { -not [string]::IsNullOrWhiteSpace($_) }
    }

    # 检查前 3 个 PATH 条目中是否已包含目标目录，避免重复运行脚本导致无限前置.
    $headEntries = $currentEntries | Select-Object -First 3
    foreach ($entry in $headEntries) {
        try {
            $normalizedEntry = [System.IO.Path]::GetFullPath($entry.Trim()).TrimEnd('\', '/')
            if ($normalizedEntry.Equals($normalizedTarget, [System.StringComparison]::OrdinalIgnoreCase)) {
                return
            }
        } catch {
            if ($entry.Trim().TrimEnd('\', '/').Equals($normalizedTarget, [System.StringComparison]::OrdinalIgnoreCase)) {
                return
            }
        }
    }

    if ([string]::IsNullOrWhiteSpace($env:PATH)) {
        $env:PATH = $DirectoryPath
    } else {
        $env:PATH = "$DirectoryPath;$env:PATH"
    }
}

# 按逆序前置，使最终 PATH 前段顺序为: MINGW_BIN -> NODE_BIN -> ~/.cargo/bin
$cargoBin = Join-Path $HOME ".cargo\bin"
Add-PathPrefixIfMissing -DirectoryPath $cargoBin
Add-PathPrefixIfMissing -DirectoryPath $env:NODE_BIN
Add-PathPrefixIfMissing -DirectoryPath $env:MINGW_BIN

# 确保指定的 CARGO_TARGET_DIR 生效.
if (-not [string]::IsNullOrWhiteSpace($env:CARGO_TARGET_DIR)) {
    [System.Environment]::SetEnvironmentVariable("CARGO_TARGET_DIR", $env:CARGO_TARGET_DIR, "Process")
}

# 预检 cargo 与 npm.cmd 可用性（显式使用 npm.cmd，规避 pwsh 受限执行策略拦截 npm.ps1）.
if (-not (Get-Command "cargo" -ErrorAction SilentlyContinue)) {
    $headPath = ($env:PATH -split ';' | Select-Object -First 3) -join ';'
    throw "未检测到 cargo 命令。请先确认已安装 Rust 工具链且确保 $cargoBin 位于 PATH 中（当前 PATH 前部内容为：$headPath）."
}

if (-not (Get-Command "npm.cmd" -ErrorAction SilentlyContinue)) {
    throw "未检测到 npm.cmd 命令。请检查 .env 中的 NODE_BIN 配置项（当前值：'$($env:NODE_BIN)'）是否指向有效的 Node.js 安装根目录."
}

# 检查前端依赖目录是否存在.
$canvasDir = Join-Path $root "apps\canvas"
$nodeModulesDir = Join-Path $canvasDir "node_modules"
if (-not (Test-Path -LiteralPath $nodeModulesDir -PathType Container)) {
    throw "未检测到前端依赖目录: $nodeModulesDir. 请先进入 apps\canvas 目录执行 'npm.cmd install' 安装依赖后再试."
}

# 切换至 apps\canvas 启动 Tauri 开发模式，并在退出或 Ctrl+C 中断时自动恢复原工作目录.
$exitCode = 0
Push-Location -LiteralPath $canvasDir
try {
    & npm.cmd run tauri dev @ForwardArgs
    if ($null -ne $LASTEXITCODE) {
        $exitCode = $LASTEXITCODE
    }
} finally {
    Pop-Location
}

exit $exitCode
