# Sample the actual composited client area during a real title-bar move
# and repeated resize drags. Never save desktop contents, only counts.
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Out,
    [ValidateRange(1, 30)][int]$Cycles = 3,
    [string]$Arguments = "",
    [switch]$NoStats,
    # Optional left-aligned document column (logical px). A black page
    # outside this column is intentional in the Ant dark preset.
    [ValidateRange(0, 10000)][int]$ContentWidth = 0,
    [ValidateRange(1, 30)][int]$Moves = 1
)
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "ui-auto.ps1")
Set-Location (Split-Path -Parent (Split-Path -Parent $PSScriptRoot))
New-Item -ItemType Directory -Force $Out | Out-Null
$script:ResultFile = Join-Path $Out "report.txt"
Set-Content -Encoding UTF8 $script:ResultFile "Client visibility"
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @"
using System;
using System.Diagnostics;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Threading;
public class ClientProbe {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int L,T,R,B; }
    [StructLayout(LayoutKind.Sequential)] struct Pt { public int X,Y; }
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Rect r);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out Rect r);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref Pt p);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint f, uint x, uint y, uint d, IntPtr e);
    [DllImport("winmm.dll")] static extern uint timeBeginPeriod(uint n);
    [DllImport("winmm.dll")] static extern uint timeEndPeriod(uint n);
    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr h, IntPtr dc);
    [DllImport("gdi32.dll")] static extern int SetStretchBltMode(IntPtr dc, int mode);
    [DllImport("gdi32.dll")] static extern bool StretchBlt(IntPtr dst, int x,int y,int w,int h,IntPtr src,int sx,int sy,int sw,int sh,uint mode);
    public int samples, blank, black, skipped, maxGap, minWidth = int.MaxValue, maxWidth;
    public int minX=int.MaxValue,maxX=int.MinValue;
    public string detail = "";
    public Exception error;
    volatile bool done;
    IntPtr h;
    int contentPixels;
    static bool Classify(Bitmap b, int width, out int lo, out int hi, out bool isBlack) {
        lo=255; hi=0; int dark=0;
        for(int y=0;y<b.Height;y++) for(int x=0;x<width;x++) {
            Color color=b.GetPixel(x,y);
            int v=(color.R+color.G+color.B)/3;
            lo=Math.Min(lo,v); hi=Math.Max(hi,v);
            if(v<12) dark++;
        }
        isBlack=dark>width*b.Height/4;
        return hi-lo<12 || isBlack;
    }
    public static bool CheckDetector() {
        using(Bitmap b=new Bitmap(112,84))
        using(Graphics g=Graphics.FromImage(b)) {
            int lo,hi; bool black;
            g.Clear(Color.Black);
            if (!Classify(b,b.Width,out lo,out hi,out black) || !black) return false;
            g.Clear(Color.White);
            if (!Classify(b,b.Width,out lo,out hi,out black) || black) return false;
            g.Clear(Color.FromArgb(20,20,20));
            g.FillRectangle(Brushes.White,10,10,80,2);
            if (Classify(b,b.Width,out lo,out hi,out black)) return false;
            g.FillRectangle(Brushes.Black,70,0,42,84);
            if (Classify(b,70,out lo,out hi,out black)) return false;
            g.FillRectangle(Brushes.Black,0,0,50,84);
            return Classify(b,70,out lo,out hi,out black) && black;
        }
    }
    void Observe() {
        try {
            using (Bitmap b = new Bitmap(112,84))
            using (Graphics g = Graphics.FromImage(b)) {
                var t = Stopwatch.StartNew();
                int last=0;
                while (!done) {
                    Thread.Sleep(9);
                    Pt p = new Pt(); Rect c;
                    if (GetForegroundWindow()!=h || !GetClientRect(h,out c) ||
                        c.R<600 || c.B<380 || !ClientToScreen(h,ref p)) { skipped++; continue; }
                    IntPtr dc=GetDC(IntPtr.Zero), dst=g.GetHdc();
                    try {
                        // COLORONCOLOR samples actual pixels. The GDI default ANDs
                        // neighbouring values, turning dark text regions black.
                        if (SetStretchBltMode(dst,3)==0) throw new Exception("Bad sampling mode");
                        if (!StretchBlt(dst,0,0,b.Width,b.Height,dc,p.X+12,p.Y+12,c.R-24,c.B-24,0x00CC0020))
                            throw new Exception("Failed to sample client");
                    } finally { g.ReleaseHdc(dst); ReleaseDC(IntPtr.Zero,dc); }
                    minX=Math.Min(minX,p.X); maxX=Math.Max(maxX,p.X);
                    int lo,hi;
                    bool isBlack;
                    int width=contentPixels>0 ? Math.Max(1,Math.Min(b.Width,
                        b.Width*contentPixels/(c.R-24))) : b.Width;
                    bool isBlank=Classify(b,width,out lo,out hi,out isBlack);
                    int now=(int)t.ElapsedMilliseconds;
                    maxGap=Math.Max(maxGap,now-last); last=now;
                    minWidth=Math.Min(minWidth,c.R); maxWidth=Math.Max(maxWidth,c.R);
                    samples++;
                    if (isBlank) {
                        blank++; if (isBlack) black++;
                        if (blank<=12) detail+=String.Format(" {0}ms/{1}x{2}/{3}-{4}",now,c.R,c.B,lo,hi);
                    }
                }
            }
        } catch(Exception e) { error=e; }
    }
    void Drag(int x,int y,int dx,int dy,int cycles) {
        SetCursorPos(x,y); Thread.Sleep(100);
        mouse_event(2,0,0,0,IntPtr.Zero);
        try {
            Thread.Sleep(120);
            var t=Stopwatch.StartNew();
            for(int i=0;i<=cycles*360;i++) {
                int k=i%360;
                double f=k<90?k/90.0:k<270?(180-k)/90.0:(k-360)/90.0;
                SetCursorPos(x+(int)(dx*f),y+(int)(dy*f));
                while(t.Elapsed.TotalMilliseconds<i*1000.0/120) Thread.Sleep(1);
            }
            Thread.Sleep(120);
        } finally { mouse_event(4,0,0,0,IntPtr.Zero); }
    }
    public void Run(IntPtr hwnd,int cycles,double scale,int moves,int contentWidth) {
        contentPixels=(int)(contentWidth*scale);
        h=hwnd;
        var thread=new Thread(Observe);
        timeBeginPeriod(1);
        thread.Start();
        try {
            Rect r; GetWindowRect(h,out r);
            Drag((r.L+r.R)/2,r.T+(int)(16*scale),200,80,moves);
            Thread.Sleep(350);
            GetWindowRect(h,out r);
            Drag(r.R-4,r.B-4,370,260,cycles);
            Thread.Sleep(500);
        } finally { done=true; thread.Join(); timeEndPeriod(1); }
    }
}
"@
if (![ClientProbe]::CheckDetector()) { throw "Invalid blank/black detector" }
$env:ZANT_FRAME_TRACE = "1"
if ($NoStats) { Remove-Item Env:ZANT_FRAME_STATS -ErrorAction SilentlyContinue } else { $env:ZANT_FRAME_STATS="1" }
$demo = Start-ZantApp $Exe $Out -Arguments $Arguments -Motion
try {
    Start-Sleep -Seconds 1
    $probe = New-Object ClientProbe
    $probe.Run($demo.Hwnd,$Cycles,$demo.Scale,$Moves,$ContentWidth)
    if ($probe.error) { throw $probe.error }
    Write-Result ($probe.samples -gt 60 * $Cycles -and $probe.skipped -lt 10) "samples=$($probe.samples) skipped=$($probe.skipped) maxGapMs=$($probe.maxGap)"
    Write-Result ($probe.maxGap -lt 100) "sampling gap below 100 ms"
    Write-Result ($probe.maxX - $probe.minX -gt 100) "left=$($probe.minX)..$($probe.maxX)"
    Write-Result ($probe.maxWidth - $probe.minWidth -gt 300) "width=$($probe.minWidth)..$($probe.maxWidth)"
    Write-Result (!$probe.blank) "blank=$($probe.blank) black=$($probe.black) $($probe.detail)"
    $durations = @(Get-Content $demo.Stderr | ForEach-Object {
        if ($_ -match "render_us=\d+/(\d+)") { [long]$Matches[1] }
    })
    $worst = ($durations | Measure-Object -Maximum).Maximum
    Write-Result ($durations.Count -ge 2 -and $worst -lt 100000) "move/resize native frame below 100 ms (worst ${worst} us)"
    Write-Result (!$demo.Process.HasExited) "app survived"
} finally {
    Stop-ZantApp $demo
}
if (Select-String -Quiet -Path $script:ResultFile -Pattern "^FAIL") { exit 1 }
