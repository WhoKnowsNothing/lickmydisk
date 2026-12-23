#Requires -Version 7.4
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (-not $IsWindows) { throw 'Requires Windows / 需要 Windows' }
$volume = [IO.DriveInfo]::new([IO.Path]::GetPathRoot($PSScriptRoot))
if ($volume.DriveFormat -ne 'NTFS' -or $volume.DriveType -ne 'Fixed') {
    throw 'Run from a local NTFS drive / 请在本机 NTFS 磁盘上运行'
}
if (-not ('NtfsProbe' -as [type])) { Add-Type -Path (Join-Path $PSScriptRoot 'NtfsProbe.cs') }

$root = Join-Path $PSScriptRoot ('.ntfs-' + [guid]::NewGuid().ToString('N'))
$store = Join-Path $root 'store'
$modules = Join-Path $root 'node_modules'
$original = Join-Path $store '依赖.bin'
$link = Join-Path $modules '依赖.bin'
$junction = Join-Path $modules 'store-alias'
$sparse = Join-Path $root 'sparse.bin'
$drive = $volume.Name.Substring(0, 2)

function Test-BatchedListing([string]$Parent) {
    # Force a second 64 KiB buffer and exercise paths beyond MAX_PATH.
    $wide = Join-Path $Parent ('目录' * 110)
    $names = 1..1024 | ForEach-Object { '样本-{0:D4}.txt' -f $_ }
    $null = New-Item -ItemType Directory -Path $wide
    try {
        foreach ($name in $names) { [IO.File]::Open((Join-Path $wide $name), 'CreateNew').Dispose() }
        $actual = @([NtfsProbe]::Entries($wide) | ForEach-Object Name)
        if (($actual.Count -ne $names.Count) -or (Compare-Object $names $actual -CaseSensitive)) {
            throw 'Incomplete batch listing / 批量枚举不完整'
        }
        return $actual.Count
    } finally {
        foreach ($name in $names) { [IO.File]::Delete((Join-Path $wide $name)) }
        [IO.Directory]::Delete($wide)
    }
}

$null = New-Item -ItemType Directory -Path $root
try {
    $null = New-Item -ItemType Directory -Path $store, $modules
    [IO.File]::WriteAllBytes($original, [Security.Cryptography.RandomNumberGenerator]::GetBytes(4MB))
    $null = New-Item -ItemType HardLink -Path $link -Target $original
    $null = New-Item -ItemType Junction -Path $junction -Target $store
    [NtfsProbe]::CreateSparseSample($sparse)

    $a = [NtfsProbe]::Entries($store) | Where-Object Name -CEQ '依赖.bin'
    $entries = @([NtfsProbe]::Entries($modules))
    $b = $entries | Where-Object Name -CEQ '依赖.bin'
    $alias = $entries | Where-Object Name -CEQ 'store-alias'
    $thin = [NtfsProbe]::Entries($root) | Where-Object Name -CEQ 'sparse.bin'
    $count = [NtfsProbe]::Standard($link).LinkCount
    $sparseBytes = [NtfsProbe]::SparseStorage($sparse)
    if ($a.FileId -eq [guid]::Empty -or $a.FileId -ne $b.FileId -or $count -ne 2 -or
        $a.Length -ne 4MB -or $a.Allocated -le 0 -or $a.Allocated -ne $b.Allocated) {
        throw 'Inconsistent hard link metadata / 硬链接元数据不一致'
    }
    if (-not ($alias.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        $alias.ReparseTag -ne 0xA0000003u) { throw 'Junction not detected / 未识别目录联接' }
    if (-not ($thin.Attributes -band [IO.FileAttributes]::SparseFile) -or
        $thin.Length -ne 64MB -or $sparseBytes -le 0 -or $sparseBytes -ge $thin.Length) {
        throw 'Unexpected sparse allocation / 稀疏文件分配异常'
    }
    $change = [NtfsProbe]::ObserveCreation($root)
    if (-not $change) { throw 'No creation event / 未收到文件创建通知' }

    # This calculation applies only to the two names created above on one volume.
    $group = @($a, $b) | Group-Object FileId
    [pscustomobject]@{
        BatchedEntries = Test-BatchedListing $root
        DirectoryEntryBytes = $a.Length + $b.Length
        UniqueAllocatedBytes = $group.Group[0].Allocated
        HardLinkCount = $count
        EstimateOneNameBytes = if ($count -eq 1) { $b.Allocated } else { 0 }
        EstimateBothNamesBytes = if ($group.Count -eq $count) { $a.Allocated } else { 0 }
        JunctionTag = '0x{0:X8}' -f $alias.ReparseTag
        SparseLogicalBytes = $thin.Length
        SparseDirectoryBytes = $thin.Allocated
        SparseHandleBytes = [NtfsProbe]::Standard($sparse).Allocated
        SparseStorageBytes = $sparseBytes
        CreationObserved = $change
        UsnMetadataOnly = [NtfsProbe]::JournalAccess($drive, $false)
        UsnReadHandle = [NtfsProbe]::JournalAccess($drive, $true)
    } | ConvertTo-Json
} finally {
    # Remove only the known fixture names. Never recurse into the junction or any directory.
    if ([IO.Directory]::Exists($junction)) { [IO.Directory]::Delete($junction) }
    foreach ($file in @($link, $original, $sparse, (Join-Path $root 'change.txt'))) {
        [IO.File]::Delete($file)
    }
    foreach ($dir in @($modules, $store, $root)) {
        if ([IO.Directory]::Exists($dir)) { [IO.Directory]::Delete($dir) }
    }
}
