$ErrorActionPreference = 'Stop'

$installDir = Join-Path $env:LOCALAPPDATA 'Programs\SerialToKey'
$uninstaller = Join-Path $installDir 'unins000.exe'

if (Test-Path -LiteralPath $uninstaller) {
    $process = Start-Process -FilePath $uninstaller -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait -PassThru
    if ($process.ExitCode -ne 0) {
        throw "SerialToKey uninstaller exited with code $($process.ExitCode)."
    }
}
