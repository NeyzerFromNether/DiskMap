param([switch]$Open)
$ErrorActionPreference='Stop'
$workspace = Join-Path ([IO.Path]::GetTempPath()) ('DiskMap-Synthetic-' + [Guid]::NewGuid().ToString('N'))
$root = Join-Path $workspace 'Sample library'
New-Item -ItemType Directory -Path $root | Out-Null
$entries = [ordered]@{
  'Games\Textures\environment.dds' = 8200000
  'Games\Textures\characters.dds' = 3500000
  'Games\Audio\ambient.wav' = 2100000
  'Games\Models\creature.glb' = 1900000
  'Games\Models\room.glb' = 900000
  'Projects\Build\game.exe' = 2800000
  'Projects\Build\assets.pak' = 4800000
  'Projects\Source\main.rs' = 80000
  'Projects\Source\notes.md' = 13000
  'Downloads\archive.zip' = 5200000
  'Downloads\reference.png' = 1400000
  'Documents\notes.txt' = 10000
  'Documents\empty.txt' = 0
}
foreach ($item in $entries.GetEnumerator()) {
  $path = Join-Path $root $item.Key
  New-Item -ItemType Directory -Force -Path (Split-Path -Parent $path) | Out-Null
  $stream = [IO.File]::Open($path, [IO.FileMode]::CreateNew)
  try {$stream.SetLength($item.Value)} finally {$stream.Dispose()}
}
$out = Join-Path ([IO.Path]::GetTempPath()) ('DiskMap-Synthetic-Report-' + [Guid]::NewGuid().ToString('N') + '.html')
$exe = Join-Path $PSScriptRoot 'target\release\diskmap.exe'
if (!(Test-Path -LiteralPath $exe)) { throw 'Build release executable first.' }
# The report is based solely on generated dummy files, not personal data.
Push-Location $workspace
try { if ($Open) { & $exe 'Sample library' --output $out } else { & $exe 'Sample library' --output $out --no-open } } finally { Pop-Location }
if ($LASTEXITCODE -ne 0) {throw 'DiskMap scan failed'}
Write-Output "DEMO_REPORT=$out"
# Do not leave synthetic fixture data behind. Verify the absolute expected prefix first.
$absolute=(Resolve-Path -LiteralPath $workspace).Path
$expected=Join-Path ([IO.Path]::GetTempPath()) 'DiskMap-Synthetic-'
if (-not $absolute.StartsWith($expected,[StringComparison]::OrdinalIgnoreCase)) {throw 'Unexpected fixture path'}
Remove-Item -LiteralPath $absolute -Recurse -Force
