<#
.SYNOPSIS
    Shuts down Windows after 45 continuous seconds of silence on the default audio output.

.DESCRIPTION
    Polls the peak level of the default playback (render) device through the Windows Core Audio
    API (IAudioMeterInformation). Any sound resets the silence counter. When the device has been
    silent for 45 seconds, the computer is shut down. Press Ctrl+C to abort.
#>

$SilenceLimitSeconds = 45      # seconds of silence before shutdown
$SilenceThreshold    = 0.0001  # peak level (0.0 - 1.0) at or below which output counts as silence
$PollIntervalMs      = 1000     # how often the audio level is sampled

if (-not ('AudioPeakMeter' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

[ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceEnumerator {
    int EnumAudioEndpoints(int dataFlow, int stateMask, out IntPtr devices);
    int GetDefaultAudioEndpoint(int dataFlow, int role, out IMMDevice endpoint);
}

[ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDevice {
    int Activate(ref Guid iid, int clsCtx, IntPtr activationParams, [MarshalAs(UnmanagedType.IUnknown)] out object iface);
}

[ComImport, Guid("C02216F6-8C67-4B5B-9D00-D008E73E0064"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioMeterInformation {
    int GetPeakValue(out float peak);
}

[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]
class MMDeviceEnumeratorComObject { }

public static class AudioPeakMeter {
    const int eRender = 0;
    const int eMultimedia = 1;
    const int CLSCTX_ALL = 23;

    // Returns the current peak level (0.0 - 1.0) of the default playback device,
    // or 0 if there is no default playback device.
    public static float GetPeak() {
        object enumObj = null, meterObj = null;
        IMMDevice device = null;
        try {
            enumObj = new MMDeviceEnumeratorComObject();
            var enumerator = (IMMDeviceEnumerator)enumObj;
            if (enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia, out device) != 0 || device == null)
                return 0f;
            Guid iid = typeof(IAudioMeterInformation).GUID;
            if (device.Activate(ref iid, CLSCTX_ALL, IntPtr.Zero, out meterObj) != 0 || meterObj == null)
                return 0f;
            float peak;
            if (((IAudioMeterInformation)meterObj).GetPeakValue(out peak) != 0)
                return 0f;
            return peak;
        }
        catch (COMException) {
            return 0f;
        }
        finally {
            if (meterObj != null) Marshal.ReleaseComObject(meterObj);
            if (device != null) Marshal.ReleaseComObject(device);
            if (enumObj != null) Marshal.ReleaseComObject(enumObj);
        }
    }
}
'@
}

$silenceTimer = [System.Diagnostics.Stopwatch]::new()
$lastLineLength = 0

try {
    while ($true) {
        if ([AudioPeakMeter]::GetPeak() -gt $SilenceThreshold) {
            $silenceTimer.Reset()
        } elseif (-not $silenceTimer.IsRunning) {
            $silenceTimer.Start()
        }

        $silentSeconds = [Math]::Min([int][Math]::Floor($silenceTimer.Elapsed.TotalSeconds), $SilenceLimitSeconds)
        $remaining = $SilenceLimitSeconds - $silentSeconds
        $line = "$silentSeconds seconds of silence. $remaining seconds of silence remaining until shutdown."

        # Overwrite the same console line; pad to erase leftovers from a longer previous line.
        [Console]::Write("`r" + $line.PadRight($lastLineLength))
        $lastLineLength = $line.Length

        if ($remaining -le 0) {
            [Console]::WriteLine()
            Write-Host 'Silence limit reached. Shutting down now...'
            shutdown.exe /s /t 0
            break
        }

        Start-Sleep -Milliseconds $PollIntervalMs
    }
}
finally {
    # Runs on Ctrl+C too, so the prompt starts on a fresh line.
    [Console]::WriteLine()
}
