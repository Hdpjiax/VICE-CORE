@echo off
setlocal
set CSC=C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe
"%CSC%" /nologo /target:winexe /out:ViceCore.exe /win32icon:LowVRAM_Launcher.ico /resource:LowVRAM_Launcher.ico /r:System.dll,System.Drawing.dll,System.Windows.Forms.dll LowVRAM_Launcher.cs
if errorlevel 1 exit /b 1
echo Built ViceCore.exe successfully.
