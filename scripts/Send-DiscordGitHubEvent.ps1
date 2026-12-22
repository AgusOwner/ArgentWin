<#
.SYNOPSIS
Tells the admins' Discord channel about an issue or pull request.

.DESCRIPTION
Run by .github/workflows/discord-github.yml on issue and pull request events.
Reads the event GitHub saved (GITHUB_EVENT_PATH) and posts one card that says
what it is (issue or pull request) and what happened (new, closed, merged,
reopened), with its title, the start of its text, who opened it and a button
to open it on GitHub. The card is in Spanish: the channel is for the admins.
Nothing in the issue or pull request can mention anyone on Discord.
#>
param(
    [string] $EventName = $env:GITHUB_EVENT_NAME,
    [string] $EventPath = $env:GITHUB_EVENT_PATH,
    [string] $Webhook = $env:DISCORD_WEBHOOK
)

$ErrorActionPreference = 'Stop'
if (-not $Webhook) { Write-Host 'DISCORD_WEBHOOK_GITHUB is not set; skipping.'; exit 0 }

$event = Get-Content $EventPath -Raw -Encoding utf8 | ConvertFrom-Json -Depth 20
$action = $event.action
$isPr = $EventName -like 'pull_request*'
$item = if ($isPr) { $event.pull_request } else { $event.issue }
$repo = $event.repository.full_name

# What it is and what happened: label, color.
$green = 0x2DA44E; $blue = 0x0969DA; $purple = 0x8250DF; $gray = 0x6E7781; $red = 0xCF222E; $yellow = 0xBF8700
$kind = switch ($true) {
    { -not $isPr -and $action -eq 'opened' }   { @('🐛  ISSUE NUEVO', $green) }
    { -not $isPr -and $action -eq 'reopened' } { @('♻️  ISSUE REABIERTO', $yellow) }
    { -not $isPr -and $action -eq 'closed' -and $item.state_reason -eq 'not_planned' } { @('⚪  ISSUE CERRADO · no se hará', $gray) }
    { -not $isPr -and $action -eq 'closed' }   { @('✅  ISSUE CERRADO · resuelto', $purple) }
    { $isPr -and $action -eq 'opened' }        { @('🔀  PULL REQUEST NUEVO', $blue) }
    { $isPr -and $action -eq 'reopened' }      { @('♻️  PULL REQUEST REABIERTO', $yellow) }
    { $isPr -and $action -eq 'closed' -and $item.merged } { @('🟣  PULL REQUEST FUSIONADO', $purple) }
    { $isPr -and $action -eq 'closed' }        { @('⛔  PULL REQUEST CERRADO · sin fusionar', $red) }
    default { Write-Host "Nothing to announce for $EventName/$action."; exit 0 }
}

function Limit([string] $text, [int] $max) {
    if ($text.Length -le $max) { return $text }
    $text.Substring(0, $max).TrimEnd() + '…'
}

# The start of the text, without hidden comments or pictures, on new ones only.
$excerpt = ''
if ($action -eq 'opened' -and $item.body) {
    $excerpt = $item.body -replace '(?s)<!--.*?-->', '' -replace '!\[[^\]]*\]\([^)]*\)', '[imagen]' -replace '<img[^>]*>', '[imagen]'
    $excerpt = Limit (($excerpt -replace '(\r?\n){3,}', "`n`n").Trim()) 400
}

