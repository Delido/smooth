# https://pve.proxmox.com/pve-docs/api-viewer: machines, containers and the computers they run on.
$server = Address $settings.server
if (-not $server -or -not $settings.token) { throw 'Settings are missing' }
$auth = @{ Authorization = "PVEAPIToken=$($settings.token.Trim() -replace '^PVEAPIToken=')" }
$print = [string]$settings.certificate

if ($act) {
    # 'start pve qemu 100'
    $do, $node, $type, $id = $act -split ' '
    $null = Fetch "$server/api2/json/nodes/$node/$type/$id/status/$do" $auth 'POST' '' $print
    Say 'Done'
    return
}
function Size([double]$Bytes) { "$([Math]::Round($Bytes / 1GB, 1)) GB" }
$all = @((Fetch "$server/api2/json/cluster/resources" $auth 'GET' '' $print).data)
foreach ($m in $all | Where-Object { $_.type -in 'qemu', 'lxc' -and -not $_.template } | Sort-Object @{ e = { $_.status -ne 'running' } }, name) {
    $on = $m.status -eq 'running'
    $at = "$($m.node) $($m.type) $($m.vmid)"
    $page = Open-It "$server/#v1:0:=$($m.type)%2F$($m.vmid)" 'Open in Proxmox'
    $console = Open-It "$server/?console=$(if ($m.type -eq 'lxc') { 'lxc&xtermjs=1' } else { 'kvm&novnc=1' })&vmid=$($m.vmid)&vmname=$(Encode $m.name)&node=$($m.node)" 'Console'
    $do = if ($on) { $page, $console, (Again "shutdown $at" 'Shut down'), (Again "reboot $at" 'Restart') } else { $page, (Again "start $at" 'Start now') }
    $sub = @($m.vmid, $m.node, $m.status)
    if ($on) { $sub += "$([Math]::Round($m.cpu * 100)) %", "$(Size $m.mem) / $(Size $m.maxmem)" }
    Item $m.name ($sub -join ' · ') $(if ($on) { 'ok' } else { 'server' }) @($do + (Copy-It "$($m.vmid)" 'Copy the number'))
}
foreach ($n in $all | Where-Object { $_.type -eq 'node' }) {
    Item $n.node "$($n.status) · $([Math]::Round($n.cpu * 100)) % · $(Size $n.mem) / $(Size $n.maxmem)" 'server' @(Open-It "$server/#v1:0:=node%2F$($n.node)" 'Open in Proxmox')
}
foreach ($s in $all | Where-Object { $_.type -eq 'storage' }) {
    Item $s.storage "$($s.node) · $(Size $s.disk) / $(Size $s.maxdisk)" 'EDA2' @(Open-It "$server/#v1:0:=storage%2F$($s.node)%2F$($s.storage)" 'Open in Proxmox')
}
