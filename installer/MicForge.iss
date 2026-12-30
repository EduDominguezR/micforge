#define AppName "MicForge"
#ifndef AppVersion
#define AppVersion "0.1.0"
#endif
#ifndef MicForgeExe
#define MicForgeExe "..\dist\MicForge.exe"
#endif

[Setup]
AppId={{9C3E2A71-6B4A-4D7E-9E31-1C0A5B7D2F44}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=MicForge
DefaultDirName={localappdata}\Programs\MicForge
DefaultGroupName=MicForge
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=MicForge-Setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\assets\micforge.ico
UninstallDisplayIcon={app}\MicForge.exe
CloseApplications=yes

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "Crear un acceso directo en el escritorio"; Flags: unchecked
Name: "autostart"; Description: "Iniciar MicForge con Windows, minimizado en la bandeja"; Flags: unchecked

[Files]
Source: "{#MicForgeExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\*"; DestDir: "{app}\assets"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\tools\quitar-eq-musica.ps1"; DestDir: "{app}\tools"; Flags: ignoreversion
; LEEME bilingüe: se entrega también como documentación instalada.
Source: "..\LEEME.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\config.example.toml"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\MicForge"; Filename: "{app}\MicForge.exe"
Name: "{autodesktop}\MicForge"; Filename: "{app}\MicForge.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; \
    ValueName: "MicForge"; ValueData: """{app}\MicForge.exe"" --autostart"; \
    Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\MicForge.exe"; Description: "Abrir MicForge"; Flags: nowait postinstall skipifsilent

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ConfigDir: string;
  ResultCode: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    if MsgBox('¿Quitar también el EQ de música de la configuración de Equalizer APO?' + #13#10 +
              'Se guardará una copia del archivo de configuración, se retirará la línea Include de MicForge y se borrará micforge_music.txt.',
              mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    begin
      if not Exec('powershell.exe',
                   '-NoProfile -ExecutionPolicy Bypass -File "' + ExpandConstant('{app}\tools\quitar-eq-musica.ps1') + '" -Yes',
                   '', SW_SHOW, ewWaitUntilTerminated, ResultCode) or (ResultCode <> 0) then
        MsgBox('No se pudo quitar el EQ de música de Equalizer APO.' + #13#10 +
               'Ejecuta antes de borrar la carpeta: tools\quitar-eq-musica.ps1',
               mbError, MB_OK);
    end;
  end;
  if CurUninstallStep = usPostUninstall then
  begin
    ConfigDir := ExpandConstant('{userappdata}\MicForge');
    if DirExists(ConfigDir) then
      if MsgBox('¿Eliminar también la configuración y los presets de MicForge?' + #13#10 +
                'Si eliges No, se conservarán para una futura instalación.',
                mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
        DelTree(ConfigDir, True, True, True);
  end;
end;
