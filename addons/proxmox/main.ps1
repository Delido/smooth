# https://pve.proxmox.com/pve-docs/api-viewer: machines, containers, the computers they run on, and where their disks are.
$server = Address $settings.server
if (-not $server -or -not $settings.token) { throw 'Settings are missing' }
$auth = @{ Authorization = "PVEAPIToken=$($settings.token.Trim() -replace '^PVEAPIToken=')" }
$print = [string]$settings.certificate
function Ask([string]$Path, [string]$Method = 'GET', [hashtable]$With = @{}) {
    $body = if ($With.Count) { Pairs $With } else { '' }
    (Fetch "$server/api2/json/$Path" $auth $Method $body $print 'application/x-www-form-urlencoded').data
}
function Part($Used, $Of) { if ([double]$Of -gt 0) { [double]$Used / [double]$Of } else { 0 } }
function Share($Used, $Of) { '{0} / {1}' -f (Size $Used), (Size $Of) }
function Percent($Part) { '{0:0.#} %' -f (100 * [double]$Part) }

if ($act) {
    # 'power shutdown pve qemu 100', 'snap-new pve qemu 100', 'snap-back pve qemu 100 name', 'backup pve 100'
    $what, $w = $act -split ' '
    switch ($what) {
        'power' { $null = Ask "nodes/$($w[1])/$($w[2])/$($w[3])/status/$($w[0])" 'POST' }
        'snap-new' {
            $with = @{ snapname = $form.name -replace '[^\w-]', '_'; description = [string]$form.about }
            if ($form.memory -eq '1') { $with.vmstate = 1 }
            $null = Ask "nodes/$($w[0])/$($w[1])/$($w[2])/snapshot" 'POST' $with
        }
        'snap-back' { $null = Ask "nodes/$($w[0])/$($w[1])/$($w[2])/snapshot/$($w[3])/rollback" 'POST' }
        'snap-delete' { $null = Ask "nodes/$($w[0])/$($w[1])/$($w[2])/snapshot/$($w[3])" 'DELETE' }
        'backup' { $null = Ask "nodes/$($w[0])/vzdump" 'POST' @{ vmid = $w[1]; storage = $form.storage; mode = $form.mode; compress = 'zstd' } }
    }
    Say 'Done'
    return
}
$kind, $of = $page -split ' '

if ($kind -eq 'snap') {
    $at = "$($of[0]) $($of[1]) $($of[2])"
    $fields = @((Field 'name' 'Name' "snap_$(Get-Date -Format 'yyyyMMdd_HHmm')"), (Field 'about' 'Description' -Optional))
    if ($of[1] -eq 'qemu') { $fields += Field 'memory' 'With its memory' '0' @(@('0', 'No'), @('1', 'Yes')) }
    Item 'New snapshot' '' 'E710' @(Again "snap-new $at" 'New snapshot' -Fields $fields) -Own
    foreach ($s in Ask "nodes/$($of[0])/$($of[1])/$($of[2])/snapshot" | Where-Object { $_.name -ne 'current' } | Sort-Object snaptime -Descending) {
        $facts = (Fact 'Created' (Moment $s.snaptime)), (Fact 'With its memory' $(if ($s.vmstate) { 'Yes' } else { 'No' })), (Fact 'Based on' $s.parent)
        Item $s.name (Moment $s.snaptime) 'E81C' @((Again "snap-back $at $($s.name)" 'Go back to it' 'Everything since then is lost.'), (Again "snap-delete $at $($s.name)" 'Delete' 'This cannot be undone.')) -Section 'Snapshots' -Facts $facts -Text $s.description
    }
    return
}
if ($kind -eq 'files') {
    $names = @{}
    foreach ($m in Ask 'cluster/resources?type=vm') { $names[[string]$m.vmid] = $m.name }
    $heads = @{ backup = 'Backups'; iso = 'ISO images'; vztmpl = 'Templates'; images = 'Disks'; rootdir = 'Disks'; snippets = 'Snippets' }
    foreach ($f in Ask "nodes/$($of[0])/storage/$($of[1])/content" | Sort-Object content, @{ e = { $_.ctime }; Descending = $true }) {
        $name = ($f.volid -split '[:/]')[-1]
        $who = $names[[string]$f.vmid]
        $facts = (Fact 'Size' (Size $f.size)), (Fact 'Machine' $(if ($f.vmid) { "$($f.vmid) $who".Trim() })), (Fact 'Created' (Moment $f.ctime)), (Fact 'Format' $f.format), (Fact 'Protected' $(if ($f.protected) { 'Yes' }))
        Item $(if ($f.content -eq 'backup' -and $who) { $who } else { $name }) $(if ($f.content -eq 'backup') { Moment $f.ctime } else { Size $f.size }) $(if ($f.content -eq 'iso') { 'E958' } else { 'EDA2' }) @((Copy-It $f.volid 'Copy the name')) -Section $heads[[string]$f.content] -Facts $facts -Text $f.notes
    }
    return
}
if ($kind -eq 'tasks') {
    foreach ($t in @(Ask 'cluster/tasks') | Sort-Object starttime -Descending | Select-Object -First 60) {
        $tone, $tag = if (-not $t.endtime) { 'wait', 'Running' } elseif ($t.status -eq 'OK') { 'good', 'OK' } else { 'bad', 'Failed' }
        $facts = (Fact 'Started' (Moment $t.starttime)), (Fact 'Duration' $(if ($t.endtime) { Long ($t.endtime - $t.starttime) })), (Fact 'Server' $t.node), (Fact 'User' $t.user)
        Item "$($t.type) $($t.id)".Trim() (Moment $t.starttime) 'wait' @((Open-It $server 'Open in Proxmox'), (Copy-It $t.upid 'Copy the number')) -Tag $tag -Tone $tone -Facts $facts -Text $(if ($t.status -ne 'OK') { $t.status })
    }
    return
}

