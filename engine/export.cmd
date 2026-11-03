@echo off
rem Rewrites engine\patches from the fork's big-skies branch, so this repo shows every engine change.
rem   engine\export.cmd [ENGINE]   default %USERPROFILE%\horizon-orbital
setlocal
set "ENGINE=%~1"
if "%ENGINE%"=="" set "ENGINE=%USERPROFILE%\horizon-orbital"
set "BASE="
if exist "%~dp0BASE.txt" set /p BASE=<"%~dp0BASE.txt"
if not defined BASE ( echo engine\BASE.txt is missing or empty. & goto fail )
git -C "%ENGINE%" rev-parse -q --verify "%BASE%^{commit}" >nul || ( echo %BASE% is not a commit in "%ENGINE%". & goto fail )
git -C "%ENGINE%" rev-parse -q --verify big-skies >nul || ( echo "%ENGINE%" has no big-skies branch. & goto fail )
rem Written aside first, so a failure leaves the old patches in place. Unnumbered (-N), so a new commit
rem leaves the older patches unchanged.
set "OUT=%TEMP%\big-skies-patches-%RANDOM%%RANDOM%"
git -C "%ENGINE%" format-patch -q -N --no-signature %BASE%..big-skies -o "%OUT%" || goto fail
if not exist "%OUT%\*.patch" ( echo big-skies has no commits on top of %BASE%. & goto fail )
if not exist "%~dp0patches" mkdir "%~dp0patches"
del /q "%~dp0patches\*.patch" 2>nul
move /y "%OUT%\*.patch" "%~dp0patches\" >nul
rd "%OUT%" 2>nul
dir /b "%~dp0patches"
exit /b 0

:fail
echo %cmdcmdline% | find /i "/c" >nul && pause
exit /b 1
