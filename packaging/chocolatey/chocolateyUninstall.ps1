$ErrorActionPreference = 'Stop'

$installDir = Join-Path $env:LOCALAPPDATA 'Programs\SerialToKey'
$uninstaller = Join-Path $installDir 'unins000.exe'

if (Test-Path -LiteralPath $uninstaller) {
    $process = Start-Process -FilePath $uninstaller -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait -PassThru
    if ($process.ExitCode -notin @(0, 1)) {
        throw "SerialToKey uninstaller exited with code $($process.ExitCode)."
    }
}