$all = @(Ask 'cluster/resources')
if ($kind -eq 'storage') {
    foreach ($s in $all | Where-Object { $_.type -eq 'storage' } | Sort-Object node, storage) {
        $p = Part $s.disk $s.maxdisk
        $facts = (Fact 'Used' (Share $s.disk $s.maxdisk) $p), (Fact 'Free' (Size ($s.maxdisk - $s.disk))), (Gap), (Fact 'Server' $s.node), (Fact 'Type' $s.plugintype), (Fact 'Content' ($s.content -replace ',', ', ')), (Fact 'Shared' $(if ($s.shared) { 'Yes' } else { 'No' }))
        Item $s.storage $(if ($s.maxdisk) { Percent $p }) 'EDA2' @((Go-It "files $($s.node) $($s.storage)" 'Show what is in it'), (Open-It "$server/#v1:0:=storage%2F$($s.node)%2F$($s.storage)" 'Open in Proxmox')) -Section $s.node -Facts $facts -Tag $(if ($s.status -ne 'available') { [string]$s.status } elseif ($p -gt 0.9) { 'Nearly full' }) -Tone 'bad'
    }
    return
}
if ($kind -eq 'nodes') {
    foreach ($n in $all | Where-Object { $_.type -eq 'node' } | Sort-Object node) {
        $on = $n.status -eq 'online'
        $own = @($all | Where-Object { $_.type -in 'qemu', 'lxc' -and $_.node -eq $n.node })
        $facts = if ($on) { (Fact 'Processor' "$(Percent $n.cpu) / $($n.maxcpu)" $n.cpu), (Fact 'Memory' (Share $n.mem $n.maxmem) (Part $n.mem $n.maxmem)), (Fact 'Disk' (Share $n.disk $n.maxdisk) (Part $n.disk $n.maxdisk)), (Gap), (Fact 'Running since' (Long $n.uptime)), (Fact 'Machines' "$(@($own | Where-Object status -eq 'running').Count) / $($own.Count)") }
        $web = "$server/#v1:0:=node%2F$($n.node)"
        Item $n.node '' 'server' @((Open-It $web 'Open in Proxmox'), (Open-It "$server/?console=shell&xtermjs=1&node=$($n.node)" 'Console')) -Tag $(if ($on) { 'Online' } else { 'Offline' }) -Tone $(if ($on) { 'good' } else { 'bad' }) -Facts $facts
    }
    return
}

$places = @($all | Where-Object { $_.type -eq 'storage' -and $_.content -match 'backup' })
foreach ($m in $all | Where-Object { $_.type -in 'qemu', 'lxc' -and -not $_.template } | Sort-Object @{ e = { $_.status -ne 'running' } }, name) {
    $on = $m.status -eq 'running'
    $at = "$($m.node) $($m.type) $($m.vmid)"
    $web = Open-It "$server/#v1:0:=$($m.type)%2F$($m.vmid)" 'Open in Proxmox'
    $console = Open-It "$server/?console=$(if ($m.type -eq 'lxc') { 'lxc&xtermjs=1' } else { 'kvm&novnc=1' })&vmid=$($m.vmid)&vmname=$(Encode $m.name)&node=$($m.node)" 'Console'
    $do = if ($on) {
        $web; $console
        Again "power shutdown $at" 'Shut down' 'Shut it down?'
        Again "power reboot $at" 'Restart' 'Restart it?'
        Again "power stop $at" 'Stop at once' 'Like pulling the plug: what is not saved is lost.'
    } else { $web; Again "power start $at" 'Start now' }
    $do = @($do) + (Go-It "snap $at" 'Snapshots')
    $store = @($places | Where-Object { $_.node -eq $m.node } | ForEach-Object { $_.storage })
    if ($store) { $do += Again "backup $($m.node) $($m.vmid)" 'Back up now' -Fields (Field 'storage' 'Storage' '' $store), (Field 'mode' 'How' 'snapshot' @(@('snapshot', 'While it runs'), @('suspend', 'Paused'), @('stop', 'Shut down'))) }
    $do += Copy-It "$($m.vmid)" 'Copy the number'
    $facts = @(Fact 'Number' $m.vmid; Fact 'Type' $(if ($m.type -eq 'lxc') { 'Container' } else { 'Virtual machine' }); Fact 'Server' $m.node)
    if ($on) {
        $facts += Gap
        $facts += Fact 'Processor' "$(Percent $m.cpu) / $($m.maxcpu)" $m.cpu
        $facts += Fact 'Memory' (Share $m.mem $m.maxmem) (Part $m.mem $m.maxmem)
    }
    # Only of containers it is known how full they are.
    $facts += if ($m.disk) { Fact 'Disk' (Share $m.disk $m.maxdisk) (Part $m.disk $m.maxdisk) } else { Fact 'Disk' (Size $m.maxdisk) }
    if ($on) {
        $facts += Gap
        $facts += Fact 'Running since' (Long $m.uptime)
        $facts += Fact 'Received' (Size $m.netin)
        $facts += Fact 'Sent' (Size $m.netout)
    }
    $facts += Fact 'Tags' (([string]$m.tags) -replace ';', ', ')
    Item $m.name "$($m.vmid)$(if ($on) { ' · ' + (Percent $m.cpu) })" $(if ($m.type -eq 'lxc') { 'E7B8' } else { 'server' }) $do -Section $(if ($on) { 'Running' } else { 'Switched off' }) -Tag $(if ($on) { 'Running' } else { 'Switched off' }) -Tone $(if ($on) { 'good' }) -Facts $facts
}
