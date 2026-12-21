@echo off
setlocal
cd /d "%~dp0"

rem Makes the Android APK and copies it to android\TitaniumGuard.apk.
rem It needs a JDK 17, the Android SDK and Gradle. The script looks for the
rem portable copies in %TEMP%\pgandroid first, then for the normal JAVA_HOME,
rem ANDROID_HOME and a gradle on the PATH. No arguments.

set "PGTMP=%TEMP%\pgandroid"

rem ---- Java
if not defined JAVA_HOME (
  for /d %%d in ("%PGTMP%\jdk-*") do set "JAVA_HOME=%%~fd"
)
if defined JAVA_HOME set "PATH=%JAVA_HOME%\bin;%PATH%"
if not defined JAVA_HOME (
  where java >nul 2>nul
  if errorlevel 1 (
    echo No Java found. Install Android Studio, or unpack JDK 17 into %PGTMP%.
    exit /b 1
  )
)

rem ---- Android SDK, with the platform this project compiles against
if not defined ANDROID_HOME if exist "%PGTMP%\sdk\platforms\android-34" set "ANDROID_HOME=%PGTMP%\sdk"
if not defined ANDROID_HOME if exist "%LOCALAPPDATA%\Android\Sdk\platforms\android-34" set "ANDROID_HOME=%LOCALAPPDATA%\Android\Sdk"
if not defined ANDROID_HOME (
  echo No Android SDK found. Install Android Studio, or set ANDROID_HOME.
  exit /b 1
)
set "ANDROID_SDK_ROOT=%ANDROID_HOME%"

rem ---- Gradle
set "GRADLE="
if exist "%PGTMP%\gradle-8.7\bin\gradle.bat" set "GRADLE=%PGTMP%\gradle-8.7\bin\gradle.bat"
if not defined GRADLE if exist "%CD%\android\gradlew.bat" set "GRADLE=%CD%\android\gradlew.bat"
if not defined GRADLE (
  where gradle >nul 2>nul
  if errorlevel 1 (
    echo No Gradle found. Open the android folder in Android Studio once, or unpack Gradle 8.7 into %PGTMP%.
    exit /b 1
  )
  set "GRADLE=gradle"
)

rem ---- the version name, so the file carries it
set "VERRAW="
for /f "tokens=3" %%a in ('findstr /r /c:"versionName =" "android\app\build.gradle.kts"') do set "VERRAW=%%a"
set "VER="
if defined VERRAW set "VER=%VERRAW:"=%"
if not defined VER set "VER=debug"

echo Building the Titanium Guard APK, version %VER%...
echo   Java:   %JAVA_HOME%
echo   SDK:    %ANDROID_HOME%
echo   Gradle: %GRADLE%
echo.

pushd android
call "%GRADLE%" --no-daemon assembleDebug
set "CODE=%ERRORLEVEL%"
popd
if not "%CODE%"=="0" (
  echo.
  echo The build failed. Read the lines above.
  exit /b 1
)

if not exist "android\app\build\outputs\apk\debug\app-debug.apk" (
  echo The build ended, but there is no app-debug.apk.
  exit /b 1
)

copy /y "android\app\build\outputs\apk\debug\app-debug.apk" "android\TitaniumGuard.apk" >nul
if errorlevel 1 (
  echo Could not copy the APK into the android folder.
  exit /b 1
)

echo.
echo Ready: android\TitaniumGuard.apk
echo Copy that file to the phone to install it.
