param([string]$Tag = "", [switch]$SourceOnly)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$build = Join-Path $root ".build"
$temp = Join-Path $build ([guid]::NewGuid().ToString("N"))
$out = Join-Path $root "artifacts"
$payload = Join-Path $temp "portable"
$src = Join-Path $temp "source"
$wix = Join-Path $build "wix\wix.exe"
function Invoke-Checked {
    $program = $args[0]
    $parameters = $args[1..($args.Length - 1)]
    & $program @parameters
    if ($LASTEXITCODE -ne 0) { throw "$Program failed with exit code $LASTEXITCODE" }
}
function Copy-Source([string]$Relative) {
    $dest = Join-Path $src $Relative
    [void][IO.Directory]::CreateDirectory((Split-Path $dest))
    Copy-Item -LiteralPath (Join-Path $root $Relative) -Destination $dest
}
Push-Location (Join-Path $root "rwnd-overlay")
try {
    if ($SourceOnly) {
        $src = Join-Path $root "GitHub\RWND-Tracker"
        if (Test-Path -LiteralPath (Split-Path $src)) { throw "Move the existing GitHub folder before exporting again." }
        $meta = Invoke-Checked cargo metadata --format-version 1 --locked --offline --no-deps | ConvertFrom-Json
    } else {
        $meta = Invoke-Checked cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
    }
    $version = ($meta.packages | Where-Object name -eq "rwnd-app").version
    if ($version -notmatch '^\d+\.\d+\.\d+$' -or ($Tag -and $Tag -cne "v$version")) { throw "Expected tag v$version" }
    foreach ($path in @(".gitignore","LICENSE",".github\workflows\release.yml","packaging\release.ps1","packaging\tracker.wxs","packaging\verify.ps1","rwnd-overlay\.gitignore","rwnd-overlay\Cargo.toml","rwnd-overlay\Cargo.lock")) {
        Copy-Source $path
    }
    foreach ($doc in "README.md","CHANGELOG.md") {
        if (Test-Path -LiteralPath (Join-Path $root $doc) -PathType Leaf) { Copy-Source $doc }
    }
    foreach ($file in Get-ChildItem assets\fonts -File | Where-Object Extension -In ".ttf",".txt") {
        Copy-Source "rwnd-overlay\assets\fonts\$($file.Name)"
    }
    foreach ($id in $meta.workspace_members) {
        $manifest = ($meta.packages | Where-Object id -eq $id).manifest_path
        $crate = Split-Path $manifest
        $path = "rwnd-overlay\crates\$(Split-Path $crate -Leaf)"
        Copy-Source "$path\Cargo.toml"
        foreach ($sub in "src","examples","tests") {
            if (Test-Path "$crate\$sub") {
                foreach ($file in Get-ChildItem "$crate\$sub" -File -Recurse -Filter "*.rs") {
                    Copy-Source ($file.FullName.Substring($root.Length + 1))
                }
            }
        }
    }
    foreach ($asset in "build.rs","tracker.manifest") {
        Copy-Source "rwnd-overlay\crates\rwnd-app\$asset"
    }
    foreach ($asset in ".gitignore","icons.mjs","LICENSE-lucide","lucide.alpha","package.json") {
        Copy-Source "rwnd-overlay\crates\rwnd-ui\$asset"
    }
    if ($SourceOnly) { Write-Host "Upload the contents of $src"; return }
    if ((Invoke-Checked rustc -vV) -notcontains "host: x86_64-pc-windows-msvc") { throw "Use the x64 MSVC Rust toolchain" }
    $name = "RWND-Tracker-$version"
    $win = "$name-windows-x64"
    Invoke-Checked cargo fmt --all '--' --check
    Invoke-Checked cargo check --locked --message-format=short
    Invoke-Checked cargo clippy --locked --all-targets --message-format=short '--' -D warnings
    Invoke-Checked cargo test --locked -q
    if ($env:CARGO_BUILD_TARGET) { throw "Clear CARGO_BUILD_TARGET for a native Windows build" }
    $appId = ($meta.packages | Where-Object name -eq "rwnd-app").id
    $appBuild = Invoke-Checked cargo build --locked --release -p rwnd-app --bin rwnd-tracker --message-format=json-render-diagnostics | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object package_id -eq $appId
    $exe = $appBuild | Where-Object { $_.reason -eq "compiler-artifact" -and $_.target.name -eq "rwnd-tracker" } | Select-Object -ExpandProperty executable
    $icon = Join-Path ($appBuild | Where-Object reason -eq "build-script-executed").out_dir "tracker.ico"
    if (!(Test-Path -LiteralPath $icon -PathType Leaf)) { throw "Missing tracker icon" }
    if (!$exe) { throw "No tracker executable produced" }
    foreach ($dir in $out,$payload) { [void][IO.Directory]::CreateDirectory($dir) }
    Copy-Item -LiteralPath $exe -Destination $payload
    if (Test-Path -LiteralPath "$src\README.md" -PathType Leaf) { Copy-Item -LiteralPath "$src\README.md" -Destination $payload }
    Copy-Item "$root\LICENSE" "$payload\LICENSE.txt"
    $notice = [Text.StringBuilder]::new()
    foreach ($path in @("crates\rwnd-ui\LICENSE-lucide") + @(Get-ChildItem assets\fonts\*.txt -Name | ForEach-Object { "assets\fonts\$_" })) {
        [void]$notice.AppendLine($path).AppendLine((Get-Content -Raw $path))
    }
    foreach ($pkg in $meta.packages | Sort-Object name,version) {
        if (!$pkg.source) { continue }
        [void]$notice.AppendLine("$($pkg.name) $($pkg.version) | $($pkg.license) | https://crates.io/crates/$($pkg.name)/$($pkg.version)")
        $dir = Split-Path $pkg.manifest_path
        foreach ($file in Get-ChildItem -LiteralPath $dir -File | Where-Object Name -Match '^(LICENSE|LICENCE|COPYING|NOTICE)([._-](MIT|APACHE|APACHE-2.0|ISC|BSD|ZLIB))?(\.md|\.txt)?$' | Sort-Object Name) {
            [void]$notice.AppendLine([IO.File]::ReadAllText($file.FullName))
        }
    }
    [IO.File]::WriteAllText("$payload\NOTICES.txt", $notice.ToString())
    if (!(Test-Path $wix)) {
        Invoke-Checked dotnet tool install wix --tool-path "$build\wix" --version 4.0.6
    }
    Invoke-Checked $wix build "$PSScriptRoot\tracker.wxs" -arch x64 -d "Version=$version" -d "Payload=$payload" -d "Icon=$icon" -intermediateFolder "$temp\obj" -pdbtype none -o "$temp\$win.msi"
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::CreateFromDirectory($payload, "$temp\$win-portable.zip")
    [IO.Compression.ZipFile]::CreateFromDirectory($src, "$temp\$name-source.zip")
    $files = @("$win.msi","$win-portable.zip","$name-source.zip")
    $sums = foreach ($file in $files) {
        $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath "$temp\$file").Hash.ToLowerInvariant()
        "$hash  $file"
    }
    [IO.File]::WriteAllText("$temp\SHA256SUMS.txt", ($sums -join [char]10) + [char]10)
    foreach ($file in $files + "SHA256SUMS.txt") { Copy-Item "$temp\$file" $out -Force }
    Write-Host "Packages ready in $out"
} finally {
    Pop-Location
    if (!$SourceOnly -and (Test-Path -LiteralPath $temp)) {
        $stage = Get-Item -LiteralPath $temp
        if ($stage.Parent.FullName -eq $build -and $stage.Name -match '^[0-9a-f]{32}$' -and !$stage.LinkType -and !$stage.Parent.LinkType) {
            Remove-Item -LiteralPath $stage.FullName -Recurse -Force
        }
    }
}
