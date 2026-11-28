@echo off
rem Runs cargo in the Visual Studio C++ build environment (found with vswhere, unless this prompt already has it):
rem   tools\cargo.cmd check --manifest-path dev\Cargo.toml
setlocal
where cl >nul 2>nul && goto run
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSWHERE%" ( echo Visual Studio Build Tools are needed ^(Desktop development with C++^). & exit /b 1 )
set "VS="
for /f "delims=" %%I in ('"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath') do set "VS=%%I"
if not defined VS ( echo No Visual Studio install has the C++ tools ^(Desktop development with C++^). & exit /b 1 )
for %%D in ("%VSWHERE%") do set "PATH=%PATH%;%%~dpD"
call "%VS%\VC\Auxiliary\Build\vcvars64.bat" >nul
:run
where cargo >nul 2>nul || set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
cargo %*
exit /b %errorlevel%
