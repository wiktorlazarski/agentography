#requires -Version 5.1
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ($env:OS -ne 'Windows_NT') {
    throw 'Use this installer on Windows. macOS and Linux use install.sh.'
}

$name = 'agentography'
# Keep the existing install marker and lock for upgrades from the previous name.
$id = 'io.github.wiktorlazarski.engineering-agents-marketplace'
$binaryName = $name
$executable = "$binaryName.exe"
$applications = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Programs'
$startMenu = [Environment]::GetFolderPath('Programs')
if ($env:EAM_INSTALL_ROOT) {
    $installRoot = [IO.Path]::GetFullPath($env:EAM_INSTALL_ROOT)
    $applications = Join-Path $installRoot 'Programs'
    $startMenu = Join-Path $installRoot 'Start Menu'
}

$destination = Join-Path $applications $name
$shortcut = Join-Path $startMenu "$name.lnk"
$target = Join-Path $destination $executable
$shell = New-Object -ComObject WScript.Shell

function Test-AppDirectory($path) {
    $existing = Get-Item -LiteralPath $path -Force
    $marker = Join-Path $path '.app-id'
    return ($existing.PSIsContainer -and
        -not ($existing.Attributes -band [IO.FileAttributes]::ReparsePoint) -and
        (Test-Path -LiteralPath $marker -PathType Leaf) -and
        -not ((Get-Item -LiteralPath $marker -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -and
        ([string](Get-Content -LiteralPath $marker -Raw)).Trim() -eq $id)
}

function Test-AppShortcut($path, $expectedTarget) {
    $existing = Get-Item -LiteralPath $path -Force
    if ($existing.PSIsContainer -or ($existing.Attributes -band [IO.FileAttributes]::ReparsePoint)) { return $false }
    $actualTarget = $shell.CreateShortcut($path).TargetPath
    if ($actualTarget -ceq $expectedTarget) { return $true }
    if ($actualTarget -ne $expectedTarget) { return $false }
    # Case alone can distinguish two different installations in a case-sensitive directory.
    $actualDir = Get-InstalledPath ([IO.Path]::GetDirectoryName($actualTarget))
    $expectedDir = Get-InstalledPath ([IO.Path]::GetDirectoryName($expectedTarget))
    return ($actualDir -and $expectedDir -and
        [IO.Path]::GetFileName($actualDir) -ceq [IO.Path]::GetFileName($expectedDir) -and
        [IO.Path]::GetFileName($actualTarget) -ceq [IO.Path]::GetFileName($expectedTarget))
}

function Get-InstalledPath($path) {
    if (-not (Test-Path -LiteralPath $path)) { return }
    # Enumerating returns the spelling on disk, even on a case-insensitive volume.
    $leaf = [IO.Path]::GetFileName($path)
    $entries = [IO.Directory]::GetFileSystemEntries([IO.Path]::GetDirectoryName($path), $leaf)
    foreach ($entry in $entries) {
        if ([IO.Path]::GetFileName($entry) -ceq $leaf) { return $entry }
    }
    if ($entries.Count -eq 1) { return $entries[0] }
    throw "Cannot identify the installation path at $path"
}

function Assert-Destination {
    if ((Test-Path -LiteralPath $destination) -and -not (Test-AppDirectory $destination)) {
        throw "Found an unrelated application at $destination"
    }
    if ((Test-Path -LiteralPath $shortcut) -and -not (Test-AppShortcut $shortcut $target)) {
        throw "Found an unrelated application shortcut at $shortcut"
    }
}

function Remove-LegacyInstallation($legacyName, $legacyExe, $legacyIcon) {
    $legacyDir = Join-Path $applications $legacyName
    $legacyShortcut = Join-Path $startMenu "$legacyName.lnk"
    try {
        $existingDir = Get-InstalledPath $legacyDir
        $existingShortcut = Get-InstalledPath $legacyShortcut
        $legacyExists = $existingDir -and [IO.Path]::GetFileName($existingDir) -cne $name
        $owned = $legacyExists -and (Test-AppDirectory $legacyDir)
        $ownedShortcut = ($owned -or -not $legacyExists) -and $existingShortcut -and
            [IO.Path]::GetFileName($existingShortcut) -cne "$name.lnk" -and
            (Test-AppShortcut $legacyShortcut (Join-Path $legacyDir $legacyExe))
        if ($owned) {
            # Deleting the executable first leaves a running old installation in place.
            [IO.File]::Delete((Join-Path $legacyDir $legacyExe))
            [IO.File]::Delete((Join-Path $legacyDir $legacyIcon))
            $extra = Get-ChildItem -LiteralPath $legacyDir -Force | Where-Object { $_.Name -ne '.app-id' }
            if ($extra) {
                Write-Warning "Extra files remain in the previous application folder at $legacyDir."
            } else {
                [IO.File]::Delete((Join-Path $legacyDir '.app-id'))
                [IO.Directory]::Delete($legacyDir)
            }
        }
        if ($ownedShortcut) {
            [IO.File]::Delete($legacyShortcut)
        }
    } catch {
        Write-Warning "Could not finish removing the previous installation. Close $legacyName and rerun install.ps1. $_"
    }
}

Assert-Destination
$build = $null
$stage = $null
$stagedShortcut = $null
$backupShortcut = $null
$lock = $null
$published = $false
$committed = $false
Push-Location -LiteralPath $PSScriptRoot

try {
    $binary = $env:EAM_INSTALL_BINARY
    if (-not $binary) {
        if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
            throw 'Install Rust with rustup before running this installer.'
        }
        $build = Join-Path ([IO.Path]::GetTempPath()) "eam-build-$([Guid]::NewGuid())"
        [void][IO.Directory]::CreateDirectory($build)
        Write-Host "Building $name"
        & cargo install --path . --bin $binaryName --locked --no-track --quiet --root $build
        if ($LASTEXITCODE -ne 0) { throw 'The desktop build failed.' }
        $binary = Join-Path $build "bin\$executable"
    }
    if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) {
        throw "The desktop executable was not found at $binary"
    }

    [void][IO.Directory]::CreateDirectory($applications)
    [void][IO.Directory]::CreateDirectory($startMenu)
    $lockPath = Join-Path $applications ".$id.install-lock"
    [void](New-Item -ItemType Directory -Path $lockPath)
    $lock = $lockPath
    Assert-Destination

    $stage = Join-Path $applications ".eam-install-$([Guid]::NewGuid())"
    $incoming = Join-Path $stage 'incoming'
    $previous = Join-Path $stage 'previous'
    [void][IO.Directory]::CreateDirectory($incoming)
    Copy-Item -LiteralPath $binary -Destination (Join-Path $incoming $executable)
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'assets\app-icon.ico') -Destination (Join-Path $incoming 'AppIcon.ico')
    Set-Content -LiteralPath (Join-Path $incoming '.app-id') -Value $id -Encoding Ascii

    $existingDir = Get-InstalledPath $destination
    $existingShortcut = Get-InstalledPath $shortcut
    if ($existingDir) { [IO.Directory]::Move($existingDir, $previous) }
    [IO.Directory]::Move($incoming, $destination)
    $published = $true

    if (-not $existingShortcut -or [IO.Path]::GetFileName($existingShortcut) -cne "$name.lnk" -or
        $shell.CreateShortcut($existingShortcut).TargetPath -cne $target) {
        $stagedShortcut = Join-Path $startMenu ".eam-install-$([Guid]::NewGuid()).lnk"
        $link = $shell.CreateShortcut($stagedShortcut)
        $link.TargetPath = $target
        $link.WorkingDirectory = $destination
        $link.IconLocation = "$(Join-Path $destination 'AppIcon.ico'),0"
        $link.Description = 'Browse and install project components'
        $link.Save()
        if ($existingShortcut) {
            $backupShortcut = Join-Path $startMenu ".eam-previous-$([Guid]::NewGuid()).lnk"
            [IO.File]::Move($existingShortcut, $backupShortcut)
        }
        [IO.File]::Move($stagedShortcut, $shortcut)
    }
    $committed = $true

    Remove-LegacyInstallation 'Agentography' $executable 'AppIcon.ico'
    Remove-LegacyInstallation 'Agent Part Picker' 'agent-part-picker.exe' 'AppIcon.ico'
    Remove-LegacyInstallation 'Engineering Agents Marketplace' 'engineering-agents-marketplace.exe' 'Marketplace.ico'
    Write-Output "Installed $destination"
} finally {
    $preserveStage = $false
    if ($stage -and -not $committed) {
        try {
            if ($published) { [IO.Directory]::Move($destination, $incoming) }
            if (Test-Path -LiteralPath $previous) { [IO.Directory]::Move($previous, $existingDir) }
        } catch {
            $preserveStage = $true
            Write-Warning "Installation could not be rolled back. Check $stage before removing it."
        }
    }
    if ($backupShortcut -and [IO.File]::Exists($backupShortcut)) {
        if ($committed) {
            Remove-Item -LiteralPath $backupShortcut -Force -ErrorAction Continue
        } else {
            try { [IO.File]::Move($backupShortcut, $existingShortcut) }
            catch { Write-Warning "Previous shortcut remains at $backupShortcut." }
        }
    }
    if ($stage -and -not $preserveStage -and (Test-Path -LiteralPath $stage)) {
        Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction Continue
    }
    if ($build) { Remove-Item -LiteralPath $build -Recurse -Force -ErrorAction Continue }
    if ($stagedShortcut -and (Test-Path -LiteralPath $stagedShortcut)) {
        Remove-Item -LiteralPath $stagedShortcut -Force -ErrorAction Continue
    }
    if ($lock) {
        try {
            [IO.Directory]::Delete($lock)
        } catch {
            Write-Warning "Installer lock remains at $lock."
        }
    }
    Pop-Location
}
