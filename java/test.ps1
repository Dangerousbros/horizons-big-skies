# Builds every mod and runs every headless test (README.md, "Testing") in a Gradle of its own (--no-daemon):
# it leaves no daemon behind and never stops another session's (the Gradle home is shared, so --stop stopped them all).
# Usage:  powershell -File java\test.ps1        (exit code 0 when all pass)
param([string[]]$Extra = @())
. "$PSScriptRoot\env.ps1" | Out-Null
& "$PSScriptRoot\gradlew.bat" -p $PSScriptRoot verifyAll --no-daemon --console=plain @Extra
$code = $LASTEXITCODE
if ($code -eq 0) { Write-Host 'verifyAll: all passed' } else { Write-Host "verifyAll: FAILED (exit $code)" }
exit $code
