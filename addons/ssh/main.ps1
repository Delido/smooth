# The hosts of ~/.ssh/config and of the files it includes. Comments above a host tell more about it:
#   # section: Customers     for all that follow
#   # group: Databases       for the next one, like the lines below
#   # tags: prod, linux
#   # description: Primary database
#   # web: https://10.0.0.1:8006
$dir = Join-Path $HOME '.ssh'
$hosts = [Collections.Specialized.OrderedDictionary]::new([StringComparer]::OrdinalIgnoreCase)
$seen = @{}

function Read-Config([string]$File, [int]$Depth) {
    if ($Depth -gt 8 -or $seen[$File] -or -not (Test-Path -LiteralPath $File -PathType Leaf)) { return }
    $seen[$File] = $true
    $section = ''; $next = @{}; $now = @()
    foreach ($raw in [IO.File]::ReadAllLines($File)) {
        $l = $raw.Trim()
        if (-not $l) { continue }
        if ($l -match '^#+\s*(?:-{3,}|={3,})\s*(.+?)\s*(?:-{3,}|={3,})\s*$') { $section = $Matches[1]; continue }
        if ($l -match '^#+\s*(section|group|tags|description|desc|web)\s*:\s*(.*)$') {
            $k = $Matches[1].ToLower(); $v = $Matches[2].Trim()
            if ($k -eq 'section') { $section = $v } else { $next[($k -replace '^desc$', 'description')] = $v }
            continue
        }
        if ($l[0] -eq '#' -or $l -notmatch '^(\S+?)\s*(?:=\s*|\s+)(.*)$') { continue }
        $k = $Matches[1].ToLower(); $v = $Matches[2].Trim()
        switch ($k) {
            'include' {
                foreach ($p in ([regex]::Matches($v, '"([^"]+)"|(\S+)') | ForEach-Object { $_.Groups[1].Value + $_.Groups[2].Value })) {
                    $p = $p -replace '^~(?=[\\/])', $HOME
                    if (-not [IO.Path]::IsPathRooted($p)) { $p = Join-Path $dir $p }
                    Get-ChildItem -Path $p -File -ErrorAction SilentlyContinue | Sort-Object FullName | ForEach-Object { Read-Config $_.FullName ($Depth + 1) }
                }
            }
            'match' { $now = @() }
            'host' {
                $group = if ($next['group']) { $next['group'] } else { $section }
                # What ssh does not take as a name we do not hand to a terminal either.
                $now = @(foreach ($a in $v.Trim('"') -split '\s+') {
                    if ($a -match '^[\w.@:%+=,/~][\w.@:%+=,/~-]*$' -and -not $hosts.Contains($a)) {
                        $hosts[$a] = @{ group = $group; tags = $next['tags']; description = $next['description']; web = $next['web'] }
                        $a
                    }
                })
                $next = @{}
            }
            default { foreach ($a in $now) { if (-not $hosts[$a][$k]) { $hosts[$a][$k] = $v.Trim('"') } } }
        }
    }
}
Read-Config (Join-Path $dir 'config') 0

$terminal = [bool](Get-Command wt.exe -ErrorAction SilentlyContinue)
function In-Terminal([string]$Program, [string]$Name, [string]$Label) {
    if ($terminal) { Run-It 'wt.exe' @('new-tab', '--title', $Name, $Program, $Name) $Label } else { Run-It "$Program.exe" @($Name) $Label }
}
# What belongs together stands together, in the order of the file.
$groups = @($hosts.Keys | ForEach-Object { [string]$hosts[$_].group } | Select-Object -Unique)
foreach ($name in @($groups | ForEach-Object { $g = $_; $hosts.Keys | Where-Object { [string]$hosts[$_].group -eq $g } })) {
    $h = $hosts[$name]
    $at = (@($h['user'], $h['hostname']) | Where-Object { $_ }) -join '@'
    $sub = (@($at, $h['description']) | Where-Object { $_ }) -join ' · '
    $tunnel = $h['sessiontype'] -eq 'none'
    $do = @(In-Terminal 'ssh' $name 'Connect')
    if ($h['web'] -match '^https?://') { $do += Open-It $h['web'] 'Open in the browser' }
    if (-not $tunnel) { $do += In-Terminal 'sftp' $name 'Files (SFTP)' }
    $do += Copy-It "ssh $name" 'Copy the command'
    if ($h['hostname']) { $do += Copy-It $h['hostname'] 'Copy the address' }
    $facts = (Fact 'Address' $h['hostname']), (Fact 'User' $h['user']), (Fact 'Port' $h['port']), (Fact 'Key file' $h['identityfile']), (Fact 'By way of' $h['proxyjump']), (Fact 'Forwarding' $h['localforward']), (Fact 'Tags' $h['tags']), (Fact 'Web' $h['web'])
    Item $name $sub $(if ($tunnel) { 'link' } else { 'server' }) $do -Section $h['group'] -Tag $(if ($tunnel) { 'Tunnel' }) -Facts $facts -Text $h['description']
}
