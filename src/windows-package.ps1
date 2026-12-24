# Runs only inside the CLI's private staging directory.
$ErrorActionPreference = 'Stop'
$name = $env:UBI_APP_NAME
$version = $env:UBI_APP_VERSION
$publisher = $env:UBI_APP_PUBLISHER
$folder = (Get-Location).Path
& "$env:SystemRoot\System32\makecab.exe" /D CompressionType=MSZIP payload.exe app.cab | Out-Null
if ($LASTEXITCODE) { throw 'Failed to compress the executable' }
function Invoke-MsiMethod($object, $method, [object[]]$values) {
    $object.GetType().InvokeMember($method,'InvokeMethod',$null,$object,$values)
}
function Set-MsiProperty($object, $property, [object[]]$values) {
    $object.GetType().InvokeMember($property,'SetProperty',$null,$object,$values)
}
function Invoke-MsiSql($sql, $record=$null) {
    $view=Invoke-MsiMethod $db OpenView @($sql)
    Invoke-MsiMethod $view Execute @($record)
    Invoke-MsiMethod $view Close @()
}
function Add-MsiRow($table, [object[]]$fields) {
    $columns=($fields | ForEach-Object { '?' }) -join ','
    $record=Invoke-MsiMethod $installer CreateRecord @($fields.Count)
    for ($i=0; $i -lt $fields.Count; $i++) {
        if ($null -ne $fields[$i]) {
            Set-MsiProperty $record StringData @(($i+1),[string]$fields[$i])
        }
    }
    $names = ([regex]::Matches($schemas[$table], '(?:^|, )([A-Za-z_]+) (?:CHAR|SHORT|LONG)') | ForEach-Object { [char]96 + $_.Groups[1].Value + [char]96 }) -join ','
    Invoke-MsiSql "INSERT INTO $table ($names) VALUES ($columns)" $record
}
function Get-AppGuid($kind) {
    $key = "$kind|$publisher|$name".ToLowerInvariant()
    $hash = [Security.Cryptography.SHA256]::Create().ComputeHash([Text.Encoding]::UTF8.GetBytes($key))
    ([guid]::new([byte[]]$hash[0..15])).ToString('B').ToUpperInvariant()
}
$installer=New-Object -ComObject WindowsInstaller.Installer
$db=Invoke-MsiMethod $installer OpenDatabase @([string](Join-Path $folder 'app.msi'),3)
$summary=$db.GetType().InvokeMember('SummaryInformation','GetProperty',$null,$db,@(10))
Set-MsiProperty $summary Property @(2,'Installation Database')
Set-MsiProperty $summary Property @(3,$name)
Set-MsiProperty $summary Property @(4,$publisher)
Set-MsiProperty $summary Property @(7,'Intel;1033')
Set-MsiProperty $summary Property @(9,([guid]::NewGuid().ToString('B').ToUpperInvariant()))
Set-MsiProperty $summary Property @(14,200)
Set-MsiProperty $summary Property @(15,10)
Invoke-MsiMethod $summary Persist @()

