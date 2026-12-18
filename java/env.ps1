# Sets JAVA_HOME, PATH and GRADLE_USER_HOME for this PowerShell process only (nothing global is changed), using the
# JDK 25 and the Gradle cache of the Java proof. Dot-source it:  . .\java\env.ps1
# Set HYDROLOGY_JAVA_PROOF to your own folder holding tools\jdk-25* and .gradle-home; the default is the
# original machine's layout (Horizons\java-proof beside the repository).
$proof = if ($env:HYDROLOGY_JAVA_PROOF) { $env:HYDROLOGY_JAVA_PROOF } else { 'C:\Users\James Vickers\Desktop\Projects\Horizons\java-proof' }
$java = $PSScriptRoot
$env:JAVA_HOME = "$proof\tools\jdk-25.0.5.1+2"
$env:GRADLE_USER_HOME = "$proof\.gradle-home"
$env:PATH = "$env:JAVA_HOME\bin;$env:PATH"
if (-not (Test-Path "$env:JAVA_HOME\bin\java.exe")) { Write-Warning "No JDK at $env:JAVA_HOME (see java-proof\SETUP.md)" }
Write-Host "JAVA_HOME=$env:JAVA_HOME, GRADLE_USER_HOME=$env:GRADLE_USER_HOME (this process only)"
