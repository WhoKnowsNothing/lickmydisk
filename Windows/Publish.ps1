#Requires -Version 7.4
$ErrorActionPreference = "Stop"
Push-Location $PSScriptRoot
try {
    $options = @('-c','Release','-r','win-x64','--self-contained','true','-o','artifacts',
        '-p:PublishSingleFile=true','-p:IncludeNativeLibrariesForSelfExtract=true',
        '-p:EnableCompressionInSingleFile=true','-p:DebugType=None','-p:DebugSymbols=false')
    foreach ($project in @("Desktop", "smd")) {
        dotnet publish $project @options
        if ($LASTEXITCODE -ne 0) { throw "Publish failed / 发布失败 $project" }
    }
    Copy-Item -LiteralPath ..\LICENSE -Destination artifacts\LICENSE.txt
    Get-Item -LiteralPath artifacts\SuckMyDisk.exe, artifacts\smd.exe | Select-Object Name, Length
} finally {
    Pop-Location
}
