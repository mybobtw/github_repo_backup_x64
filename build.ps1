$p="C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools"
$n=Get-Date
$v=$n.ToString("yyyyMMdd_HHmmss")
Set-Content version.h "#define BUILD_VER_STR `"$v`"`r`n#define BUILD_VER_NUM $($n.Year),$([int]$n.ToString('MMdd')),$([int]$n.ToString('HHmm')),$($n.Second)" -Encoding ASCII
New-Item -ItemType Directory -Force build | Out-Null
cmd /c "`"$p\VC\Auxiliary\Build\vcvars64.bat`" >nul 2>&1 && rc /nologo app.rc && cl /nologo /EHsc /std:c++17 /utf-8 /O2 /MT /W4 /DUNICODE /D_UNICODE main.cpp app.res /Fe:build\github_repo_backup_x64.exe /link /MACHINE:X64 /MANIFEST:EMBED /SUBSYSTEM:WINDOWS user32.lib gdi32.lib comctl32.lib shell32.lib ole32.lib advapi32.lib comdlg32.lib 2>&1"
Remove-Item main.obj,app.res,version.h -ea 0
