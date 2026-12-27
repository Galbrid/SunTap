$ErrorActionPreference='Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName System.Speech
if (![System.Speech.Recognition.SpeechRecognitionEngine]::InstalledRecognizers().Count) { exit 3 }
$engine = New-Object System.Speech.Recognition.SpeechRecognitionEngine
try {
    $engine.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar))
    $buffer = New-Object System.IO.MemoryStream
    [Console]::OpenStandardInput().CopyTo($buffer)
    $buffer.Position = 0
    $format = [System.Speech.AudioFormat.SpeechAudioFormatInfo]::new(16000,[System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen,[System.Speech.AudioFormat.AudioChannel]::Mono)
    $engine.SetInputToAudioStream($buffer,$format)
    $engine.Recognize([TimeSpan]::FromSeconds(8)).Text
} finally { $engine.Dispose() }