$schemas = [ordered]@{
    Property='Property CHAR(72) NOT NULL, Value CHAR(0) NOT NULL PRIMARY KEY Property'
    Directory='Directory CHAR(72) NOT NULL, Directory_Parent CHAR(72), DefaultDir CHAR(255) NOT NULL PRIMARY KEY Directory'
    Component='Component CHAR(72) NOT NULL, ComponentId CHAR(38), Directory_ CHAR(72) NOT NULL, Attributes SHORT NOT NULL, Condition CHAR(255), KeyPath CHAR(72) PRIMARY KEY Component'
    Feature='Feature CHAR(38) NOT NULL, Feature_Parent CHAR(38), Title CHAR(64), Description CHAR(255), Display SHORT, Level SHORT NOT NULL, Directory_ CHAR(72), Attributes SHORT NOT NULL PRIMARY KEY Feature'
    FeatureComponents='Feature_ CHAR(38) NOT NULL, Component_ CHAR(72) NOT NULL PRIMARY KEY Feature_, Component_'
    File='File CHAR(72) NOT NULL, Component_ CHAR(72) NOT NULL, FileName CHAR(255) NOT NULL, FileSize LONG NOT NULL, Version CHAR(72), Language CHAR(20), Attributes SHORT, Sequence SHORT NOT NULL PRIMARY KEY File'
    Media='DiskId SHORT NOT NULL, LastSequence SHORT NOT NULL, DiskPrompt CHAR(64), Cabinet CHAR(255), VolumeLabel CHAR(32), Source CHAR(72) PRIMARY KEY DiskId'
    Shortcut='Shortcut CHAR(72) NOT NULL, Directory_ CHAR(72) NOT NULL, Name CHAR(128) NOT NULL, Component_ CHAR(72) NOT NULL, Target CHAR(72) NOT NULL, Arguments CHAR(255), Description CHAR(255), Hotkey SHORT, Icon_ CHAR(72), IconIndex SHORT, ShowCmd SHORT, WkDir CHAR(72) PRIMARY KEY Shortcut'
    Registry='Registry CHAR(72) NOT NULL, Root SHORT NOT NULL, Key CHAR(255) NOT NULL, Name CHAR(255), Value CHAR(0), Component_ CHAR(72) NOT NULL PRIMARY KEY Registry'
    InstallExecuteSequence='Action CHAR(72) NOT NULL, Condition CHAR(255), Sequence SHORT PRIMARY KEY Action'
    Upgrade='UpgradeCode CHAR(38) NOT NULL, VersionMin CHAR(20), VersionMax CHAR(20), Language CHAR(255), Attributes LONG NOT NULL, Remove CHAR(255), ActionProperty CHAR(72) NOT NULL PRIMARY KEY UpgradeCode,VersionMin,VersionMax,Language,Attributes'
    LaunchCondition='Condition CHAR(255) NOT NULL, Description CHAR(255) NOT NULL PRIMARY KEY Condition'
}
foreach ($table in $schemas.Keys) {
    $definition=$schemas[$table] -creplace '\b([A-Z][a-z][A-Za-z_]*)\b','%$1%'
    Invoke-MsiSql ("CREATE TABLE $table ($definition)".Replace('%',[char]96))
}
$upgrade=Get-AppGuid 'upgrade'
$properties=@{
    ProductName=$name; Manufacturer=$publisher; ProductVersion=$version; ProductLanguage='1033'
    ProductCode=[guid]::NewGuid().ToString('B').ToUpperInvariant(); UpgradeCode=$upgrade
    SecureCustomProperties='OLDERAPP;NEWERAPP'; ARPNOMODIFY='1'
}
foreach ($key in $properties.Keys) { Add-MsiRow Property @($key,$properties[$key]) }
Add-MsiRow Directory @('TARGETDIR',$null,'SourceDir')
Add-MsiRow Directory @('LocalAppDataFolder','TARGETDIR','.')
Add-MsiRow Directory @('ProgramMenuFolder','TARGETDIR','.')
Add-MsiRow Directory @('Programs','LocalAppDataFolder','Programs')
Add-MsiRow Directory @('APPDIR','Programs',"UBIAPP|$name")
Add-MsiRow Component @('App',(Get-AppGuid 'component'),'APPDIR',4,$null,'AppKey')
Add-MsiRow Registry @('AppKey',1,"Software\Ubi\Apps\$upgrade",'Version',$version,'App')
Add-MsiRow Feature @('Main',$null,$name,$null,1,1,$null,0)
Add-MsiRow FeatureComponents @('Main','App')
Add-MsiRow File @('payload.exe','App',"APP.EXE|$name.exe",(Get-Item payload.exe).Length,$null,$null,16384,1)
Add-MsiRow Media @(1,1,$null,'#app.cab',$null,$null)
Add-MsiRow Shortcut @('StartApp','ProgramMenuFolder',"UBIAPP|$name",'App','[#payload.exe]',$null,$name,$null,$null,$null,1,'APPDIR')
Add-MsiRow Upgrade @($upgrade,$null,$version,$null,512,$null,'OLDERAPP')
Add-MsiRow Upgrade @($upgrade,$version,$null,$null,2,$null,'NEWERAPP')
Add-MsiRow LaunchCondition @('NOT NEWERAPP','A newer version is already installed.')
$actions=[ordered]@{
    FindRelatedProducts=25; LaunchConditions=100; CostInitialize=800; FileCost=900; CostFinalize=1000
    InstallValidate=1400; InstallInitialize=1500; RemoveExistingProducts=1501; ProcessComponents=1600
    UnpublishFeatures=1800; RemoveRegistryValues=2600; RemoveShortcuts=3200; RemoveFiles=3500
    InstallFiles=4000; CreateShortcuts=4500; WriteRegistryValues=5000; RegisterUser=6000
    RegisterProduct=6100; PublishFeatures=6300; PublishProduct=6400; InstallFinalize=6600
}
foreach ($action in $actions.Keys) { Add-MsiRow InstallExecuteSequence @($action,$null,$actions[$action]) }
$stream=Invoke-MsiMethod $installer CreateRecord @(1)
Invoke-MsiMethod $stream SetStream @(1,[string](Join-Path $folder 'app.cab'))
Invoke-MsiSql "INSERT INTO _Streams (Name,Data) VALUES ('app.cab',?)" $stream
Invoke-MsiMethod $db Commit @()
