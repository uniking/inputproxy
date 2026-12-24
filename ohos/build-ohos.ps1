param(
  [ValidateSet("debug", "release")]
  [string]$BuildMode = "debug"
)

$ErrorActionPreference = "Stop"

$RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$OhosDir = $PSScriptRoot
$DevEcoHome = if ($env:DEVECO_STUDIO_HOME) { $env:DEVECO_STUDIO_HOME } else { "C:\Program Files\Huawei\DevEco Studio" }

$NodeDir = Join-Path $DevEcoHome "tools\node"
$OhpmBin = Join-Path $DevEcoHome "tools\ohpm\bin\ohpm.bat"
$HvigorwBin = Join-Path $DevEcoHome "tools\hvigor\bin\hvigorw.bat"
$SdkHome = Join-Path $DevEcoHome "sdk"

if (-not (Test-Path $HvigorwBin)) {
  throw "未找到 hvigorw: $HvigorwBin，请确认已安装 DevEco Studio 或设置 DEVECO_STUDIO_HOME"
}

Write-Host "==> [1/3] 构建 React 前端 (npm run build)..."
Push-Location $RootDir
try {
  npm run build
  if ($LASTEXITCODE -ne 0) { throw "前端构建失败" }
} finally {
  Pop-Location
}

Write-Host "==> [2/3] 同步前端产物与图标到 HarmonyOS rawfile..."
$RawWebDir = Join-Path $OhosDir "entry\src\main\resources\rawfile\web"
if (Test-Path $RawWebDir) {
  Remove-Item $RawWebDir -Recurse -Force
}
New-Item -ItemType Directory -Path $RawWebDir -Force | Out-Null
Copy-Item -Path (Join-Path $RootDir "dist\*") -Destination $RawWebDir -Recurse -Force

$IconSrc = Join-Path $RootDir "src-tauri\icons\128x128@2x.png"
foreach ($dst in @(
  (Join-Path $OhosDir "AppScope\resources\base\media\app_icon.png"),
  (Join-Path $OhosDir "entry\src\main\resources\base\media\icon.png"),
  (Join-Path $OhosDir "entry\src\main\resources\base\media\startIcon.png")
)) {
  $parent = Split-Path $dst -Parent
  if (-not (Test-Path $parent)) { New-Item -ItemType Directory -Path $parent -Force | Out-Null }
  Copy-Item -Path $IconSrc -Destination $dst -Force
}

Write-Host "==> [3/3] 编译 HarmonyOS HAP ($BuildMode)..."
$env:DEVECO_SDK_HOME = $SdkHome
$env:PATH = "$NodeDir;$(Join-Path $DevEcoHome 'tools\ohpm\bin');$(Join-Path $DevEcoHome 'tools\hvigor\bin');$env:PATH"

Push-Location $OhosDir
try {
  & $OhpmBin install --all
  if ($LASTEXITCODE -ne 0) { throw "ohpm install 失败" }

  & $HvigorwBin clean --no-daemon
  & $HvigorwBin assembleHap --mode module -p product=default -p buildMode=$BuildMode --no-daemon
  if ($LASTEXITCODE -ne 0) { throw "hvigorw assembleHap 编译失败" }
} finally {
  Pop-Location
}

$OutDir = Join-Path $OhosDir "entry\build\default\outputs\default"
Write-Host "==> 构建完成！输出目录: $OutDir"
Get-ChildItem $OutDir -Filter "*.hap" -ErrorAction SilentlyContinue | Select-Object FullName, Length
