<#
.SYNOPSIS
Announces a release on Discord, each language in its own channel.

.DESCRIPTION
Reads the release notes (this version's section of CHANGELOG.md), takes the
"### English" part to the English changelog channel and the "### Español" part
to the Spanish news channel, and posts each one as a card: one line per change
with an emoji, the change's name in bold and its explanation below, plus
Download and GitHub buttons.

A bullet may start with its own emoji ("- 🎵 **Lyrics**: ..."); otherwise one
is chosen from the words of the English bullet, so both languages show the same
emoji for the same change. A channel whose webhook is empty is skipped, and a
failure in one channel does not stop the other.
#>
param(
    [Parameter(Mandatory)] [string] $NotesPath,
    [Parameter(Mandatory)] [string] $Tag,
    [Parameter(Mandatory)] [string] $Repository,
    [string] $WebhookEn,
    [string] $WebhookEs,
    # Prints the cards instead of posting them.
    [switch] $Preview
)

$ErrorActionPreference = 'Stop'
$notes = (Get-Content $NotesPath -Raw -Encoding utf8).Trim()
$version = $Tag -replace '^v', ''
$releaseUrl = "https://github.com/$Repository/releases/tag/$Tag"
$downloadUrl = "https://github.com/$Repository/releases/latest/download/Norbanner-Setup.exe"

function Get-Part([string] $heading) {
    $m = [regex]::Match($notes, '(?ms)^###\s+' + $heading + '[ \t]*\r?$(.*?)(?=^###\s|\z)')
    if ($m.Success) { $m.Groups[1].Value.Trim() } else { $notes }
}

# Splits a part into its bullets; lines that continue a bullet are joined to it.
function Get-Item([string] $text) {
    $items = [System.Collections.Generic.List[string]]::new()
    foreach ($line in $text -split '\r?\n') {
        if ($line -match '^\s*[-*]\s+(.*)$') { $items.Add($Matches[1].Trim()) }
        elseif ($line.Trim() -and $items.Count) { $items[$items.Count - 1] += ' ' + $line.Trim() }
    }
    if (-not $items.Count -and $text) { $items.Add($text) }
    $items
}

# "🎵 **Name**: explanation" -> emoji (may be empty), name, explanation
function Split-Item([string] $item) {
    $m = [regex]::Match($item, '^(?<emoji>[^\w\s*\[(`"''][^\s*]*)?\s*\*\*(?<name>.+?)\*\*\s*[:.\-–—]?\s*(?<text>.*)$')
    if (-not $m.Success) { return @{ Emoji = ''; Name = ''; Text = $item } }
    $text = $m.Groups['text'].Value.Trim()
    if ($text) { $text = $text.Substring(0, 1).ToUpper() + $text.Substring(1) }
    @{ Emoji = $m.Groups['emoji'].Value.Trim(); Name = $m.Groups['name'].Value.Trim(); Text = $text }
}

# First match wins: the more specific words come first.
$emojiRules = @(
    @('lyric|letras|song|canci|music|música|spotify', '🎵'),
    @('recycle|bin|papelera|trash', '🗑️'),
    @('renam|nombre', '✏️'),
    @('store|tienda', '🛍️'),
    @('dashboard|panel|widget', '📊'),
    @('volume|volumen|brightness|brillo|sound|sonido|audio', '🔊'),
    @('control center|centro de control', '🎛️'),
    @('wallpaper|fondo|theme|tema|color|style|estilo', '🎨'),
    @('launcher|lanzador|search|busca', '🔎'),
    @('windows key|tecla|start menu|inicio|shortcut|atajo|hotkey|win\+', '⌨️'),
    @('mouse|ratón|drag|arrastr|click|clic|hover|scroll', '🖱️'),
    @('notification|notifica', '🔔'),
    @('monitor|screen|pantalla|display', '🖥️'),
    @('window|ventana|corner|esquina', '🪟'),
    @('desktop|escritorio|icon', '🗂️'),
    @('taskbar|bar\b|barra', '📌'),
    @('update|actualiza', '🔄'),
    @('language|idioma|translat|tradu', '🌐'),
    @('setting|ajuste|config|option|opci', '⚙️'),
    @('save|guarda|work|trabajo|data|datos', '💾'),
    @('battery|batería|power|energía', '🔋'),
    @('wi-?fi|network|red\b|internet|bluetooth', '📶'),
    @('freez|hang|cuelg|fast|rápid|speed|lag|slow|lent', '⚡'),
    @('crash|fix|bug|fallo|error|arregl|no longer|ya no', '🔧'),
    @('new|nuev|add|agreg|añad', '✨')
)
$fallback = @('✨', '🔧', '⚡', '💡', '🛠️', '🎯')

function Get-Emoji([hashtable] $item, [int] $index) {
    if ($item.Emoji) { return $item.Emoji }
    $words = "$($item.Name) $($item.Text)"
    foreach ($rule in $emojiRules) { if ($words -match $rule[0]) { return $rule[1] } }
    $fallback[$index % $fallback.Count]
}

$en = @(Get-Item (Get-Part 'English') | ForEach-Object { Split-Item $_ })
$es = @(Get-Item (Get-Part 'Español') | ForEach-Object { Split-Item $_ })
# The English bullet decides the emoji of the change in both languages.
$emojis = @(for ($i = 0; $i -lt [Math]::Max($en.Count, $es.Count); $i++) {
    Get-Emoji ($(if ($i -lt $en.Count) { $en[$i] } else { $es[$i] })) $i
})

function Format-Card([object[]] $items, [string] $more) {
    $blocks = for ($i = 0; $i -lt $items.Count; $i++) {
        $it = $items[$i]
        if ($it.Name) { "$($emojis[$i]) **$($it.Name)**`n$($it.Text)".TrimEnd() } else { "$($emojis[$i]) $($it.Text)" }
    }
    $out = ''
    foreach ($b in $blocks) {
        # Discord cards hold 4096 characters: past that, the rest is on GitHub.
        if (($out.Length + $b.Length + 2) -gt 3900) { return $out + "`n`n$more" }
        $out = if ($out) { "$out`n`n$b" } else { $b }
    }
    $out
}

$targets = @(
    @{ Hook = $WebhookEn; Name = 'English'; Items = $en; Footer = 'Norbanner • Release notes'
       Download = 'Download'; GitHub = 'View on GitHub'; More = '…and more on GitHub.' },
    @{ Hook = $WebhookEs; Name = 'Español'; Items = $es; Footer = 'Norbanner • Notas de la versión'
       Download = 'Descargar'; GitHub = 'Ver en GitHub'; More = '…y más en GitHub.' }
)

foreach ($t in $targets) {
    if (-not $t.Hook -and -not $Preview) { Write-Host "$($t.Name): no webhook; skipping."; continue }
    $card = @{
        title       = "✨  Norbanner $version"
        url         = $releaseUrl
        description = Format-Card $t.Items $t.More
        color       = 14876699
        footer      = @{ text = $t.Footer }
        timestamp   = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    }
    $buttons = @(@{ type = 1; components = @(
        @{ type = 2; style = 5; label = $t.Download; emoji = @{ name = '📥' }; url = $downloadUrl },
        @{ type = 2; style = 5; label = $t.GitHub; emoji = @{ name = '📄' }; url = $releaseUrl }
    ) })
    if ($Preview) { Write-Host "===== $($t.Name) =====`n$($card.title)`n`n$($card.description)`n`n$($card.footer.text)`n"; continue }
    $send = {
        param($withButtons)
        $body = @{ username = 'Norbanner'; embeds = @($card) }
        $uri = "$($t.Hook)?wait=true"
        if ($withButtons) { $body.components = $buttons; $uri += '&with_components=true' }
        Invoke-RestMethod -Method Post -Uri $uri -ContentType 'application/json; charset=utf-8' `
            -Body ([Text.Encoding]::UTF8.GetBytes(($body | ConvertTo-Json -Depth 8)))
    }
    try {
        try { $msg = & $send $true }
        catch {
            # Buttons are an extra: if Discord refuses them, the card still goes.
            Write-Warning "$($t.Name): buttons refused ($($_.Exception.Message)); sending without them."
            $msg = & $send $false
        }
        Write-Host "$($t.Name): posted message $($msg.id)."
    } catch {
        Write-Warning "$($t.Name): $($_.Exception.Message)"
    }
}
