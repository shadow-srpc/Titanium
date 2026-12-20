@echo off
setlocal
cd /d "%~dp0"

rem Seal a plain command list for PowerGuard.
rem
rem   seal-command.cmd                       seals execute_command.txt in place
rem   seal-command.cmd my-list.txt           seals that file into execute_command.txt
rem   seal-command.cmd my-list.txt out.txt   seals that file into out.txt
rem
rem PowerGuard reads execute_command.txt from the repository, so the sealed text
rem belongs in that name. Keep a plain copy under another name, for example
rem commands.txt, because a sealed file cannot be read by hand.
rem
rem command_keys.txt stays on this machine. It holds both private keys and is
rem already in .gitignore.

set "TOOL=target\release\seal_commands.exe"
set "IN=%~1"
set "OUT=%~2"
if "%IN%"=="" set "IN=execute_command.txt"
if "%OUT%"=="" set "OUT=execute_command.txt"

if not exist "%IN%" (
  echo %IN% was not found.
  echo Put the plain command list in %IN%, or give another name:
  echo   seal-command.cmd path\to\list.txt
  exit /b 1
)

if not exist "%TOOL%" (
  where cargo >nul 2>nul
  if errorlevel 1 (
    echo Cargo was not found on PATH, so seal_commands.exe cannot be built.
    echo Build it once with: cargo build --release --bin seal_commands
    exit /b 1
  )
  echo seal_commands.exe is missing. Building it now...
  cargo build --release --bin seal_commands
  if errorlevel 1 (
    echo Build failed.
    exit /b 1
  )
)

if not exist "command_keys.txt" (
  echo command_keys.txt is missing, so new keys are made now.
  "%TOOL%" keygen
  if errorlevel 1 (
    echo Could not make command_keys.txt.
    exit /b 1
  )
  echo.
  echo Build PowerGuard again so the new key goes into the exe:
  echo   make-release.cmd
  echo.
)

"%TOOL%" seal "%IN%" "%OUT%"
if errorlevel 1 (
  echo Sealing failed.
  exit /b 1
)

echo.
echo Check what PowerGuard will run:
echo   "%TOOL%" open "%OUT%"
echo.
echo Commit %OUT%. Keep command_keys.txt private: it holds both private keys.
