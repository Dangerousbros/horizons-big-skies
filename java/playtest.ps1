# Puts a ready-to-play copy of the pack in a folder of its own, for a playtest in the real Minecraft launcher:
#   mods\            Ranges, Big Skies, Horizon Wilds (built now), Fabric API and Sodium (the versions the pack is built against)
#   optional-mods\   Distant Horizons, if its jar is in the Gradle cache (move it into mods\ to play with it)
#   MODS-SHA1.txt    each jar's SHA-1
# Only the pack's own jars and the two it needs are replaced in mods\; saves, options and anything else in the folder
# are kept. Nothing outside the folder is touched (the launcher and .minecraft are left alone).
# Usage:  powershell -File java\playtest.ps1 -Dest "C:\...\Horizons\java-playtest-rc1"
param([Parameter(Mandatory = $true)][string]$Dest)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\env.ps1" | Out-Null

& "$PSScriptRoot\gradlew.bat" -p $PSScriptRoot ':ranges:jar' ':big-skies:jar' ':wilds:jar' --no-daemon --console=plain -q
if ($LASTEXITCODE -ne 0) { throw "the mods did not build (exit $LASTEXITCODE)" }

$toml = Get-Content "$PSScriptRoot\gradle\libs.versions.toml" -Raw
function Get-Version([string]$name) {
	if ($toml -match "(?m)^$([regex]::Escape($name))\s*=\s*`"([^`"]+)`"") { return $Matches[1] }
	throw "no version '$name' in libs.versions.toml"
}
$cache = Join-Path $env:GRADLE_USER_HOME 'caches\modules-2\files-2.1'
function Find-CachedJar([string]$group, [string]$module, [string]$version) {
	$jar = Get-ChildItem (Join-Path $cache "$group\$module\$version") -Recurse -Filter '*.jar' -ErrorAction SilentlyContinue |
		Where-Object { $_.Name -notmatch '-sources|-javadoc' } | Select-Object -First 1
	if (-not $jar) { throw "$module $version is not in the Gradle cache; build the pack once first" }
	return $jar
}

$mods = Join-Path $Dest 'mods'
$optional = Join-Path $Dest 'optional-mods'
New-Item -ItemType Directory -Force $mods, $optional | Out-Null
# Take out the pack's earlier jars (and the old Fabric API and Sodium), so two versions never load at once.
Get-ChildItem $mods -Filter '*.jar' | Where-Object { $_.Name -match '^(ranges|big_skies|wilds|fabric-api|sodium)-' } | Remove-Item

$jars = @(
	(Get-ChildItem "$PSScriptRoot\ranges\build\libs" -Filter 'ranges-*.jar'),
	(Get-ChildItem "$PSScriptRoot\big-skies\build\libs" -Filter 'big_skies-*.jar'),
	(Get-ChildItem "$PSScriptRoot\wilds\build\libs" -Filter 'wilds-*.jar'),
	(Find-CachedJar 'net.fabricmc.fabric-api' 'fabric-api' (Get-Version 'fabric-api')),
	(Find-CachedJar 'maven.modrinth' 'sodium' (Get-Version 'sodium'))
) | Where-Object { $_.Name -notmatch '-sources' }
foreach ($j in $jars) { Copy-Item $j.FullName $mods }

$dh = Get-ChildItem $cache -Recurse -Filter '*.jar' -ErrorAction SilentlyContinue |
	Where-Object { $_.FullName -match 'distanthorizons' -and $_.FullName -notmatch 'distanthorizonsapi' -and $_.Name -notmatch '-sources' } |
	Sort-Object LastWriteTime -Descending | Select-Object -First 1
if ($dh) { Get-ChildItem $optional -Filter '*.jar' | Remove-Item; Copy-Item $dh.FullName $optional }

$lines = foreach ($f in (Get-ChildItem $mods, $optional -Filter '*.jar')) {
	'{0}  {1}\{2}' -f (Get-FileHash $f.FullName -Algorithm SHA1).Hash, $f.Directory.Name, $f.Name
}
Set-Content (Join-Path $Dest 'MODS-SHA1.txt') $lines -Encoding utf8
$lines
Write-Host "Playtest pack in $Dest (Minecraft $(Get-Version 'minecraft'), Fabric Loader $(Get-Version 'fabric-loader'))"
