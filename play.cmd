@echo off
rem Horizons: Big Skies. The Horizon Skies weather mod, Horizon Ranges big terrain with smooth far terrain, and the
rem Aurora shader, started from one place. Defaults are in settings.txt; words here override them for this start:
rem   play.cmd [WORLD] [ranges or vanilla] [aurora or noaurora] [seed N]
rem A missing world is made with the chosen terrain (a random seed unless given). Keep the game closed while
rem this sets up its home, %APPDATA%\horizon-skies, the first time.
setlocal
set "HERE=%~dp0"
set "BIN=%HERE%bin"
set "HORIZON_HOME=%APPDATA%\horizon-skies"
if defined COLLECTION_HOME set "HORIZON_HOME=%COLLECTION_HOME%"
set "cfg_world=Ranges"
set "cfg_terrain=ranges"
set "cfg_aurora=on"
set "cfg_seed="
if exist "%HERE%settings.txt" (
  for /f "usebackq eol=# tokens=1,* delims==" %%A in ("%HERE%settings.txt") do set "cfg_%%A=%%B"
)

:args
if "%~1"=="" goto ready
if /i "%~1"=="ranges"   ( set "cfg_terrain=ranges" & shift & goto args )
if /i "%~1"=="vanilla"  ( set "cfg_terrain=vanilla" & shift & goto args )
if /i "%~1"=="aurora"   ( set "cfg_aurora=on" & shift & goto args )
if /i "%~1"=="noaurora" ( set "cfg_aurora=off" & shift & goto args )
if /i "%~1"=="seed"     ( set "cfg_seed=%~2" & shift & shift & goto args )
set "cfg_world=%~1"
shift
goto args

:ready
if not exist "%BIN%\horizon-client.exe" ( echo The game is not built yet: run tools\build.cmd & pause & exit /b 1 )
where python >nul 2>nul || ( echo Python 3 is needed: https://www.python.org/downloads/ & pause & exit /b 1 )
if not defined HORIZON_RESOURCES (
  for /d %%D in ("%APPDATA%\horizon-launcher\versions\*") do (
    if exist "%%D\.local\horizon-client\26.3" set "HORIZON_RESOURCES=%%D\.local\horizon-client\26.3"
  )
)
if not defined HORIZON_RESOURCES (
  echo No prepared 26.3 resources found. Open the Horizon launcher once, or set HORIZON_RESOURCES.
  pause & exit /b 1
)
python "%HERE%tools\setup_home.py" "%HORIZON_HOME%" || ( pause & exit /b 1 )

set "SEEDARG="
if defined cfg_seed set "SEEDARG=--seed %cfg_seed%"
if /i "%cfg_terrain%"=="ranges" if not exist "%HORIZON_HOME%\saves\%cfg_world%" (
  python "%HERE%ranges\make_world.py" --world "%cfg_world%" --home "%HORIZON_HOME%" --resources "%HORIZON_RESOURCES%" %SEEDARG% || ( pause & exit /b 1 )
  set "SEEDARG="
)
if exist "%HORIZON_HOME%\saves\%cfg_world%" set "SEEDARG="
rem The game makes a command-line world with seed 0 unless told otherwise; a new world gets a random one.
if not exist "%HORIZON_HOME%\saves\%cfg_world%" if not defined SEEDARG set "SEEDARG=--seed %RANDOM%%RANDOM%%RANDOM%"

set "HORIZON_SHADER_PACK="
if /i "%cfg_aurora%"=="on" set "HORIZON_SHADER_PACK=%HERE%aurora"

echo World %cfg_world%, Aurora %cfg_aurora%
cd /d "%HORIZON_HOME%"
"%BIN%\horizon-ctl.exe" launch --world "%cfg_world%" --creative --wait --game "%BIN%\horizon-client.exe" --resources "%HORIZON_RESOURCES%" %SEEDARG% %HORIZON_EXTRA%
if errorlevel 1 pause