# Cards in English get a Spanish translation (MyMemory, free and without an
# account), with the original kept below; on any failure the card stays as is.
$esWords = 'el la los las de que y en un una por con para no es se lo al del como pero más ya está son también cuando si mi me hay esto este esta qué porque muy sin sobre todo puedo quiero tengo hace' -split ' '
$enWords = 'the and of to in is it that for on with as this be are was not but have you i my can when if from at or by an they there would should could does do what which only all' -split ' '
function Get-Language([string] $text) {
    $words = [regex]::Matches($text.ToLower(), "[a-záéíóúñü']+") | ForEach-Object Value
    $es = @($words | Where-Object { $esWords -contains $_ }).Count
    $en = @($words | Where-Object { $enWords -contains $_ }).Count
    if ($es -eq $en) { $null } elseif ($es -gt $en) { 'es' } else { 'en' }
}
function Invoke-Translation([string] $text) {
    $lines = foreach ($line in $text -split '\r?\n') {
        if (-not ($line -match '[A-Za-z]')) { $line; continue }
        # Translated alone, a "## Title" goes wrong: it is shown in bold instead.
        $heading = $line -match '^\s*#{1,6}\s+(.*)$'
        if ($heading) { $line = $Matches[1].Trim('*', ' ') }
        $pieces = [System.Collections.Generic.List[string]]::new(); $cur = ''
        foreach ($s in [regex]::Split($line, '(?<=[.!?])\s+')) {
            if ($cur -and ($cur.Length + $s.Length) -gt 450) { $pieces.Add($cur); $cur = '' }
            $cur = "$cur $s".Trim()
        }
        $pieces.Add($cur)
        $done = foreach ($p in $pieces) {
            $q = [uri]::EscapeDataString($p.Substring(0, [Math]::Min(480, $p.Length)))
            $r = Invoke-RestMethod "https://api.mymemory.translated.net/get?q=$q&langpair=en|es" -TimeoutSec 20
            if ($r.responseStatus -ne 200 -or $r.quotaFinished) { throw "MyMemory: $($r.responseDetails)" }
            # Prefer the machine translation: the shared memory sometimes holds
            # unrelated phrases for short lines.
            $mt = @($r.matches | Where-Object { "$($_.'created-by')" -match 'MT' } | ForEach-Object translation)
            [System.Net.WebUtility]::HtmlDecode($(if ($mt.Count) { $mt[0] } else { $r.responseData.translatedText })).Trim()
        }
        if ($heading) { "**$($done -join ' ')**" } else { $done -join ' ' }
    }
    ($lines -join "`n").Trim()
}
$title = $item.title
$original = $null
if ((Get-Language "$($item.title) $excerpt") -eq 'en') {
    try {
        $title = Invoke-Translation $item.title
        $original = "**$(Limit $item.title 200)**" + $(if ($excerpt) { "`n" + (Limit $excerpt 750) } else { '' })
        if ($excerpt) { $excerpt = Invoke-Translation $excerpt }
    } catch {
        Write-Warning "No translation: $($_.Exception.Message)"
        $title = $item.title; $original = $null
    }
}

$fields = [System.Collections.Generic.List[object]]::new()
$author = $item.user.login
$fields.Add(@{ name = '👤 Abierto por'; value = "[$author]($($item.user.html_url))"; inline = $true })
if ($action -eq 'closed' -and $event.sender.login -ne $author) {
    $fields.Add(@{ name = $(if ($item.merged) { '🔧 Fusionado por' } else { '🔒 Cerrado por' }); value = $event.sender.login; inline = $true })
}
if ($isPr) {
    $fields.Add(@{ name = '🌿 Ramas'; value = "``$($item.head.label)`` → ``$($item.base.ref)``"; inline = $false })
    if ($null -ne $item.changed_files) {
        $fields.Add(@{ name = '📝 Cambios'; value = "+$($item.additions) / −$($item.deletions) en $($item.changed_files) archivo(s)"; inline = $true })
    }
}
$labels = @($item.labels | ForEach-Object { $_.name })
if ($labels.Count) { $fields.Add(@{ name = '🏷️ Etiquetas'; value = Limit ($labels -join ', ') 200; inline = $true }) }
if ($original) { $fields.Add(@{ name = '🇬🇧 Original en inglés (traducido arriba)'; value = Limit $original 1000; inline = $false }) }

$what = if ($isPr) { 'Pull request: código que alguien propone sumar a Norbanner' } else { 'Issue: un fallo reportado o una idea para Norbanner' }
$card = @{
    title       = Limit "$($kind[0])  ·  #$($item.number)" 250
    url         = $item.html_url
    description = (("**$(Limit $title 240)**", $excerpt) | Where-Object { $_ }) -join "`n`n"
    color       = $kind[1]
    fields      = $fields
    thumbnail   = @{ url = $item.user.avatar_url }
    footer      = @{ text = "$what · $repo" }
    timestamp   = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
}
$button = @(@{ type = 1; components = @(
    @{ type = 2; style = 5; label = $(if ($isPr) { 'Ver pull request' } else { 'Ver issue' }); emoji = @{ name = '🔗' }; url = $item.html_url }
) })

function Send([bool] $withButton) {
    $body = @{ username = 'GitHub · Norbanner'; embeds = @($card); allowed_mentions = @{ parse = @() } }
    $uri = "$($Webhook)?wait=true"
    if ($withButton) { $body.components = $button; $uri += '&with_components=true' }
    Invoke-RestMethod -Method Post -Uri $uri -ContentType 'application/json; charset=utf-8' `
        -Body ([Text.Encoding]::UTF8.GetBytes(($body | ConvertTo-Json -Depth 8)))
}
try { $msg = Send $true }
catch {
    Write-Warning "Button refused ($($_.Exception.Message)); sending without it."
    $msg = Send $false
}
Write-Host "Posted message $($msg.id)."
