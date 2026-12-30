[Setup]
AppId=org.crownos.MigrationAssistant
AppName=CrownOS Migration Assistant
AppVersion={#Version}
AppPublisher=CrownOS
AppPublisherURL=https://crownos.org/
SourceDir={#Stage}
OutputBaseFilename=migration-windows
DefaultDirName={autopf}\CrownOS Migration Assistant
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed={#Allowed}
ArchitecturesInstallIn64BitMode={#Allowed}
Compression=lzma2
SolidCompression=yes
SignTool=CrownSign
SignedUninstaller=yes
SignedUninstallerDir={#Stage}
UninstallDisplayIcon={app}\migration-assistant.exe

[Files]
Source: "migration-assistant.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "impeller.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "libEGL.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "libGLESv2.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE.sdk.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE.angle.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\CrownOS Migration Assistant"; Filename: "{app}\migration-assistant.exe"
