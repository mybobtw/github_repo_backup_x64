@echo off
setlocal EnableDelayedExpansion
rem Build with cmd only (no PowerShell). Version YYYYMMDD_HHMMSS from system date; date order must be Y/M/D.
cd /d "%~dp0"
rem Some locales prefix the weekday to %date%; drop a first word that does not start with a digit.
set "DT=%date%"
for /f "tokens=1*" %%a in ("%date%") do echo(%%a| findstr /r "^[0-9]" >nul || set "DT=%%b"
for /f "tokens=1-3 delims=/-. " %%a in ("%DT%") do (set "Y=%%a" & set "M=%%b" & set "D=%%c")
for /f "tokens=1-3 delims=:., " %%a in ("%time: =0%") do (set "H=%%a" & set "N=%%b" & set "S=%%c")
set "BUILD_VER_STR=%Y%%M%%D%_%H%%N%%S%"
set /a MMDD=(1%M%-100)*100+(1%D%-100), HM=(1%H%-100)*100+(1%N%-100), SS=1%S%-100
set "BUILD_VER_NUM=%Y%,%MMDD%,%HM%,%SS%"
if not exist build mkdir build
set "EXE=build\github_repo_backup_x64.exe"
del /q "%EXE%.sha256" 2>nul
set "P=C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools"
where link.exe >nul 2>&1 || call "%P%\VC\Auxiliary\Build\vcvars64.bat" >nul 2>&1
where signtool.exe >nul 2>&1 || call "%P%\VC\Auxiliary\Build\vcvars64.bat" >nul 2>&1
cargo build --release --target x86_64-pc-windows-msvc --offline || exit /b 1
copy /y "target\x86_64-pc-windows-msvc\release\github_repo_backup_x64.exe" "%EXE%" >nul || exit /b 1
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
