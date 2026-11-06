@echo off
rem Builds Horizons: Big Skies: the game (the Horizon fork with engine\patches applied) into bin\, the Skies mod
rem into skies\dist\skies, the Rivers mod into rivers\dist\rivers and the Horizon launcher's starter into bin\launcher
rem (add-to-launcher.cmd imports it). Keep the game closed while it copies.
rem   tools\build.cmd [ENGINE]     ENGINE: the fork checkout on its big-skies branch (default %USERPROFILE%\horizon-orbital)
rem Needs Rust (with the wasm32-unknown-unknown target), the Visual Studio C++ build tools and Python 3. The C++
rem tools are found with vswhere; HORIZON_ENV names a script to call instead. ANY_BRANCH=1 builds another branch.
setlocal
set "HERE=%~dp0.."
for %%H in ("%HERE%") do set "HERE=%%~fH"
set "ENGINE=%~1"
if "%ENGINE%"=="" set "ENGINE=%USERPROFILE%\horizon-orbital"
for %%E in ("%ENGINE%\.") do set "ENGINE=%%~fE"
if not exist "%ENGINE%\Cargo.toml" ( echo No Horizon checkout at "%ENGINE%": see README.md, First-time setup. & goto fail )

set "BRANCH="
for /f %%B in ('git -C "%ENGINE%" branch --show-current 2^>nul') do set "BRANCH=%%B"
if /i not "%BRANCH%"=="big-skies" if not defined ANY_BRANCH (
  echo "%ENGINE%" is on "%BRANCH%", not big-skies. Switch to it, or set ANY_BRANCH=1.
  goto fail
)

if defined HORIZON_ENV ( call "%HORIZON_ENV%" || goto fail ) else ( call :vs || goto fail )
where cargo >nul 2>nul || set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

pushd "%ENGINE%" || goto fail
cargo build --release --target-dir "%ENGINE%\target" -p horizon-client --features mods -p cargo-horizon-mod
if errorlevel 1 ( popd & goto fail )
popd
if not exist "%HERE%\bin" mkdir "%HERE%\bin"
for %%F in (horizon-client.exe horizon-ctl.exe) do (
  copy /y "%ENGINE%\target\release\%%F" "%HERE%\bin\" >nul || ( echo Could not copy %%F: is the game running? & goto fail )
)
copy /y "%ENGINE%\LICENSE" "%HERE%\bin\LICENSE-horizon.txt" >nul
copy /y "%ENGINE%\THIRD_PARTY_NOTICES.md" "%HERE%\bin\THIRD_PARTY_NOTICES-horizon.md" >nul

rem The mods build against this checkout's mod SDK (machine-specific, so not in git).
if not exist "%HERE%\skies\mod\.cargo" mkdir "%HERE%\skies\mod\.cargo"
set "SDK=%ENGINE:\=/%/crates/horizon-mod-sdk"
> "%HERE%\skies\mod\.cargo\config.toml" (
  echo # Written by tools\build.cmd: build against the local engine checkout instead of fetching it from GitHub.
  echo [patch."https://github.com/Stink-O/horizon"]
  echo horizon-mod-sdk = { path = "%SDK%" }
)
python "%HERE%\skies\tools\build.py" --cargo-horizon-mod "%ENGINE%\target\release\cargo-horizon-mod.exe" || goto fail
if not exist "%HERE%\rivers\mod\.cargo" mkdir "%HERE%\rivers\mod\.cargo"
copy /y "%HERE%\skies\mod\.cargo\config.toml" "%HERE%\rivers\mod\.cargo\config.toml" >nul
python "%HERE%\rivers\tools\build.py" --cargo-horizon-mod "%ENGINE%\target\release\cargo-horizon-mod.exe" || goto fail
rem The starter the Horizon launcher imports (launcher\): it knows this folder, so it is built for it.
set "BIG_SKIES_ROOT=%HERE%"
cargo build --release --manifest-path "%HERE%\launcher\Cargo.toml" --target-dir "%HERE%\launcher\target" || goto fail
if not exist "%HERE%\bin\launcher" mkdir "%HERE%\bin\launcher"
copy /y "%HERE%\launcher\target\release\horizon-client.exe" "%HERE%\bin\launcher\" >nul || goto fail
echo Built bin\, skies\dist\skies, rivers\dist\rivers and bin\launcher.
exit /b 0

:vs
rem The Visual Studio C++ tools, unless this prompt already has them.
where cl >nul 2>nul && exit /b 0
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSWHERE%" ( echo Visual Studio Build Tools are needed ^(Desktop development with C++^). & exit /b 1 )
set "VS="
for /f "delims=" %%I in ('"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath') do set "VS=%%I"
if not defined VS ( echo No Visual Studio install has the C++ tools ^(Desktop development with C++^). & exit /b 1 )
rem vcvars runs vswhere by name.
for %%D in ("%VSWHERE%") do set "PATH=%PATH%;%%~dpD"
call "%VS%\VC\Auxiliary\Build\vcvars64.bat" >nul
exit /b

:fail
echo Build failed.
echo %cmdcmdline% | find /i "/c" >nul && pause
exit /b 1
