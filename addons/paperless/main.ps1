# https://docs.paperless-ngx.com/api: documents that contain the words. Without words: those that were added last.
$server = Address $settings.server
if (-not $server -or -not $settings.token) { throw 'Settings are missing' }
$auth = @{ Authorization = "Token $($settings.token.Trim())" }
function Json($What) { ConvertTo-Json -Compress -Depth 5 $What }
function All([string]$What) { (Fetch "$server/api/$What/?page_size=1000" $auth).results }

if ($act) {
    # 'edit 5', 'tags 5 1,4', 'upload C:\...\a.pdf'
    $what, $w = $act -split ' ', 2
    switch ($what) {
        'edit' {
            $null = Fetch "$server/api/documents/$w/" $auth 'PATCH' (Json @{
                title = $form.title
                created = $form.created
                correspondent = $(if ($form.from) { [int]$form.from } else { $null })
                document_type = $(if ($form.type) { [int]$form.type } else { $null })
            })
            Say 'Done'
        }
        'tags' {
            $id, $tags = $w -split ' ', 2
            $null = Fetch "$server/api/documents/$id/" $auth 'PATCH' (Json @{ tags = @($tags -split ',' | Where-Object { $_ } | ForEach-Object { [int]$_ }) })
            Say 'Done'
        }
        'upload' {
            $with = @{}
            if ($form.title) { $with.title = $form.title }
            if ($form.from) { $with.correspondent = $form.from }
            if ($form.type) { $with.document_type = $form.type }
            $null = Send-File "$server/api/documents/post_document/" $auth $w 'document' $with
            Say 'Sent, Paperless is reading it'
        }
    }
    return
}
$from = @(All 'correspondents'); $types = @(All 'document_types')
$froms = @(, @('', '-')) + @($from | ForEach-Object { , @("$($_.id)", $_.name) })
$kinds = @(, @('', '-')) + @($types | ForEach-Object { , @("$($_.id)", $_.name) })

if ($page -eq 'upload') {
    # What was scanned or loaded lately.
    $places = @(
        (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders' -ErrorAction SilentlyContinue).'{374DE290-123F-4565-9164-39C4925E467B}'
        [Environment]::GetFolderPath('Desktop')
        [Environment]::GetFolderPath('MyDocuments')
    ) | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | Select-Object -Unique
    $files = Get-ChildItem -LiteralPath $places -File -ErrorAction SilentlyContinue | Where-Object { $_.Extension -in '.pdf', '.png', '.jpg', '.jpeg', '.tif', '.tiff', '.webp' } | Sort-Object LastWriteTime -Descending | Select-Object -First 50
    foreach ($f in $files) {
        $fields = (Field 'title' 'Title' $f.BaseName), (Field 'from' 'From' '' $froms), (Field 'type' 'Type' '' $kinds)
        Item $f.Name (Split-Path $f.DirectoryName -Leaf) 'file' @((Again "upload $($f.FullName)" 'Upload' -Fields $fields), (Open-It $f.FullName 'Show the document'), (Open-It $f.DirectoryName 'Open the folder')) -Picture $(if ($f.Extension -ne '.pdf') { $f.FullName }) -Facts (Fact 'Size' (Size $f.Length)), (Fact 'Changed' $f.LastWriteTime.ToString('g')), (Fact 'Folder' $f.DirectoryName)
    }
    return
}
$tags = @{}; foreach ($t in All 'tags') { $tags[$t.id] = $t }
$names = @{}; foreach ($c in $from) { $names[$c.id] = $c.name }
$called = @{}; foreach ($c in $types) { $called[$c.id] = $c.name }
$inbox = @($tags.Values | Where-Object { $_.is_inbox_tag } | ForEach-Object { $_.id })

$search = if ($page -like 'like *') { "more_like_id=$(($page -split ' ')[1])" } elseif ($query) { "query=$(Encode $query)" } else { 'ordering=-added' }
if ($page -eq 'inbox') {
    if (-not $inbox) { return }
    $search += "&tags__id__in=$($inbox -join ',')"
}
Pictures $server $auth
foreach ($d in @((Fetch "$server/api/documents/?$search&page_size=40&truncate_content=true" $auth).results)) {
    $who = if ($d.correspondent) { $names[$d.correspondent] }
    $has = @($d.tags | Where-Object { $tags[$_] })
    $new = @($has | Where-Object { $_ -in $inbox })
    $url = "$server/documents/$($d.id)/details"
    $do = @(
        Open-It "$server/api/documents/$($d.id)/preview/" 'Show the document'
        Open-It $url 'Open in Paperless'
        $(if ($new) { Again "tags $($d.id) $(@($d.tags | Where-Object { $_ -notin $inbox }) -join ',')" 'Out of the inbox' })
        Again "edit $($d.id)" 'Change' -Fields (Field 'title' 'Title' $d.title), (Field 'from' 'From' "$($d.correspondent)" $froms), (Field 'type' 'Type' "$($d.document_type)" $kinds), (Field 'created' 'Date' "$($d.created)".Substring(0, [Math]::Min(10, "$($d.created)".Length)))
        Go-It "like $($d.id)" 'Similar documents'
        Open-It "$server/api/documents/$($d.id)/download/" 'Download'
        Copy-It $url 'Copy the address'
    )
    $facts = (Fact 'From' $who), (Fact 'Type' $(if ($d.document_type) { $called[$d.document_type] })), (Fact 'Date' (Day $d.created)), (Fact 'Tags' (@($has | ForEach-Object { $tags[$_].name }) -join ', ')), (Fact 'Number' $d.archive_serial_number), (Fact 'Pages' $d.page_count), (Fact 'Added' (Moment $d.added)), (Fact 'File' $d.original_file_name)
    $text = "$($d.content)" -replace '\s*\n\s*\n\s*', "`n"
    Item $d.title ((@($who, (Day $d.created)) | Where-Object { $_ }) -join ' · ') 'file' $do -Tag $(if ($new) { 'Inbox' } elseif ($d.document_type) { $called[$d.document_type] }) -Tone $(if ($new) { 'accent' }) -Picture "$server/api/documents/$($d.id)/thumb/" -Facts $facts -Text $text
}
