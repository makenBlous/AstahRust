# 从仓库根目录的 .env 加载环境，再启动桌面程序。
$root = Split-Path -Parent $PSScriptRoot
$envFile = Join-Path $root ".env"
if (-not (Test-Path $envFile)) {
  throw "缺少 $envFile。请复制 .env.example 为 .env。"
}
Get-Content $envFile | ForEach-Object {
  $line = $_.Trim()
  if ($line -eq "" -or $line.StartsWith("#")) { return }
  $pair = $line.Split("=", 2)
  if ($pair.Count -eq 2) {
    Set-Item -Path "Env:$($pair[0].Trim())" -Value $pair[1].Trim()
  }
}
if ($env:MINGW_BIN) { $env:PATH = "$env:MINGW_BIN;$env:PATH" }
if ($env:NODE_BIN) { $env:PATH = "$env:NODE_BIN;$env:PATH" }
if ($env:RUSTUP_TOOLCHAIN) { $env:RUSTUP_TOOLCHAIN = $env:RUSTUP_TOOLCHAIN }
Set-Location (Join-Path $root "apps\canvas")
npm run tauri dev
exit $LASTEXITCODE
