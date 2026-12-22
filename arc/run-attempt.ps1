[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string]$Version,
    [Parameter(Mandatory)] [string]$PuzzleId,
    [Parameter(Mandatory)] [ValidateRange(1, 2147483647)] [int]$Attempt,
    [Parameter(Mandatory)] [string]$Archive,
    [Parameter(Mandatory)] [string]$Revision
)

$ErrorActionPreference = 'Stop'
if ($Version -cnotin @('ref', 'v1', 'v2') -or $PuzzleId -cnotmatch '^[0-9a-f]{8}$') {
    throw 'Expected ref, v1 or v2 and an eight-character lowercase hexadecimal puzzle ID.'
}

$directory = (New-Item -ItemType Directory -Path (Join-Path $Archive "attempt-$Attempt")).FullName
$manifest = Join-Path $directory 'attempt.json'
$stdout = Join-Path $directory 'stdout.log'
$stderr = Join-Path $directory 'stderr.log'
$archivedLog = Join-Path $directory "$PuzzleId.log.json"
$record = [ordered]@{
    solver = $Version
    puzzle_id = $PuzzleId
    revision = $Revision
    attempt = $Attempt
    started_at = [datetime]::UtcNow.ToString('o')
    status = 'running'
    exit_code = $null
}
[IO.File]::WriteAllText($manifest, ($record | ConvertTo-Json))
New-Item -ItemType File -Path $stdout, $stderr | Out-Null

$previous = $env:DOTENV_CONFIG_PATH
try {
    if ((Test-Path -LiteralPath "$PSScriptRoot\..\.git") -or
        (Test-Path -LiteralPath "$PSScriptRoot\.env")) {
        throw 'Run only in an environment-file-free scratch copy of arc.'
    }
    if (-not (Test-Path -LiteralPath "$PSScriptRoot\data\training\$PuzzleId.json" -PathType Leaf)) {
        throw 'Unknown training puzzle.'
    }
    $logs = switch ($Version) {
        'ref' { "$PSScriptRoot\logs" }
        'v1' { "$PSScriptRoot\v1\logs" }
        'v2' { "$PSScriptRoot\v2\logs" }
    }
    if ($Version -ceq 'v1') {
        $config = Get-Content -Raw -Encoding utf8 -LiteralPath "$PSScriptRoot\v1\arc.config.json" | ConvertFrom-Json
        if ($config.paths.logs -ne 'logs' -or $config.conductor.use -ne 'opencode') {
            throw 'Expected the v1 OpenCode conductor and scratch-local logs.'
        }
    }
    $log = Join-Path $logs "$PuzzleId.log.json"
    if (Test-Path -LiteralPath $log) {
        throw 'A prior run log exists. Prepare a fresh scratch copy.'
    }
    $env:DOTENV_CONFIG_PATH = Join-Path $directory 'absent'
    $bun = (Get-Command bun -CommandType Application).Source
    try {
        $process = Start-Process -FilePath $bun -WorkingDirectory $PSScriptRoot `
            -ArgumentList @('--no-env-file', 'run', $Version, $PuzzleId) `
            -RedirectStandardOutput $stdout -RedirectStandardError $stderr `
            -NoNewWindow -Wait -PassThru
        $record.exit_code = $process.ExitCode
        $process.Dispose()
    }
    finally {
        if (Test-Path -LiteralPath $log -PathType Leaf) {
            Copy-Item -LiteralPath $log -Destination $archivedLog
        }
    }
    $record.status = 'incomplete'
    if (Test-Path -LiteralPath $archivedLog -PathType Leaf) {
        $run = Get-Content -Raw -Encoding utf8 -LiteralPath $archivedLog | ConvertFrom-Json
        if ($run.puzzle_id -cne $PuzzleId -or $run.solver -cne $Version -or
            -not $run.started_at -or [datetimeoffset]$run.started_at -lt [datetimeoffset]$record.started_at) {
            throw 'The run log does not belong to this attempt.'
        }
        if ($run.status -eq 'failed') {
            $record.status = 'failed'
            $record.error = $run.error
        }
        if ($run.status -eq 'completed') {
            $score = if ($Version -ceq 'v1') { $run.outcome.difference } else { $run.difference }
            if ($score -is [long] -or $score -is [int]) {
                $record.difference = $score
                if ($record.exit_code -eq [Math]::Min([long]255, [long]$score)) {
                    $record.status = if ($score -eq 0) { 'match' } else { 'mismatch' }
                }
            }
        }
    }
}
catch {
    $record.status = 'failed'
    $record.error = $_.Exception.Message
}
finally {
    $env:DOTENV_CONFIG_PATH = $previous
    $record.finished_at = [datetime]::UtcNow.ToString('o')
    [IO.File]::WriteAllText($manifest, ($record | ConvertTo-Json))
}

Write-Output "$Version $PuzzleId attempt $Attempt`: $($record.status) ($directory)"
if ($record.status -eq 'match') { exit 0 }
if ($record.exit_code) { exit $record.exit_code }
exit 1
