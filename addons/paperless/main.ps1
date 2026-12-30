# https://docs.paperless-ngx.com/api: documents that contain the words. Without words: those that were added last.
$server = Address $settings.server
if (-not $server -or -not $settings.token) { throw 'Settings are missing' }
$auth = @{ Authorization = "Token $($settings.token.Trim())" }
$search = if ($query) { "query=$(Encode $query)" } else { 'ordering=-added' }
$found = @((Fetch "$server/api/documents/?$search&page_size=25&truncate_content=true" $auth).results)

$names = @{}
if ($found | Where-Object { $_.correspondent }) {
    foreach ($c in (Fetch "$server/api/correspondents/?page_size=1000" $auth).results) { $names[$c.id] = $c.name }
}
foreach ($d in $found) {
    $from = if ($d.correspondent) { $names[$d.correspondent] }
    $sub = (@($from, (Day $d.created), $d.original_file_name) | Where-Object { $_ }) -join ' · '
    $url = "$server/documents/$($d.id)/details"
    Item $d.title $sub 'file' @((Open-It $url), (Open-It "$server/api/documents/$($d.id)/preview/" 'Show the document'), (Open-It "$server/api/documents/$($d.id)/download/" 'Download'), (Copy-It $url 'Copy the address'))
}
