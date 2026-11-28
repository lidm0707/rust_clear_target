; Inno Setup script for Rust Target Cleaner (Windows x64)
; Version is injected by CI: iscc /DAppVersion=x.y.z
#ifndef AppVersion
#define AppVersion "0.0.0"
#endif

[Setup]
AppName=Rust Target Cleaner
AppVersion={#AppVersion}
AppPublisher=moo
DefaultDirName={autopf}\RustTargetCleaner
DefaultGroupName=Rust Target Cleaner
OutputDir=..\dist
OutputBaseFilename=rust-target-cleaner-{#AppVersion}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
Uninstallable=yes

[Files]
Source: "..\target\release\clear_tui.exe"; DestDir: "{app}"
Source: "..\target\release\clear_gui.exe"; DestDir: "{app}"

[Icons]
Name: "{group}\Rust Target Cleaner (GUI)"; Filename: "{app}\clear_gui.exe"
Name: "{group}\Rust Target Cleaner (TUI)"; Filename: "{app}\clear_tui.exe"
Name: "{autodesktop}\Rust Target Cleaner"; Filename: "{app}\clear_gui.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop icon"; GroupDescription: "Additional icons:"

[Run]
Filename: "{app}\clear_gui.exe"; Description: "Launch Rust Target Cleaner"; Flags: nowait postinstall skipifsilent
