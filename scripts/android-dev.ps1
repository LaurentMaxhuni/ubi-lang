param(
    [Parameter(Mandatory)][string]$Serial,
    [string]$Ubi = "ubi",
    [string]$Gradle = "gradle",
    [string]$Adb = "adb",
    [string]$Root = "ubi-ui",
    [string]$Entry = "examples/tasks-mobile.ubi",
    [string]$Profile = "ubi-ui/examples/tasks.json",
    [string]$StateKey = "tasks-v2",
    [switch]$Watch,
    [switch]$Logs
)
$ErrorActionPreference = 'Stop'
function Invoke-AndroidTool {
    rtk proxy @args
    if ($LASTEXITCODE -ne 0) { throw "Tool failed ($LASTEXITCODE) $($args[0])" }
}
function Get-UbiRevision {
    $sources = @(Get-ChildItem -LiteralPath $Root -Filter '*.ubi' -File -Recurse) + @(Get-Item -LiteralPath $Profile)
    ($sources | Sort-Object FullName | ForEach-Object { "$($_.FullName) $($_.LastWriteTimeUtc.Ticks) $($_.Length)" }) -join '|'
}
if ($Watch -and $Logs) { throw "Choose -Watch or -Logs" }
$revision = ''
do {
    $current = Get-UbiRevision
    if ($current -ne $revision) {
        $revision = $current
        try {
            $id = (Get-Content -Raw -LiteralPath $Profile | ConvertFrom-Json).id
            if ($id -cnotmatch '^[a-z][a-z0-9]*(\.[a-z][a-z0-9]*)+$') { throw 'Invalid app id' }
            $out = Join-Path "target/android-dev" ([guid]::NewGuid().ToString('N'))
            Invoke-AndroidTool $Ubi build $Entry --root $Root --backend android --app --ui --mobile-config $Profile --state-key $StateKey --out-dir $out
            Invoke-AndroidTool $Gradle --no-daemon -p "$out/android" assembleDebug
            Invoke-AndroidTool $Adb -s $Serial install -r -t "$out/android/build/outputs/apk/debug/UbiApp-debug.apk"
            Invoke-AndroidTool $Adb -s $Serial shell am start -W -n "$id/dev.ubi.app.MainActivity"
            if ($Logs) {
                $appPid = (& $Adb -s $Serial shell pidof -s $id)
                if ($appPid -notmatch '^\d+$') { throw 'App process not found' }
                Invoke-AndroidTool $Adb -s $Serial logcat "--pid=$appPid"
            }
        } catch {
            if (!$Watch) { throw }
            Write-Warning $_
        }
    }
    if ($Watch) { Start-Sleep -Milliseconds 800 }
} while ($Watch)
