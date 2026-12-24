@echo off
setlocal EnableDelayedExpansion
rem Build with cmd only (no PowerShell). Version YYYYMMDD_HHMMSS from system date; date order must be Y/M/D.
cd /d "%~dp0"
set "P=C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools"
rem Some locales prefix the weekday to %date%; drop a first word that does not start with a digit.
set "DT=%date%"
for /f "tokens=1*" %%a in ("%date%") do echo(%%a| findstr /r "^[0-9]" >nul || set "DT=%%b"
for /f "tokens=1-3 delims=/-. " %%a in ("%DT%") do (set "Y=%%a" & set "M=%%b" & set "D=%%c")
for /f "tokens=1-3 delims=:., " %%a in ("%time: =0%") do (set "H=%%a" & set "N=%%b" & set "S=%%c")
set "V=%Y%%M%%D%_%H%%N%%S%"
set /a MMDD=(1%M%-100)*100+(1%D%-100), HM=(1%H%-100)*100+(1%N%-100), SS=1%S%-100
if not exist build mkdir build
> build\version.h echo #define BUILD_VER_STR "%V%"
>> build\version.h echo #define BUILD_VER_NUM %Y%,%MMDD%,%HM%,%SS%
call "%P%\VC\Auxiliary\Build\vcvars64.bat" >nul 2>&1
set "EXE=build\github_repo_backup_x64.exe"
del /q "%EXE%.sha256" 2>nul
set "OK="
rc /nologo /i build /fo build\app.res src\app.rc && cl /nologo /EHsc /std:c++17 /utf-8 /O2 /MT /W4 /DUNICODE /D_UNICODE src\main.cpp build\app.res /Fo:build\main.obj /Fe:build\github_repo_backup_x64.exe /link /MACHINE:X64 /MANIFEST:EMBED /SUBSYSTEM:WINDOWS user32.lib gdi32.lib comctl32.lib shell32.lib ole32.lib advapi32.lib comdlg32.lib gdiplus.lib uxtheme.lib dwmapi.lib 2>&1 && set "OK=1"
del /q build\main.obj build\app.res build\version.h 2>nul
if not defined OK exit /b 1
rem Sign with the self-signed cert in CurrentUser\My; skip on machines without it. Sign before hashing.
set "CERT=GitHubRepoBackup Self-Signed"
certutil -user -store My "%CERT%" >nul 2>&1
if !errorlevel! neq 0 (
    echo WARNING: certificate "%CERT%" not found, exe is NOT signed.
) else (
    signtool sign /q /fd sha256 /n "%CERT%" /tr http://timestamp.digicert.com /td sha256 "%EXE%" || exit /b 1
)
rem Write SHA256 (sha256sum format) only after a successful build.
set "H="
for /f "skip=1 delims=" %%h in ('certutil -hashfile "%EXE%" SHA256') do if not defined H set "H=%%h"
> "%EXE%.sha256" echo !H: =! *github_repo_backup_x64.exe
