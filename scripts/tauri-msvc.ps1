param(
  [ValidateSet('dev', 'build')]
  [string]$Mode = 'build',
  [switch]$NoBundle
)

$ErrorActionPreference = 'Stop'

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path $vswhere)) {
  throw 'vswhere.exe not found. Install Visual Studio Build Tools with C++ tools.'
}

$vsPath = (& $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath | Select-Object -First 1)
if (-not $vsPath) {
  throw 'MSVC tools not found. Install the "Desktop development with C++" workload.'
}

$vcvars = Join-Path $vsPath 'VC\Auxiliary\Build\vcvars64.bat'
$viteBin = Join-Path $env:LOCALAPPDATA 'vite-plus\bin'
$suffix = if ($Mode -eq 'build' -and $NoBundle) { ' --no-bundle' } else { '' }
$line = 'call "{0}" >nul && set "PATH={1};%PATH%" && pnpm tauri {2}{3}' -f $vcvars, $viteBin, $Mode, $suffix

& cmd.exe /d /s /c $line
exit $LASTEXITCODE
