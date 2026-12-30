# The API of BookStack, see /api/docs on your own server. Without words: the pages that were changed last.
$server = Address $settings.server
if (-not $server -or -not $settings.id -or -not $settings.token) { throw 'Settings are missing' }
$auth = @{ Authorization = "Token $($settings.id.Trim()):$($settings.token.Trim())" }

function Line([string]$Title, [string]$Sub, [string]$Kind, [string]$Url) {
    # Only what is really there, whatever the answer says.
    if (-not $Url.StartsWith("$server/", [StringComparison]::OrdinalIgnoreCase)) { return }
    $glyph = if ($Kind -eq 'page') { 'file' } elseif ($Kind -eq 'bookshelf') { 'folder' } else { 'book' }
    $do = @(Open-It $Url)
    if ($Kind -eq 'page') { $do += Open-It "$Url/export/pdf" 'Open as PDF' }
    Item $Title $Sub $glyph ($do + (Copy-It $Url 'Copy the address'))
}
if ($query) {
    foreach ($r in (Fetch "$server/api/search?query=$(Encode $query)&count=25" $auth).data) {
        Line $r.name ((@($r.book.name, $r.chapter.name, (Day $r.updated_at)) | Where-Object { $_ }) -join ' · ') $r.type $r.url
    }
} else {
    foreach ($p in (Fetch "$server/api/pages?sort=-updated_at&count=25" $auth).data) {
        Line $p.name (Day $p.updated_at) 'page' "$server/books/$($p.book_slug)/page/$($p.slug)"
    }
}
