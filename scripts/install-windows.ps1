# Installs what build-windows.py made into .local\bin in the user folder, with the DLLs and camera drivers
# that futschi needs next to it. Runs on Windows; the task "Install (Windows)" in VS Code builds first.
param([string]$To = (Join-Path $HOME '.local\bin'))

$ErrorActionPreference = 'Stop'
$from = Join-Path $PSScriptRoot '..\target\dist\futschi-windows-x86_64'
if (-not (Test-Path "$from\futschi.exe")) { throw 'Nothing to install: run build-windows.py first' }

New-Item -ItemType Directory -Force "$To\lib" | Out-Null
# First, because Windows refuses it while futschi is running, and then nothing else has changed yet.
try { Copy-Item "$from\futschi.exe" $To -Force }
catch [System.IO.IOException], [System.UnauthorizedAccessException] { throw "Close futschi first, then install again: $($_.Exception.Message)" }
Copy-Item "$from\*.dll" $To -Force
# Replaced as a whole: futschi takes the first version it finds in them, which could be an old one.
foreach ($drivers in 'libgphoto2', 'libgphoto2_port') {
    if (Test-Path "$To\lib\$drivers") { Remove-Item "$To\lib\$drivers" -Recurse -Force }
    Copy-Item "$from\lib\$drivers" "$To\lib" -Recurse
}
Write-Output "Installed $To\futschi.exe"
