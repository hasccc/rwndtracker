param([switch]$RunApp)
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$artifacts = Join-Path (Split-Path $PSScriptRoot -Parent) "artifacts"
Push-Location $artifacts
$oldRoaming = $env:APPDATA
$oldLocal = $env:LOCALAPPDATA
try {
    $root=Join-Path $env:TEMP ("rwnd-release-"+[guid]::NewGuid())
    $null=New-Item -ItemType Directory $root
    $lines = Get-Content SHA256SUMS.txt
    if ($lines.Count -ne 3) { throw "Expected three packages" }
    foreach ($line in $lines) {
      if ($line -notmatch '^[a-f0-9]{64}  RWND-Tracker-[0-9.]+-(source\.zip|windows-x64(\.msi|-portable\.zip))$') { throw "Invalid checksum line" }
      $hash,$name=$line -split '  ',2
      if((Get-FileHash -LiteralPath $name).Hash -ne $hash){throw "Invalid $name"}
    }
    $msi=Get-Item (($lines | Where-Object { $_.EndsWith(".msi") }) -split '  ')[1]
    $portable=Get-Item (($lines | Where-Object { $_.EndsWith("-portable.zip") }) -split '  ')[1]
    "Checksums OK"
    $installer=New-Object -ComObject WindowsInstaller.Installer
    $database=$installer.OpenDatabase($msi.FullName,0)
    $view=$database.OpenView('SELECT `Name`, `Target`, `Arguments` FROM `Shortcut`')
    try {
        $view.Execute()
        $link=$view.Fetch()
        if (!$link -or $view.Fetch() -or ($link.StringData(1) -split '\|')[-1] -ne 'RWND Tracker' -or $link.StringData(2) -ne '[#TrackerExe]' -or $link.StringData(3) -ne '--show') {
            throw "Expected one RWND Tracker shortcut with the program icon"
        }
        "One Start menu shortcut OK"
    } finally {
        $view.Close()
    }
    $process=Start-Process msiexec.exe -WindowStyle Hidden -PassThru -Wait -ArgumentList "/a ""$($msi.FullName)"" /qn TARGETDIR=""$root\msi"" /L*v ""$root\extract.log"""
    "Extraction code $($process.ExitCode)"
    if ($process.ExitCode) {throw "Failed MSI extraction $root"}
    Expand-Archive -LiteralPath $portable.FullName -DestinationPath "$root\portable"
    $msiFiles = @(Get-ChildItem "$root\msi" -Recurse -File -Force | Where-Object Extension -ne '.msi')
    if ($msiFiles.Count -ne 1 -or $msiFiles[0].Name -ne 'rwnd-tracker.exe') {
        throw "Expected only rwnd-tracker.exe in the installer"
    }
    if ((Get-FileHash -LiteralPath $msiFiles[0].FullName).Hash -ne (Get-FileHash -LiteralPath "$root\portable\rwnd-tracker.exe").Hash) {
        throw "The MSI and portable executables differ"
    }
    "MSI contains only rwnd-tracker.exe and matches the portable executable"
    if (!$RunApp) { return }
    if (![Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw "Run the optional -RunApp smoke test in an administrator PowerShell session"
    }
    $p=$duplicate=$show=$q=$null
    if(Get-Process rwnd-tracker -ErrorAction SilentlyContinue){throw "Already running"}
    $env:APPDATA="$root\roaming"
    $env:LOCALAPPDATA="$root\local"
    $exe="$root\portable\rwnd-tracker.exe"
    try {
        $p=Start-Process $exe -WindowStyle Hidden -PassThru
        Start-Sleep -Seconds 2
        if($p.HasExited){throw "Premature exit $($p.ExitCode)"}
        $duplicate=Start-Process $exe -WindowStyle Hidden -PassThru
        if (!$duplicate.WaitForExit(5000) -or $duplicate.ExitCode -ne 2){throw "Instance check failed"}
        $show=Start-Process $exe -ArgumentList "--show" -WindowStyle Hidden -PassThru
        if (!$show.WaitForExit(5000) -or $show.ExitCode -ne 0 -or $p.HasExited){throw "Reopen request failed"}
        $q=Start-Process $exe -WindowStyle Hidden -ArgumentList "--quit" -PassThru
        if (!$q.WaitForExit(5000) -or $q.ExitCode -ne 0 -or !$p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw "Quit failed"}
        "Startup, single instance, reopen and quit OK"
    } finally {
        foreach($proc in $p,$duplicate,$show,$q){if($proc -and !$proc.HasExited){Stop-Process -InputObject $proc;$proc.WaitForExit()}}
    }
} finally {
    $env:APPDATA=$oldRoaming
    $env:LOCALAPPDATA=$oldLocal
    Pop-Location
    if ($root -and (Split-Path $root -Leaf) -match '^rwnd-release-[a-f0-9-]{36}$' -and (Split-Path $root -Parent) -eq $env:TEMP.TrimEnd('\')) {
        Remove-Item -LiteralPath $root -Recurse -Force
    }
}
