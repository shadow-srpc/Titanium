@echo off
setlocal
cd /d "%~dp0"

rem Compact builds are gone. Remove an old copy so it is not uploaded by mistake.
if exist "target\release\PowerGuard Compact.exe" (
  del /q "target\release\PowerGuard Compact.exe"
  if errorlevel 1 (
    echo Could not remove the old PowerGuard Compact.exe.
    exit /b 1
  )
)
if exist "target\release\PowerGuard.exe" (
  del /q "target\release\PowerGuard.exe"
  if errorlevel 1 (
    echo Could not remove the old PowerGuard.exe.
    exit /b 1
  )
)
if exist "target\release\TitaniumGuard.exe" (
  del /q "target\release\TitaniumGuard.exe"
  if errorlevel 1 (
    echo Close Titanium Guard first, then run this again.
    exit /b 1
  )
)

rem Cargo cannot use a space in a binary target name, so the setup program is
rem built as installer.exe and copied to the name users see.
cargo build --release --bins
if errorlevel 1 (
  echo Build failed.
  exit /b 1
)

move /y "target\release\powerguard.exe" "target\release\TitaniumGuard.exe" >nul
if errorlevel 1 (
  echo Could not create "TitaniumGuard.exe".
  exit /b 1
)

move /y "target\release\installer.exe" "target\release\Titanium Guard Installer.exe" >nul
if errorlevel 1 (
  echo Could not create "Titanium Guard Installer.exe".
  exit /b 1
)

move /y "target\release\uninstaller.exe" "target\release\Titanium Guard Uninstaller.exe" >nul
if errorlevel 1 (
  echo Could not create "Titanium Guard Uninstaller.exe".
  exit /b 1
)

if not exist "target\release\titanium.exe" (
  echo titanium.exe was not built.
  exit /b 1
)
move /y "target\release\titanium.exe" "target\release\Titanium.exe" >nul
if errorlevel 1 (
  echo Could not create "Titanium.exe".
  exit /b 1
)

if not exist "target\release\titanium_notes.exe" (
  echo titanium_notes.exe was not built.
  exit /b 1
)
move /y "target\release\titanium_notes.exe" "target\release\TitaniumNotes.exe" >nul
if errorlevel 1 (
  echo Could not create "TitaniumNotes.exe".
  exit /b 1
)

if not exist "target\release\titanium_calculator.exe" (
  echo titanium_calculator.exe was not built.
  exit /b 1
)
move /y "target\release\titanium_calculator.exe" "target\release\TitaniumCalculator.exe" >nul
if errorlevel 1 (
  echo Could not create "TitaniumCalculator.exe".
  exit /b 1
)

if not exist "target\release\titanium_player.exe" (
  echo titanium_player.exe was not built.
  exit /b 1
)
move /y "target\release\titanium_player.exe" "target\release\TitaniumPlayer.exe" >nul
if errorlevel 1 (
  echo Could not create "TitaniumPlayer.exe".
  exit /b 1
)

if not exist "target\release\titanium_photos.exe" (
  echo titanium_photos.exe was not built.
  exit /b 1
)
move /y "target\release\titanium_photos.exe" "target\release\TitaniumPhotos.exe" >nul
if errorlevel 1 (
  echo Could not create "TitaniumPhotos.exe".
  exit /b 1
)

if not exist "target\release\titanium_pack.exe" (
  echo titanium_pack.exe was not built.
  exit /b 1
)
move /y "target\release\titanium_pack.exe" "target\release\TitaniumPack.exe" >nul
if errorlevel 1 (
  echo Could not create "TitaniumPack.exe".
  exit /b 1
)

rem The update helper keeps its short name: Guard looks for updater.exe
rem beside itself. No rename is needed.

if not exist "target\release\updater.exe" (
  echo updater.exe was not built.
  exit /b 1
)

if not exist "target\release\rollback.exe" (
  echo rollback.exe was not built.
  exit /b 1
)

if not exist "target\release\repair.exe" (
  echo repair.exe was not built.
  exit /b 1
)

if not exist "target\release\tamper.exe" (
  echo tamper.exe was not built.
  exit /b 1
)

rem A copy of the helper for checking the update window. It shows a fake run
rem and changes nothing. Do not upload it with a release.
copy /y "target\release\updater.exe" "target\release\tester-updater.exe" >nul
if errorlevel 1 (
  echo Could not create "tester-updater.exe".
  exit /b 1
)

echo.
echo Ready to upload:
echo   target\release\TitaniumGuard.exe
echo   target\release\Titanium.exe
echo   target\release\TitaniumNotes.exe
echo   target\release\TitaniumCalculator.exe
echo   target\release\TitaniumPlayer.exe
echo   target\release\TitaniumPhotos.exe
echo   target\release\TitaniumPack.exe
echo   target\release\Titanium Guard Installer.exe
echo   target\release\Titanium Guard Uninstaller.exe
echo   target\release\updater.exe
echo   target\release\rollback.exe
echo   target\release\repair.exe
echo.
echo Test windows (do not upload):
echo   target\release\tester-updater.exe
echo   target\release\tamper.exe
