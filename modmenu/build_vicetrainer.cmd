@echo off
setlocal
pushd core
cargo build --release
if errorlevel 1 exit /b 1
copy /Y target\release\gtavi_modcore.dll ..\GTAVI_ModCore.dll >nul
popd

set CSC=C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe
set WPF=C:\Windows\Microsoft.NET\Framework64\v4.0.30319\WPF
"%CSC%" /nologo /unsafe /target:winexe /out:ViceTrainer.exe /win32icon:ViceTrainer.ico /resource:GTAVI_ModCore.dll /resource:ViceTrainer.ico /r:System.dll,System.Core.dll,System.Xaml.dll,"%WPF%\WindowsBase.dll","%WPF%\PresentationCore.dll","%WPF%\PresentationFramework.dll" GTAVI_ModMenu_WPF.cs
if errorlevel 1 exit /b 1
"%CSC%" /nologo /target:winexe /out:ViceTrainer_Setup_v3.1.exe /win32icon:ViceTrainer.ico /resource:ViceTrainer.exe /resource:GTAVI_ModCore.dll /resource:ViceTrainer.ico /r:System.dll,System.Core.dll,System.Xaml.dll,"%WPF%\WindowsBase.dll","%WPF%\PresentationCore.dll","%WPF%\PresentationFramework.dll" ViceTrainer_Setup.cs
if errorlevel 1 exit /b 1
echo Built ViceTrainer.exe and ViceTrainer_Setup_v3.1.exe successfully.
