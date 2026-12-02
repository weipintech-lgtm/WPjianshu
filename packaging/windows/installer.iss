; Inno Setup Script for ShareMouse-RS Pro (Windows x86_64 Installer)
#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

[Setup]
AppId={{8D6B4F3A-2E71-4C9A-9D5F-7F2B6C4E1A90}
AppName=ShareMouse-RS Pro
AppVersion={#AppVersion}
AppPublisher=ShareMouse-RS
DefaultDirName={autopf}\ShareMouse-RS
DefaultGroupName=ShareMouse-RS Pro
DisableProgramGroupPage=yes
OutputDir=..\..\dist
OutputBaseFilename=ShareMouse-RS-{#AppVersion}-windows-x86_64-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "firewall"; Description: "Add Windows Firewall rules for LAN discovery & KVM (TCP 59880 / UDP 59881)"; GroupDescription: "Network"

[Files]
Source: "..\..\target\x86_64-pc-windows-msvc\release\sharemouse-rs.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\ShareMouse-RS Pro"; Filename: "{app}\sharemouse-rs.exe"
Name: "{group}\Uninstall ShareMouse-RS Pro"; Filename: "{uninstallexe}"
Name: "{autodesktop}\ShareMouse-RS Pro"; Filename: "{app}\sharemouse-rs.exe"; Tasks: desktopicon

[Run]
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""ShareMouse-RS TCP"" dir=in action=allow protocol=TCP localport=59880"; Flags: runhidden; Tasks: firewall
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""ShareMouse-RS UDP"" dir=in action=allow protocol=UDP localport=59881"; Flags: runhidden; Tasks: firewall
Filename: "{app}\sharemouse-rs.exe"; Description: "{cm:LaunchProgram,ShareMouse-RS Pro}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""ShareMouse-RS TCP"""; Flags: runhidden; RunOnceId: "RemoveFirewallTCP"
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""ShareMouse-RS UDP"""; Flags: runhidden; RunOnceId: "RemoveFirewallUDP"
