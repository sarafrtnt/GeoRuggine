# GeoRuggine - Android development environment (Windows PowerShell)
# Run from the repository root using dot-sourcing:
#   . .\scripts\setup-android.ps1
# This changes environment variables ONLY in the current PowerShell session.

$ErrorActionPreference = 'Stop'

function Resolve-ExistingDirectory {
    param([string[]] $Candidates)
    foreach ($candidate in $Candidates) {
        if ($candidate -and (Test-Path -LiteralPath $candidate -PathType Container)) {
            return (Resolve-Path -LiteralPath $candidate).Path
        }
    }
    return $null
}

# Prefer Android Studio's bundled JDK over an existing JAVA_HOME (which may be Java 8).
$javaCandidates = @(
    $(if ($env:ProgramFiles) { Join-Path $env:ProgramFiles 'Android\Android Studio\jbr' }),
    $env:JAVA_HOME,
    $(if ($env:ProgramFiles) { Join-Path $env:ProgramFiles 'Java\jdk-17' })
)
$javaHome = $null
foreach ($candidate in $javaCandidates) {
    if (-not $candidate -or -not (Test-Path -LiteralPath $candidate -PathType Container)) { continue }
    $javaExe = Join-Path $candidate 'bin\java.exe'
    $releaseFile = Join-Path $candidate 'release'
    if (-not (Test-Path -LiteralPath $javaExe -PathType Leaf)) { continue }
    if (-not (Test-Path -LiteralPath $releaseFile -PathType Leaf)) { continue }
    $versionLine = Get-Content -LiteralPath $releaseFile | Where-Object { $_ -match '^JAVA_VERSION=' } | Select-Object -First 1
    if ($versionLine -match '^JAVA_VERSION="?(?:1\.)?(\d+)') {
        if ([int]$Matches[1] -ge 17) {
            $javaHome = (Resolve-Path -LiteralPath $candidate).Path
            break
        }
    }
}
if (-not $javaHome) {
    throw 'JDK 17 o successivo non trovato. Installa Android Studio (JBR) oppure imposta JAVA_HOME su un JDK compatibile.'
}

$androidHome = Resolve-ExistingDirectory @(
    $env:ANDROID_HOME,
    $env:ANDROID_SDK_ROOT,
    $(if ($env:LOCALAPPDATA) { Join-Path $env:LOCALAPPDATA 'Android\Sdk' })
)
if (-not $androidHome -or -not (Test-Path -LiteralPath (Join-Path $androidHome 'platform-tools'))) {
    throw 'Android SDK non trovato. Installa SDK e Platform-Tools da Android Studio, oppure imposta ANDROID_HOME.'
}

$ndkHome = Resolve-ExistingDirectory @($env:NDK_HOME)
if (-not $ndkHome) {
    $ndkRoot = Join-Path $androidHome 'ndk'
    if (Test-Path -LiteralPath $ndkRoot -PathType Container) {
        $ndkHome = Get-ChildItem -LiteralPath $ndkRoot -Directory |
            Where-Object { $_.Name -match '^\d+(\.\d+)+$' } |
            Sort-Object { try { [version]$_.Name } catch { [version]'0.0' } } -Descending |
            Select-Object -First 1 -ExpandProperty FullName
    }
}
if (-not $ndkHome -or -not (Test-Path -LiteralPath (Join-Path $ndkHome 'source.properties'))) {
    throw 'Android NDK non trovato. Installalo da Android Studio > SDK Manager > SDK Tools > NDK (Side by side).'
}

$env:JAVA_HOME = $javaHome
$env:ANDROID_HOME = $androidHome
$env:NDK_HOME = $ndkHome

# Make this JDK and adb available to tools started from this terminal.
$javaBin = Join-Path $javaHome 'bin'
$adbBin = Join-Path $androidHome 'platform-tools'
$existing = @($env:Path -split ';' | Where-Object {
    $_ -and ($_ -ine $javaBin) -and ($_ -ine $adbBin)
})
$env:Path = (@($javaBin, $adbBin) + $existing) -join ';'

Write-Host 'Ambiente Android pronto per questa sessione PowerShell.' -ForegroundColor Green
Write-Host "JAVA_HOME:    $env:JAVA_HOME"
Write-Host "ANDROID_HOME: $env:ANDROID_HOME"
Write-Host "NDK_HOME:     $env:NDK_HOME"
Write-Host 'Per compilare: cd client; npm run tauri android build -- --debug'
