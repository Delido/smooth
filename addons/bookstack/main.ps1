# The API of BookStack, see /api/docs on your own server. Without words: the pages that were changed last.
$server = Address $settings.server
if (-not $server -or -not $settings.id -or -not $settings.token) { throw 'Settings are missing' }
$auth = @{ Authorization = "Token $($settings.id.Trim()):$($settings.token.Trim())" }

if ($act) {
    # 'page book 3', 'page chapter 4', 'book'
    $what, $in, $id = $act -split ' '
    $new = if ($what -eq 'page') { @{ name = $form.name; markdown = $(if ($form.text) { $form.text } else { ' ' }); "${in}_id" = [int]$id } } else { @{ name = $form.name; description = [string]$form.text } }
    $null = Fetch "$server/api/${what}s" $auth 'POST' (ConvertTo-Json -Compress $new)
    Say 'Done'
    return
}
function New-Page([string]$In) { Again "page $In" 'New page' -Fields (Field 'name' 'Title'), (Field 'text' 'Text' -Optional) }
function Line($What, [string]$Kind, [string]$Url, [string]$Head = '', [string]$Text = '') {
    # Only what is really there, whatever the answer says.
    if (-not $Url.StartsWith("$server/", [StringComparison]::OrdinalIgnoreCase)) { return }
    $glyph = if ($Kind -eq 'page') { 'file' } elseif ($Kind -eq 'bookshelf') { 'folder' } else { 'book' }
    $do = @(
        if ($Kind -eq 'page') { Open-It $Url; Go-It "read $($What.id)" 'Read it here'; Open-It "$Url/export/pdf" 'Open as PDF' }
        elseif ($Kind -in 'book', 'bookshelf') { Go-It "$Kind $($What.id)" 'Show what is in it'; Open-It $Url 'Open in the browser' }
        else { Open-It $Url }
        if ($Kind -in 'book', 'chapter') { New-Page "$Kind $($What.id)" }
        Copy-It $Url 'Copy the address'
    )
    $facts = (Fact 'Book' $What.book.name), (Fact 'Chapter' $What.chapter.name), (Fact 'Created' (Moment $What.created_at)), (Fact 'Changed' (Moment $What.updated_at)), (Fact 'By' $What.updated_by.name), (Fact 'Tags' (@($What.tags | ForEach-Object { "$($_.name) $($_.value)".Trim() }) -join ', '))
    $tag = if ($What.draft) { 'Draft' } elseif ($Kind -eq 'chapter') { 'Chapter' } elseif ($query -and $Kind -eq 'book') { 'Book' } elseif ($query -and $Kind -eq 'bookshelf') { 'Shelf' }
    Item $What.name ((@($What.book.name, (Day $What.updated_at)) | Where-Object { $_ }) -join ' · ') $glyph $do -Section $Head -Tag $tag -Facts $facts -Text $(if ($Text) { $Text } else { $What.description })
}
$kind, $of = $page -split ' '
switch ($kind) {
    'read' {
        $p = Fetch "$server/api/pages/$of" $auth
        $book = Fetch "$server/api/books/$($p.book_id)" $auth
        $url = "$server/books/$($book.slug)/page/$($p.slug)"
        $p | Add-Member book $book -Force
        $text = if ($p.markdown) { $p.markdown } else { Plain $p.html }
        Line $p 'page' $url '' $text
        return
    }
    'book' {
        $b = Fetch "$server/api/books/$of" $auth
        $at = "$server/books/$($b.slug)"
        Item 'New page' '' 'E710' @(New-Page "book $of") -Own
        foreach ($c in $b.contents) {
            if ($c.type -eq 'chapter') { foreach ($p in $c.pages) { Line $p 'page' "$at/page/$($p.slug)" $c.name } } else { Line $c 'page' "$at/page/$($c.slug)" $b.name }
        }
        return
    }
    'bookshelf' {
        foreach ($b in (Fetch "$server/api/shelves/$of" $auth).books) { Line $b 'book' "$server/books/$($b.slug)" }
        return
    }
    'books' {
        Item 'New book' '' 'E710' @(Again 'book' 'New book' -Fields (Field 'name' 'Title'), (Field 'text' 'Description' -Optional)) -Own
        foreach ($b in (Fetch "$server/api/books?sort=%2Bname&count=500" $auth).data) { Line $b 'book' "$server/books/$($b.slug)" }
        return
    }
    'shelves' {
        foreach ($b in (Fetch "$server/api/shelves?sort=%2Bname&count=500" $auth).data) { Line $b 'bookshelf' "$server/shelves/$($b.slug)" }
        return
    }
}
if ($query) {
    foreach ($r in (Fetch "$server/api/search?query=$(Encode $query)&count=40" $auth).data) { Line $r $r.type $r.url '' (Plain $r.preview_html.content) }
} else {
    $books = @{}
    foreach ($b in (Fetch "$server/api/books?count=500" $auth).data) { $books[$b.id] = $b }
    foreach ($p in (Fetch "$server/api/pages?sort=-updated_at&count=40" $auth).data) {
        $p | Add-Member book $books[$p.book_id] -Force
        Line $p 'page' "$server/books/$($p.book_slug)/page/$($p.slug)"
    }
}
