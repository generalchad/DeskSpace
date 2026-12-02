<#
.SYNOPSIS
    Runs DeskSpace against a scratch configuration and reads the screen.

.DESCRIPTION
    The shared module for the on-screen checks in `docs/TASKS.md` section O.
    Every check imports it, starts DeskSpace with a config of its own, puts a
    plain backdrop behind the `--on-top` spaces, and reads pixels or window
    facts back. Nothing here changes a Windows setting, and every process and
    window it makes is removed by Stop-DeskSpace and Stop-Backdrop.

    The P/Invoke class lives here, once, and `scripts/zorder.ps1` imports it
    too, so there is one copy of the Win32 declarations.

    See `docs/TASKS.md` section O for the checks that use it.
#>

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

Add-Type @"
using System;
using System.Collections.Generic;
using System.Text;
using System.Threading;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;

public static class DeskSpaceOnScreen {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] public struct SIZE { public int CX, CY; }
  [StructLayout(LayoutKind.Sequential)] public struct MOUSEINPUT {
    public int dx;
    public int dy;
    public uint mouseData;
    public uint dwFlags;
    public uint time;
    public IntPtr dwExtraInfo;
  }
  [StructLayout(LayoutKind.Sequential)] public struct KEYBDINPUT {
    public ushort wVk;
    public ushort wScan;
    public uint dwFlags;
    public uint time;
    public IntPtr dwExtraInfo;
  }
  [StructLayout(LayoutKind.Explicit)] public struct INPUTUnion {
    [FieldOffset(0)] public MOUSEINPUT mi;
    [FieldOffset(0)] public KEYBDINPUT ki;
  }
  [StructLayout(LayoutKind.Sequential)] public struct INPUT {
    public uint type;
    public INPUTUnion u;
  }
  [StructLayout(LayoutKind.Sequential)] public struct NOTIFYICONIDENTIFIER {
    public uint cbSize;
    public IntPtr hWnd;
    public uint uID;
    public Guid guidItem;
  }
  [StructLayout(LayoutKind.Sequential)] public struct PAINTSTRUCT {
    public IntPtr hdc;
    public int fErase;
    public RECT rcPaint;
    public int fRestore;
    public int fIncUpdate;
    [MarshalAs(UnmanagedType.ByValArray, SizeConst = 32)] public byte[] rgbReserved;
  }
  [StructLayout(LayoutKind.Sequential)] public struct BITMAPINFOHEADER {
    public uint biSize;
    public int biWidth;
    public int biHeight;
    public ushort biPlanes;
    public ushort biBitCount;
    public uint biCompression;
    public uint biSizeImage;
    public int biXPelsPerMeter;
    public int biYPelsPerMeter;
    public uint biClrUsed;
    public uint biClrImportant;
  }
  [StructLayout(LayoutKind.Sequential)] public struct BITMAPINFO {
    public BITMAPINFOHEADER bmiHeader;
    public uint bmiColors0;
  }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct WNDCLASSW {
    public uint style;
    public IntPtr lpfnWndProc;
    public int cbClsExtra;
    public int cbWndExtra;
    public IntPtr hInstance;
    public IntPtr hIcon;
    public IntPtr hCursor;
    public IntPtr hbrBackground;
    [MarshalAs(UnmanagedType.LPWStr)] public string lpszMenuName;
    [MarshalAs(UnmanagedType.LPWStr)] public string lpszClassName;
  }
  public delegate IntPtr WndProc(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);

  [DllImport("user32.dll")] public static extern IntPtr GetTopWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint cmd);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern IntPtr GetWindowLongPtrW(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT p);
  [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern IntPtr GetShellWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint idAttach, uint idAttachTo, bool fAttach);
  [DllImport("user32.dll", SetLastError = true)] public static extern IntPtr SendMessageTimeoutW(
    IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam, uint flags, uint timeout, out IntPtr result);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern short VkKeyScanW(char ch);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
  [DllImport("user32.dll", SetLastError = true)] public static extern uint SendInput(uint cInputs, INPUT[] pInputs, int cbSize);
  [DllImport("shell32.dll")] public static extern int Shell_NotifyIconGetRect([In] ref NOTIFYICONIDENTIFIER identifier, out RECT iconLocation);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
  [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr h);
  [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr h, IntPtr hdc);
  [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] public static extern ushort RegisterClassW(ref WNDCLASSW c);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr CreateWindowExW(
    uint exStyle, string className, string windowName, uint style,
    int x, int y, int width, int height,
    IntPtr parent, IntPtr menu, IntPtr instance, IntPtr param);
  [DllImport("user32.dll")] public static extern bool DestroyWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int command);
  [DllImport("user32.dll")] public static extern IntPtr DefWindowProcW(IntPtr h, uint msg, IntPtr wParam, IntPtr lParam);
  [DllImport("user32.dll")] public static extern IntPtr BeginPaint(IntPtr h, out PAINTSTRUCT ps);
  [DllImport("user32.dll")] public static extern bool EndPaint(IntPtr h, ref PAINTSTRUCT ps);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern int FillRect(IntPtr hdc, ref RECT r, IntPtr brush);
  [DllImport("gdi32.dll")] public static extern IntPtr CreateSolidBrush(uint color);
  [DllImport("gdi32.dll")] public static extern IntPtr CreateCompatibleDC(IntPtr hdc);
  [DllImport("gdi32.dll")] public static extern bool DeleteDC(IntPtr hdc);
  [DllImport("gdi32.dll")] public static extern IntPtr SelectObject(IntPtr hdc, IntPtr obj);
  [DllImport("gdi32.dll")] public static extern bool DeleteObject(IntPtr obj);
  [DllImport("gdi32.dll")] public static extern bool BitBlt(
    IntPtr dest, int x, int y, int width, int height,
    IntPtr source, int sourceX, int sourceY, uint rop);
  [DllImport("gdi32.dll")] public static extern IntPtr CreateDIBSection(
    IntPtr hdc, ref BITMAPINFO info, uint usage, out IntPtr bits, IntPtr section, uint offset);
  [DllImport("gdi32.dll")] public static extern IntPtr CreateCompatibleBitmap(IntPtr hdc, int width, int height);
  [DllImport("gdi32.dll", SetLastError = true)] public static extern int GetDIBits(
    IntPtr hdc, IntPtr bitmap, uint start, uint lines, IntPtr bits, ref BITMAPINFO info, uint usage);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr GetModuleHandleW(string name);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] public static extern uint GetLongPathNameW(
    string lpszShortPath, StringBuilder lpszLongPath, uint cchBuffer);
  [DllImport("kernel32.dll")] public static extern uint GetCurrentProcessId();
  [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
  [DllImport("kernel32.dll", SetLastError = true)] public static extern bool ProcessIdToSessionId(uint dwProcessId, out uint pSessionId);
  [DllImport("kernel32.dll")] public static extern uint WTSGetActiveConsoleSessionId();
  [DllImport("kernel32.dll", SetLastError = true)] public static extern IntPtr OpenThread(uint desiredAccess, bool inheritHandle, uint threadId);
  [DllImport("kernel32.dll", SetLastError = true)] public static extern bool CloseHandle(IntPtr handle);
  [DllImport("kernel32.dll")] public static extern int GetThreadDescription(IntPtr thread, out IntPtr description);
  [DllImport("kernel32.dll")] public static extern IntPtr LocalFree(IntPtr mem);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr hwnd, uint dwAttribute, out uint pvAttribute, uint cbAttribute);
  [DllImport("user32.dll", SetLastError = true)] public static extern IntPtr OpenInputDesktop(uint dwFlags, bool fInherit, uint dwDesiredAccess);
  [DllImport("user32.dll", SetLastError = true)] public static extern bool CloseDesktop(IntPtr hDesktop);
  [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] public static extern bool GetUserObjectInformationW(
    IntPtr hObj, int nIndex, IntPtr pvInfo, uint nLength, out uint lpnLengthNeeded);

  public static uint WindowCloaked(IntPtr hwnd) {
    const uint DWMWA_CLOAKED = 14;
    uint cloaked = 0;
    int hr = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, out cloaked, 4);
    return hr == 0 ? cloaked : 0u;
  }

  public static string InputDesktopName() {
    const uint DESKTOP_READOBJECTS = 0x0001;
    const int UOI_NAME = 2;
    IntPtr desk = OpenInputDesktop(0, false, DESKTOP_READOBJECTS);
    if (desk == IntPtr.Zero) {
      return "<unavailable (error " + Marshal.GetLastWin32Error() + ")>";
    }
    try {
      uint needed = 0;
      GetUserObjectInformationW(desk, UOI_NAME, IntPtr.Zero, 0, out needed);
      uint size = Math.Max(needed, 512u);
      IntPtr buffer = Marshal.AllocHGlobal((int)size);
      try {
        if (!GetUserObjectInformationW(desk, UOI_NAME, buffer, size, out needed)) {
          return "<unavailable (error " + Marshal.GetLastWin32Error() + ")>";
        }
        return Marshal.PtrToStringUni(buffer) ?? "";
      } finally {
        Marshal.FreeHGlobal(buffer);
      }
    } finally {
      CloseDesktop(desk);
    }
  }

  public static string ThreadDescription(uint threadId) {
    const uint THREAD_QUERY_LIMITED_INFORMATION = 0x0800;
    IntPtr handle = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, false, threadId);
    if (handle == IntPtr.Zero) { return ""; }
    try {
      IntPtr desc;
      if (GetThreadDescription(handle, out desc) < 0 || desc == IntPtr.Zero) { return ""; }
      try {
        return Marshal.PtrToStringUni(desc) ?? "";
      } finally {
        LocalFree(desc);
      }
    } finally {
      CloseHandle(handle);
    }
  }
  [DllImport("user32.dll")] public static extern IntPtr GetDesktopWindow();
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc callback, IntPtr param);
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr parent, EnumProc callback, IntPtr param);
  public delegate bool EnumProc(IntPtr hWnd, IntPtr param);

  // Every window of `pid`: top-level ones first, then hosted children.
  public static IntPtr[] WindowsOfProcess(uint pid) {
    var seen = new System.Collections.Generic.List<IntPtr>();
    EnumWindows(delegate(IntPtr h, IntPtr p) {
      uint owner;
      GetWindowThreadProcessId(h, out owner);
      if (owner == pid) { seen.Add(h); }
      return true;
    }, IntPtr.Zero);
    EnumChildWindows(GetDesktopWindow(), delegate(IntPtr h, IntPtr p) {
      uint owner;
      GetWindowThreadProcessId(h, out owner);
      if (owner == pid && !seen.Contains(h)) { seen.Add(h); }
      return true;
    }, IntPtr.Zero);
    return seen.ToArray();
  }

  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string className, string windowName);

  // The lock screen's backstop window exists only while the workstation is
  // locked, when no check can see the desktop.
  public static bool IsWorkstationLocked() {
    return FindWindowW("LockScreenBackstopFrame", null) != IntPtr.Zero;
  }

  public static string ClassOf(IntPtr h) {
    var text = new StringBuilder(256);
    GetClassNameW(h, text, 256);
    return text.ToString();
  }

  public static void VirtualDesktopPoint(int x, int y, out int dx, out int dy) {
    int vx = GetSystemMetrics(76);
    int vy = GetSystemMetrics(77);
    int vw = Math.Max(1, GetSystemMetrics(78));
    int vh = Math.Max(1, GetSystemMetrics(79));
    dx = (int)Math.Round(((x - vx) * 65535.0) / Math.Max(1, vw - 1));
    dy = (int)Math.Round(((y - vy) * 65535.0) / Math.Max(1, vh - 1));
  }

  public static void SendMousePacket(int dx, int dy, uint flags) {
    var input = new INPUT();
    input.type = 0;
    input.u.mi.dx = dx;
    input.u.mi.dy = dy;
    input.u.mi.dwFlags = flags;
    uint sent = SendInput(1, new INPUT[] { input }, Marshal.SizeOf(typeof(INPUT)));
    if (sent != 1) {
      int err = Marshal.GetLastWin32Error();
      throw new InvalidOperationException("SendInput(MOUSEINPUT) failed (Win32 error " + err + ")");
    }
  }

  public static void SendKeyPacket(ushort vk, ushort scan, uint flags) {
    var input = new INPUT();
    input.type = 1;
    input.u.ki.wVk = vk;
    input.u.ki.wScan = scan;
    input.u.ki.dwFlags = flags;
    uint sent = SendInput(1, new INPUT[] { input }, Marshal.SizeOf(typeof(INPUT)));
    if (sent != 1) {
      int err = Marshal.GetLastWin32Error();
      throw new InvalidOperationException("SendInput(KEYBDINPUT) failed (Win32 error " + err + ")");
    }
  }

  public static bool FocusDesktopShell() {
    const uint GA_ROOT = 2;
    IntPtr fg = GetForegroundWindow();
    if (fg != IntPtr.Zero) {
      string fgClass = ClassOf(fg);
      string rootClass = ClassOf(GetAncestor(fg, GA_ROOT));
      if (fgClass == "Progman" || fgClass == "WorkerW" || rootClass == "Progman" || rootClass == "WorkerW") {
        return true;
      }
    }
    IntPtr desktop = GetShellWindow();
    if (desktop == IntPtr.Zero) { desktop = FindWindowW("Progman", null); }
    if (desktop == IntPtr.Zero) { desktop = FindWindowW("WorkerW", null); }
    if (desktop == IntPtr.Zero) { return false; }
    if (SetForegroundWindow(desktop)) { return true; }
    if (fg != IntPtr.Zero) {
      uint pid;
      uint fgTid = GetWindowThreadProcessId(fg, out pid);
      uint curTid = GetCurrentThreadId();
      if (fgTid != 0 && fgTid != curTid && AttachThreadInput(curTid, fgTid, true)) {
        try {
          SetForegroundWindow(desktop);
        } finally {
          AttachThreadInput(curTid, fgTid, false);
        }
      }
    }
    IntPtr now = GetForegroundWindow();
    if (now == IntPtr.Zero) { return false; }
    string nowClass = ClassOf(now);
    string nowRoot = ClassOf(GetAncestor(now, GA_ROOT));
    return nowClass == "Progman" || nowClass == "WorkerW" || nowRoot == "Progman" || nowRoot == "WorkerW";
  }

  public static void WaitWindowProcessed(IntPtr hWnd, uint timeoutMs) {
    IntPtr result;
    SendMessageTimeoutW(hWnd, 0u, IntPtr.Zero, IntPtr.Zero, 0u, timeoutMs, out result);
  }

  // Expands 8.3 short path segments (such as TIMOTH~1 in %TEMP%) on the
  // longest existing prefix so paths compare equal to System.Recycle.DeletedFrom.
  public static string LongPath(string path) {
    string full = System.IO.Path.GetFullPath(path);
    string probe = full;
    string suffix = "";
    while (!string.IsNullOrEmpty(probe) && !System.IO.File.Exists(probe) && !System.IO.Directory.Exists(probe)) {
      string parent = System.IO.Path.GetDirectoryName(probe);
      if (string.IsNullOrEmpty(parent) || parent == probe) { break; }
      string leaf = System.IO.Path.GetFileName(probe);
      suffix = string.IsNullOrEmpty(suffix) ? leaf : System.IO.Path.Combine(leaf, suffix);
      probe = parent;
    }
    var buf = new StringBuilder(1024);
    uint len = GetLongPathNameW(probe, buf, (uint)buf.Capacity);
    if (len > (uint)buf.Capacity) {
      buf = new StringBuilder((int)len);
      len = GetLongPathNameW(probe, buf, (uint)buf.Capacity);
    }
    string resolved = (len > 0 && len < (uint)buf.Capacity) ? buf.ToString() : probe;
    return string.IsNullOrEmpty(suffix) ? resolved : System.IO.Path.Combine(resolved, suffix);
  }

  // The backdrop's brush and window procedure live here, in C# statics, so
  // they survive a PowerShell module reload: the window class is registered
  // once per process and must never point at a collected delegate.
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern uint RegisterClipboardFormatW(string lpszFormat);
  [DllImport("kernel32.dll")] public static extern IntPtr GlobalAlloc(uint uFlags, UIntPtr dwBytes);
  [DllImport("kernel32.dll")] public static extern IntPtr GlobalLock(IntPtr hMem);
  [DllImport("kernel32.dll")] public static extern bool GlobalUnlock(IntPtr hMem);
  [DllImport("kernel32.dll")] public static extern IntPtr GlobalFree(IntPtr hMem);
  [DllImport("kernel32.dll")] public static extern UIntPtr GlobalSize(IntPtr hMem);
  [DllImport("ole32.dll")] public static extern int OleInitialize(IntPtr pvReserved);
  [DllImport("ole32.dll")] public static extern void OleUninitialize();
  [DllImport("ole32.dll")] public static extern void ReleaseStgMedium(ref STGMEDIUM pmedium);
  [DllImport("shell32.dll")] public static extern int SHDoDragDrop(IntPtr hwnd, IDataObject pdtobj, IDropSource pdsrc, uint dwEffect, out uint pdwEffect);

  [ComImport, Guid("00000121-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  public interface IDropSource {
    [PreserveSig] int QueryContinueDrag([MarshalAs(UnmanagedType.Bool)] bool fEscapePressed, uint grfKeyState);
    [PreserveSig] int GiveFeedback(uint dwEffect);
  }

  public sealed class ScriptDropResult {
    public int HResult;
    public uint Effect;
  }

  sealed class ScriptDropSource : IDropSource {
    const int S_OK = 0;
    const int DRAGDROP_S_DROP = 0x00040100;
    const int DRAGDROP_S_CANCEL = 0x00040101;
    const int DRAGDROP_S_USEDEFAULTCURSORS = 0x00040102;
    const uint MK_LBUTTON = 0x0001;

    public int QueryContinueDrag(bool fEscapePressed, uint grfKeyState) {
      if (fEscapePressed) { return DRAGDROP_S_CANCEL; }
      if ((grfKeyState & MK_LBUTTON) == 0) { return DRAGDROP_S_DROP; }
      return S_OK;
    }

    public int GiveFeedback(uint dwEffect) {
      return DRAGDROP_S_USEDEFAULTCURSORS;
    }
  }

  sealed class ScriptEnumFormatEtc : IEnumFORMATETC {
    readonly FORMATETC[] formats;
    int index;

    public ScriptEnumFormatEtc(FORMATETC[] formats, int index) {
      this.formats = formats;
      this.index = index;
    }

    public int Next(int celt, FORMATETC[] rgelt, int[] pceltFetched) {
      int copied = 0;
      while (copied < celt && index < formats.Length) {
        rgelt[copied] = formats[index];
        copied++;
        index++;
      }
      if (pceltFetched != null && pceltFetched.Length > 0) { pceltFetched[0] = copied; }
      return copied == celt ? 0 : 1;
    }

    public int Skip(int celt) {
      int next = index + celt;
      if (next > formats.Length) { index = formats.Length; return 1; }
      index = next;
      return 0;
    }

    public int Reset() { index = 0; return 0; }
    public void Clone(out IEnumFORMATETC newEnum) { newEnum = new ScriptEnumFormatEtc(formats, index); }
  }

  public sealed class ScriptDataObject : IDataObject {
    const int DV_E_FORMATETC = unchecked((int)0x80040064);
    const int E_NOTIMPL = unchecked((int)0x80004001);
    const uint CF_HDROP = 15;
    const uint GMEM_MOVEABLE_ZEROINIT = 0x0042;
    readonly object gate = new object();
    readonly List<FORMATETC> formats = new List<FORMATETC>();
    readonly List<byte[]> payloads = new List<byte[]>();

    public static ScriptDataObject ForPaths(string[] paths) {
      var obj = new ScriptDataObject();
      obj.AddEntry((short)CF_HDROP, -1, BuildDropFilesBytes(paths));
      return obj;
    }

    public static ScriptDataObject ForShellItem(string name, byte[] contents) {
      var obj = new ScriptDataObject();
      short fgd = (short)RegisterClipboardFormatW("FileGroupDescriptorW");
      short fc = (short)RegisterClipboardFormatW("FileContents");
      byte[] body = contents ?? Encoding.UTF8.GetBytes("[InternetShortcut]\r\nURL=https://example.com/\r\n");
      obj.AddEntry(fgd, -1, BuildFileGroupDescriptorBytes(name, (uint)body.Length));
      obj.AddEntry(fc, 0, body);
      return obj;
    }

    public static byte[] BuildDropFilesBytes(string[] paths) {
      var bytes = new List<byte>(128);
      bytes.AddRange(BitConverter.GetBytes((uint)20)); // pFiles = sizeof(DROPFILES)
      bytes.AddRange(new byte[12]);                    // pt.x, pt.y, fNC = 0
      bytes.AddRange(BitConverter.GetBytes((uint)1));  // fWide = 1
      foreach (string p in paths) {
        bytes.AddRange(Encoding.Unicode.GetBytes(p + "\0"));
      }
      bytes.AddRange(Encoding.Unicode.GetBytes("\0"));
      return bytes.ToArray();
    }

    public static byte[] BuildFileGroupDescriptorBytes(string name, uint fileSizeLow) {
      byte[] buf = new byte[4 + 592];
      Buffer.BlockCopy(BitConverter.GetBytes((uint)1), 0, buf, 0, 4);        // cItems = 1
      Buffer.BlockCopy(BitConverter.GetBytes((uint)0x80004040), 0, buf, 4, 4); // FD_UNICODE | FD_PROGRESSUI | FD_FILESIZE
      Buffer.BlockCopy(BitConverter.GetBytes(fileSizeLow), 0, buf, 72, 4);    // nFileSizeLow
      byte[] nameBytes = Encoding.Unicode.GetBytes(name);
      int copyLen = Math.Min(nameBytes.Length, 518);
      Buffer.BlockCopy(nameBytes, 0, buf, 76, copyLen);                      // cFileName[260]
      return buf;
    }

    void AddEntry(short cfFormat, int lindex, byte[] data) {
      var fmt = new FORMATETC {
        cfFormat = cfFormat,
        ptd = IntPtr.Zero,
        dwAspect = DVASPECT.DVASPECT_CONTENT,
        lindex = lindex,
        tymed = TYMED.TYMED_HGLOBAL
      };
      lock (gate) {
        for (int i = 0; i < formats.Count; i++) {
          if (formats[i].cfFormat == cfFormat && formats[i].lindex == lindex) {
            formats[i] = fmt;
            payloads[i] = data;
            return;
          }
        }
        formats.Add(fmt);
        payloads.Add(data);
      }
    }

    int FindIndex(ref FORMATETC fmt) {
      if (fmt.dwAspect != DVASPECT.DVASPECT_CONTENT || (fmt.tymed & TYMED.TYMED_HGLOBAL) == 0) {
        return -1;
      }
      for (int i = 0; i < formats.Count; i++) {
        if (formats[i].cfFormat == fmt.cfFormat && (formats[i].lindex == -1 || formats[i].lindex == fmt.lindex)) {
          return i;
        }
      }
      return -1;
    }

    static IntPtr AllocHGlobal(byte[] data) {
      IntPtr hMem = GlobalAlloc(GMEM_MOVEABLE_ZEROINIT, (UIntPtr)Math.Max(1, data.Length));
      if (hMem == IntPtr.Zero) { throw new OutOfMemoryException("GlobalAlloc failed."); }
      IntPtr ptr = GlobalLock(hMem);
      if (ptr == IntPtr.Zero) { GlobalFree(hMem); throw new InvalidOperationException("GlobalLock failed."); }
      try {
        if (data.Length > 0) { Marshal.Copy(data, 0, ptr, data.Length); }
      } finally {
        GlobalUnlock(hMem);
      }
      return hMem;
    }

    static byte[] ReadHGlobal(IntPtr hMem) {
      if (hMem == IntPtr.Zero) { return new byte[0]; }
      ulong size = GlobalSize(hMem).ToUInt64();
      byte[] bytes = new byte[size];
      if (size > 0) {
        IntPtr ptr = GlobalLock(hMem);
        if (ptr != IntPtr.Zero) {
          try { Marshal.Copy(ptr, bytes, 0, (int)size); } finally { GlobalUnlock(hMem); }
        }
      }
      return bytes;
    }

    public byte[] TryGetDataBytes(string formatName) {
      short cf = (short)RegisterClipboardFormatW(formatName);
      lock (gate) {
        for (int i = 0; i < formats.Count; i++) {
          if (formats[i].cfFormat == cf) { return (byte[])payloads[i].Clone(); }
        }
      }
      return null;
    }

    public void GetData(ref FORMATETC format, out STGMEDIUM medium) {
      byte[] copy;
      lock (gate) {
        int idx = FindIndex(ref format);
        if (idx < 0) { throw new COMException("DV_E_FORMATETC", DV_E_FORMATETC); }
        copy = payloads[idx];
      }
      medium = new STGMEDIUM {
        tymed = TYMED.TYMED_HGLOBAL,
        unionmember = AllocHGlobal(copy),
        pUnkForRelease = null
      };
    }

    public void GetDataHere(ref FORMATETC format, ref STGMEDIUM medium) {
      throw new COMException("E_NOTIMPL", E_NOTIMPL);
    }

    public int QueryGetData(ref FORMATETC format) {
      lock (gate) {
        return FindIndex(ref format) >= 0 ? 0 : DV_E_FORMATETC;
      }
    }

    public int GetCanonicalFormatEtc(ref FORMATETC formatIn, out FORMATETC formatOut) {
      formatOut = formatIn;
      formatOut.ptd = IntPtr.Zero;
      return 0x00040130; // DATA_S_SAMEFORMATETC
    }

    public void SetData(ref FORMATETC formatIn, ref STGMEDIUM medium, bool release) {
      if ((medium.tymed & TYMED.TYMED_HGLOBAL) != 0) {
        AddEntry(formatIn.cfFormat, formatIn.lindex, ReadHGlobal(medium.unionmember));
      }
      if (release) {
        STGMEDIUM tmp = medium;
        ReleaseStgMedium(ref tmp);
      }
    }

    public IEnumFORMATETC EnumFormatEtc(DATADIR direction) {
      if (direction != DATADIR.DATADIR_GET) { throw new COMException("E_NOTIMPL", E_NOTIMPL); }
      lock (gate) { return new ScriptEnumFormatEtc(formats.ToArray(), 0); }
    }

    public int DAdvise(ref FORMATETC pFormatetc, ADVF advf, IAdviseSink adviseSink, out int connection) {
      connection = 0;
      return E_NOTIMPL;
    }
    public void DUnadvise(int connection) { throw new COMException("E_NOTIMPL", E_NOTIMPL); }
    public int EnumDAdvise(out IEnumSTATDATA enumAdvise) { enumAdvise = null; return E_NOTIMPL; }
  }

  public static ScriptDropResult RunOleDrop(int x, int y, IDataObject data, uint allowedEffects) {
    const uint MOVE_ABS_VDESK = 0x0001 | 0x8000 | 0x4000;
    const uint LEFT_DOWN = 0x0002;
    const uint LEFT_UP = 0x0004;
    int startDx = 0, startDy = 0, endDx = 0, endDy = 0;
    VirtualDesktopPoint(x - 2, y, out startDx, out startDy);
    VirtualDesktopPoint(x, y, out endDx, out endDy);

    // Fail fast (e.g. Win32 error 5 under UIPI/sandbox) before entering SHDoDragDrop.
    SendMousePacket(startDx, startDy, MOVE_ABS_VDESK);
    SendMousePacket(startDx, startDy, LEFT_DOWN);

    var result = new ScriptDropResult();
    Exception threadError = null;
    bool leftUpSent = false;
    try {
      var driver = new Thread(() => {
        try {
          Thread.Sleep(35);
          SendMousePacket(endDx, endDy, MOVE_ABS_VDESK);
          Thread.Sleep(35);
          SendMousePacket(endDx, endDy, LEFT_UP);
          leftUpSent = true;
        } catch {}
      });
      driver.IsBackground = true;

      var thread = new Thread(() => {
        int init = OleInitialize(IntPtr.Zero);
        bool initialized = init == 0 || init == 1;
        try {
          driver.Start();
          var source = new ScriptDropSource();
          uint finalEffect = 0;
          result.HResult = SHDoDragDrop(IntPtr.Zero, data, source, allowedEffects, out finalEffect);
          result.Effect = finalEffect;
        } catch (Exception ex) {
          threadError = ex;
        } finally {
          if (initialized) { OleUninitialize(); }
        }
      });
      thread.SetApartmentState(ApartmentState.STA);
      thread.Start();
      thread.Join();
      driver.Join(500);
    } finally {
      if (!leftUpSent) {
        try { SendMousePacket(endDx, endDy, LEFT_UP); } catch {}
      }
    }
    if (threadError != null) { throw threadError; }
    return result;
  }

  public static IntPtr BackdropBrush = IntPtr.Zero;
  static readonly WndProc backdropProc = BackdropWndProc;

  public static IntPtr BackdropProcPtr() {
    return Marshal.GetFunctionPointerForDelegate(backdropProc);
  }

  static IntPtr BackdropWndProc(IntPtr h, uint msg, IntPtr w, IntPtr l) {
    if (msg == 0x000F) {
      PAINTSTRUCT ps;
      IntPtr dc = BeginPaint(h, out ps);
      RECT r;
      GetClientRect(h, out r);
      FillRect(dc, ref r, BackdropBrush);
      EndPaint(h, ref ps);
      return IntPtr.Zero;
    }
    if (msg == 0x0014) {
      return (IntPtr)1;
    }
    return DefWindowProcW(h, msg, w, l);
  }
}
"@

# https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindow
$script:GW_HWNDNEXT = 2
$script:GWL_STYLE = -16
$script:GWL_EXSTYLE = -20
$script:WS_EX_TOPMOST = 0x8
$script:WS_CHILD = [uint32]1073741824
$script:WS_POPUP = [uint32]2147483648
$script:WS_VISIBLE = [uint32]268435456
$script:WS_EX_NOACTIVATE = [uint32]134217728
$script:WS_EX_TOOLWINDOW = [uint32]128
$script:SW_SHOWNOACTIVATE = 4
$script:SRCCOPY_CAPTUREBLT = 0x40CC0020 # SRCCOPY | CAPTUREBLT
$script:SPACE_CLASS = 'DeskSpaceSpace'
$script:BACKDROP_CLASS = 'DeskSpaceOnScreenBackdrop'
$script:BACKDROP_TITLE = 'DeskSpace on-screen backdrop'

# The running instance and the backdrop's window.
$script:Instance = $null
$script:Backdrop = $null
$script:Checks = [System.Collections.Generic.List[object]]::new()
$script:MousePacketHook = $null
$script:KeyPacketHook = $null
$script:FocusDesktopHook = $null
$script:DropHook = $null

# A check whose branch this machine does not select is reported, never passed.
function Assert-Check {
    <#
    .SYNOPSIS
        Records one PASS, FAIL, or NOT COVERED row for Complete-Checks.
    #>
    param(
        [Parameter(Mandatory)][string]$Name,
        [Parameter(Mandatory)][bool]$Ok,
        [string]$Detail = '',
        [switch]$NotCovered
    )
    $status = if ($NotCovered) { 'NOT COVERED' } elseif ($Ok) { 'PASS' } else { 'FAIL' }
    $script:Checks.Add([pscustomobject]@{ Name = $Name; Status = $status; Detail = $Detail })
}

function Complete-Checks {
    <#
    .SYNOPSIS
        Prints the checks' table and exits non-zero when anything failed.
    #>
    $nameWidth = 4
    foreach ($check in $script:Checks) {
        $nameWidth = [Math]::Max($nameWidth, $check.Name.Length)
    }
    $failed = $false
    foreach ($check in $script:Checks) {
        if ($check.Status -eq 'FAIL') { $failed = $true }
        '{0}  {1,-11}  {2}' -f $check.Name.PadRight($nameWidth), $check.Status, $check.Detail
    }
    if ($failed) { exit 1 }
}

function ConvertTo-ColorRef {
    # "#RRGGBB", "RRGGBB", or a number, to a COLORREF (0x00BBGGRR).
    param([Parameter(Mandatory)]$Color)
    if ($Color -is [int] -or $Color -is [long]) {
        $value = [int]$Color
        return [uint32]((($value -band 0xFF) -shl 16) -bor ($value -band 0xFF00) -bor (($value -shr 16) -band 0xFF))
    }
    $text = ([string]$Color).TrimStart('#')
    if ($text -notmatch '^[0-9a-fA-F]{6}$') {
        throw "a backdrop color must be RRGGBB or #RRGGBB: $Color"
    }
    $r = [Convert]::ToInt32($text.Substring(0, 2), 16)
    $g = [Convert]::ToInt32($text.Substring(2, 2), 16)
    $b = [Convert]::ToInt32($text.Substring(4, 2), 16)
    [uint32]($r -bor ($g -shl 8) -bor ($b -shl 16))
}

function Format-CloakState {
    # DWM_CLOAKED_APP = 0x1, DWM_CLOAKED_SHELL = 0x2, DWM_CLOAKED_INHERITED = 0x4
    # https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute
    param([uint32]$Cloaked)
    if ($Cloaked -eq 0) { return 'none' }
    $reasons = [System.Collections.Generic.List[string]]::new()
    if (($Cloaked -band 0x1) -ne 0) { $reasons.Add('app') }
    if (($Cloaked -band 0x2) -ne 0) { $reasons.Add('shell') }
    if (($Cloaked -band 0x4) -ne 0) { $reasons.Add('inherited') }
    $known = $Cloaked -band ([uint32]0x7)
    if ($Cloaked -ne $known) { $reasons.Add('other') }
    '{0} (0x{1:X})' -f ($reasons -join '+'), $Cloaked
}

function New-WindowInfo {
    param([IntPtr]$Handle, [int]$Index)
    $rect = New-Object DeskSpaceOnScreen+RECT
    [void][DeskSpaceOnScreen]::GetWindowRect($Handle, [ref]$rect)
    $style = [DeskSpaceOnScreen]::GetWindowLongPtrW($Handle, $script:GWL_STYLE).ToInt64()
    $exStyle = [DeskSpaceOnScreen]::GetWindowLongPtrW($Handle, $script:GWL_EXSTYLE).ToInt64()
    $cloaked = [DeskSpaceOnScreen]::WindowCloaked($Handle)
    [pscustomobject]@{
        Class   = [DeskSpaceOnScreen]::ClassOf($Handle)
        Handle  = $Handle
        Visible = [DeskSpaceOnScreen]::IsWindowVisible($Handle)
        Cloaked = $cloaked
        Cloak   = (Format-CloakState $cloaked)
        Left    = $rect.L
        Top     = $rect.T
        Right   = $rect.R
        Bottom  = $rect.B
        Width   = $rect.R - $rect.L
        Height  = $rect.B - $rect.T
        Style   = $style
        Child   = ($style -band $script:WS_CHILD) -ne 0
        ExStyle = $exStyle
        Topmost = ($exStyle -band $script:WS_EX_TOPMOST) -ne 0
        Dpi     = [DeskSpaceOnScreen]::GetDpiForWindow($Handle)
        Z       = $Index
    }
}

function Get-CaptureState {
    <#
    .SYNOPSIS
        The session, input desktop, and per-window cloak state before a screen capture.
    #>
    $sessionId = [uint32]0
    [void][DeskSpaceOnScreen]::ProcessIdToSessionId(
        [DeskSpaceOnScreen]::GetCurrentProcessId(), [ref]$sessionId
    )
    $consoleSessionId = [DeskSpaceOnScreen]::WTSGetActiveConsoleSessionId()
    $isConsole = ($sessionId -eq $consoleSessionId)
    $locked = [DeskSpaceOnScreen]::IsWorkstationLocked()
    $inputDesktop = [DeskSpaceOnScreen]::InputDesktopName()
    $windows = @(if ($script:Instance) {
            Get-DeskSpaceWindows | ForEach-Object {
                [pscustomobject]@{
                    Handle  = $_.Handle
                    Class   = $_.Class
                    Visible = $_.Visible
                    Cloaked = $_.Cloaked
                    Cloak   = $_.Cloak
                }
            }
        })
    $role = if ($isConsole) { 'console' } else { "non-console (console=$consoleSessionId)" }
    $lockText = if ($locked) { 'locked' } else { 'unlocked' }
    $winText = if ($windows.Count -eq 0) {
        'none'
    } else {
        ($windows | ForEach-Object {
                '{0} 0x{1:X} visible={2} cloak={3}' -f $_.Class, $_.Handle.ToInt64(), $_.Visible, $_.Cloak
            }) -join ', '
    }
    [pscustomobject]@{
        SessionId        = $sessionId
        ConsoleSessionId = $consoleSessionId
        IsConsole        = $isConsole
        Locked           = $locked
        InputDesktop     = $inputDesktop
        Windows          = $windows
        Summary          = "session $sessionId ($role, $lockText), desktop '$inputDesktop'; windows: $winText"
    }
}

function Get-DeskSpaceWindows {
    <#
    .SYNOPSIS
        Every window of the running DeskSpace: top-level ones in z-order, then
        any hosted children. `Z` is -1 for a child.
    #>
    if (-not $script:Instance) {
        throw 'DeskSpace is not running; call Start-DeskSpace first.'
    }
    $pidOfInterest = [uint32]$script:Instance.Process.Id
    $windows = [System.Collections.Generic.List[object]]::new()
    $seen = [System.Collections.Generic.HashSet[IntPtr]]::new()
    $window = [DeskSpaceOnScreen]::GetTopWindow([IntPtr]::Zero)
    $index = 0
    while ($window -ne [IntPtr]::Zero) {
        $owner = [uint32]0
        [void][DeskSpaceOnScreen]::GetWindowThreadProcessId($window, [ref]$owner)
        if ($owner -eq $pidOfInterest) {
            $windows.Add((New-WindowInfo $window $index))
            [void]$seen.Add($window)
        }
        $window = [DeskSpaceOnScreen]::GetWindow($window, $script:GW_HWNDNEXT)
        $index++
    }
    foreach ($handle in [DeskSpaceOnScreen]::WindowsOfProcess($pidOfInterest)) {
        if (-not $seen.Contains($handle)) {
            $windows.Add((New-WindowInfo $handle -1))
        }
    }
    $windows
}

function Show-Backdrop {
    <#
    .SYNOPSIS
        A plain, topmost window of one color over the primary monitor.

    .DESCRIPTION
        The `--on-top` spaces draw above it, so a check can read the space's
        own pixels against a known color. One backdrop is live at a time;
        Stop-Backdrop removes it.

        The backdrop is topmost and covers the primary monitor, so other
        applications cannot show through where a shadow is measured. A
        topmost window created after the spaces would cover them, so show
        the backdrop first: Start-DeskSpace's `-BackdropColor` does that in
        the right order, and calling this while DeskSpace runs is refused.
    #>
    param([Parameter(Mandatory)][string]$Color)

    if ($script:Instance) {
        throw 'DeskSpace is running; pass -BackdropColor to Start-DeskSpace so the backdrop is created before the spaces.'
    }
    if ($script:Backdrop) { Stop-Backdrop }

    # Best effort: the coordinates and pixels agree only when this process
    # shares the spaces' per-monitor DPI awareness. An already-aware host
    # refuses the call, which is fine.
    [void][DeskSpaceOnScreen]::SetProcessDpiAwarenessContext([IntPtr](-4))

    $instance = [DeskSpaceOnScreen]::GetModuleHandleW($null)
    $class = New-Object DeskSpaceOnScreen+WNDCLASSW
    $class.style = 0
    $class.lpfnWndProc = [DeskSpaceOnScreen]::BackdropProcPtr()
    $class.hInstance = $instance
    $class.hbrBackground = [IntPtr]::Zero
    $class.lpszClassName = $script:BACKDROP_CLASS
    $atom = [DeskSpaceOnScreen]::RegisterClassW([ref]$class)
    if ($atom -eq 0) {
        # 1410: the class is already registered in this process, which
        # happens when a second run imports the module again. Its procedure
        # is the C# one above, so it is the same class.
        $code = [System.Runtime.InteropServices.Marshal]::GetLastWin32Error()
        if ($code -ne 1410) {
            throw "could not register $($script:BACKDROP_CLASS) (error $code)"
        }
    }

    [DeskSpaceOnScreen]::BackdropBrush = [DeskSpaceOnScreen]::CreateSolidBrush((ConvertTo-ColorRef $Color))
    $width = [DeskSpaceOnScreen]::GetSystemMetrics(0)
    $height = [DeskSpaceOnScreen]::GetSystemMetrics(1)
    if ($width -le 0 -or $height -le 0) {
        throw 'could not read the primary monitor size'
    }

    $style = [uint32]($script:WS_POPUP -bor $script:WS_VISIBLE)
    $exStyle = [uint32]($script:WS_EX_NOACTIVATE -bor $script:WS_EX_TOOLWINDOW -bor $script:WS_EX_TOPMOST)
    $window = [DeskSpaceOnScreen]::CreateWindowExW(
        $exStyle, $script:BACKDROP_CLASS, $script:BACKDROP_TITLE, $style,
        0, 0, $width, $height,
        [IntPtr]::Zero, [IntPtr]::Zero, $instance, [IntPtr]::Zero)
    if ($window -eq [IntPtr]::Zero) {
        throw 'could not create the backdrop window'
    }
    [void][DeskSpaceOnScreen]::ShowWindow($window, $script:SW_SHOWNOACTIVATE)
    $script:Backdrop = $window
}

function Stop-Backdrop {
    <#
    .SYNOPSIS
        Removes the backdrop window Show-Backdrop made, if any.
    #>
    if ($script:Backdrop) {
        [void][DeskSpaceOnScreen]::DestroyWindow($script:Backdrop)
        $script:Backdrop = $null
    }
    if ([DeskSpaceOnScreen]::BackdropBrush -ne [IntPtr]::Zero) {
        [void][DeskSpaceOnScreen]::DeleteObject([DeskSpaceOnScreen]::BackdropBrush)
        [DeskSpaceOnScreen]::BackdropBrush = [IntPtr]::Zero
    }
}

function Start-DeskSpace {
    <#
    .SYNOPSIS
        Builds DeskSpace, starts it on a scratch config, and waits for its spaces.

    .DESCRIPTION
        The config is TOML text (or the path to a file), written to a fresh
        folder under %TEMP%. The app runs with `--config`, `--on-top`, and
        `--no-icons`, so the spaces draw above other windows and Explorer's
        desktop is untouched. Returns once every space window is visible and
        its rect has held still for 500 ms. Stop-DeskSpace ends it and removes
        the folder.

        `-BackdropColor` shows a plain window of that color under the spaces
        before they start, so pixel checks read the shadow against a known
        color rather than the desktop. The backdrop goes away with the
        instance.
    #>
    param(
        [Parameter(Mandatory)][string]$Config,
        [int]$TimeoutSeconds = 30,
        # A plain backdrop color ("RRGGBB" or "#RRGGBB") behind the spaces.
        [string]$BackdropColor = '',
        # Extra app flags, after `--config`, `--on-top`, and `--no-icons`.
        [string[]]$AppArgs = @()
    )

    if ($script:Instance) { Stop-DeskSpace }

    $repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
    & (Join-Path $repo 'scripts/dev.ps1') -NoRun | Out-Null
    $exe = Join-Path $repo 'target/debug/deskspace.exe'
    if (-not (Test-Path $exe)) {
        throw "the build did not write $exe"
    }

    $folder = Join-Path $env:TEMP ('deskspace-onscreen-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    $configPath = Join-Path $folder 'deskspace.toml'
    if (-not $Config.Contains("`n") -and -not $Config.Contains("`r") -and $Config.IndexOfAny([System.IO.Path]::GetInvalidPathChars()) -lt 0 -and (Test-Path -LiteralPath $Config -PathType Leaf)) {
        $Config = Get-Content -Raw -LiteralPath $Config
    }
    Set-Content -Path $configPath -Value $Config -Encoding utf8 -NoNewline

    # Before the spaces: a topmost window made later would cover them.
    if ($BackdropColor) { Show-Backdrop -Color $BackdropColor }

    $process = Start-Process -FilePath $exe -PassThru -ArgumentList (@(
        '--config', $configPath, '--on-top', '--no-icons'
    ) + $AppArgs)
    $script:Instance = [pscustomobject]@{
        Process    = $process
        Folder     = $folder
        ConfigPath = $configPath
    }

    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    $lastRects = $null
    $steadySince = $null
    while ((Get-Date) -lt $deadline) {
        if ($process.HasExited) {
            Stop-DeskSpace
            throw ('DeskSpace exited with code ' + $process.ExitCode + ' before its spaces showed')
        }
        $spaces = @(Get-DeskSpaceWindows | Where-Object {
                $_.Class -eq $script:SPACE_CLASS -and $_.Visible
            })
        if ($spaces.Count -gt 0) {
            $rects = ($spaces | ForEach-Object { "$($_.Handle):$($_.Left),$($_.Top),$($_.Width),$($_.Height)" }) -join ';'
            if ($rects -ne $lastRects) {
                $lastRects = $rects
                $steadySince = Get-Date
            } elseif (((Get-Date) - $steadySince).TotalMilliseconds -ge 500) {
                return $script:Instance
            }
        }
        Start-Sleep -Milliseconds 100
    }

    Stop-DeskSpace
    throw "DeskSpace's spaces did not settle within $TimeoutSeconds s"
}

function Stop-DeskSpace {
    <#
    .SYNOPSIS
        Ends the instance Start-DeskSpace made and deletes its scratch folder.
        The backdrop goes too, even when no instance ever started.
    #>
    Stop-Backdrop
    if (-not $script:Instance) { return }
    try {
        if (-not $script:Instance.Process.HasExited) {
            Stop-Process -Id $script:Instance.Process.Id -Force
            [void]$script:Instance.Process.WaitForExit(5000)
        }
    } finally {
        Remove-Item -Recurse -Force $script:Instance.Folder -ErrorAction SilentlyContinue
        $script:Instance = $null
    }
}

function Get-ScreenPixels {
    <#
    .SYNOPSIS
        The screen's composed pixels in a rectangle, as BGR bytes.

    .DESCRIPTION
        Reads the desktop's own DC with BitBlt and CAPTUREBLT, so layered and
        composition windows are included when Windows lets them be. The result
        is a top-down 32-bit buffer: B, G, R, A per pixel. Use Get-Pixel for
        one pixel.
    #>
    param([Parameter(Mandatory)][psobject]$Rect)

    $left = [int]$Rect.Left
    $top = [int]$Rect.Top
    $width = [int]$Rect.Width
    $height = [int]$Rect.Height
    if ($width -le 0 -or $height -le 0) {
        throw "the capture rectangle is empty: ${width}x${height}"
    }

    $screen = [DeskSpaceOnScreen]::GetDC([IntPtr]::Zero)
    if ($screen -eq [IntPtr]::Zero) { throw 'could not read the screen' }
    $memory = [DeskSpaceOnScreen]::CreateCompatibleDC($screen)
    $bitmap = [DeskSpaceOnScreen]::CreateCompatibleBitmap($screen, $width, $height)
    if ($bitmap -eq [IntPtr]::Zero) {
        [void][DeskSpaceOnScreen]::DeleteDC($memory)
        [void][DeskSpaceOnScreen]::ReleaseDC([IntPtr]::Zero, $screen)
        throw 'could not make the capture bitmap'
    }

    try {
        $previous = [DeskSpaceOnScreen]::SelectObject($memory, $bitmap)
        $copied = [DeskSpaceOnScreen]::BitBlt(
            $memory, 0, 0, $width, $height,
            $screen, $left, $top, $script:SRCCOPY_CAPTUREBLT)
        if (-not $copied) {
            throw 'BitBlt could not read the screen'
        }

        # A struct nested in another is copied on property access, so build the
        # header on its own and assign it once.
        $header = New-Object DeskSpaceOnScreen+BITMAPINFOHEADER
        $header.biSize = [System.Runtime.InteropServices.Marshal]::SizeOf([type][DeskSpaceOnScreen+BITMAPINFOHEADER])
        $header.biWidth = $width
        # Negative: top-down rows, as Get-Pixel reads them.
        $header.biHeight = -$height
        $header.biPlanes = 1
        $header.biBitCount = 32
        $header.biCompression = 0
        $info = New-Object DeskSpaceOnScreen+BITMAPINFO
        $info.bmiHeader = $header
        $bytes = New-Object byte[] ($width * $height * 4)
        # GetDIBits refuses a bitmap that is still selected into a DC.
        [void][DeskSpaceOnScreen]::SelectObject($memory, $previous)
        $buffer = [System.Runtime.InteropServices.Marshal]::AllocHGlobal($bytes.Length)
        try {
            $lines = [DeskSpaceOnScreen]::GetDIBits($screen, $bitmap, 0, $height, $buffer, [ref]$info, 0)
            if ($lines -ne $height) {
                $win32Error = [System.Runtime.InteropServices.Marshal]::GetLastWin32Error()
                throw "GetDIBits read $lines of $height rows (Win32 error $win32Error)"
            }
            [System.Runtime.InteropServices.Marshal]::Copy($buffer, $bytes, 0, $bytes.Length)
        } finally {
            [System.Runtime.InteropServices.Marshal]::FreeHGlobal($buffer)
        }
    } finally {
        [void][DeskSpaceOnScreen]::DeleteObject($bitmap)
        [void][DeskSpaceOnScreen]::DeleteDC($memory)
        [void][DeskSpaceOnScreen]::ReleaseDC([IntPtr]::Zero, $screen)
    }

    [pscustomobject]@{ Width = $width; Height = $height; Top = $top; Left = $left; Bgr = $bytes }
}

function Get-Pixel {
    <#
    .SYNOPSIS
        One pixel of a Get-ScreenPixels result, as R, G, and B.
    #>
    param(
        [Parameter(Mandatory)][psobject]$Pixels,
        [Parameter(Mandatory)][int]$X,
        [Parameter(Mandatory)][int]$Y
    )
    if ($X -lt 0 -or $Y -lt 0 -or $X -ge $Pixels.Width -or $Y -ge $Pixels.Height) {
        throw "pixel ($X, $Y) is outside $($Pixels.Width)x$($Pixels.Height)"
    }
    $index = ($Y * $Pixels.Width + $X) * 4
    [pscustomobject]@{
        B = $Pixels.Bgr[$index]
        G = $Pixels.Bgr[$index + 1]
        R = $Pixels.Bgr[$index + 2]
        A = $Pixels.Bgr[$index + 3]
    }
}

function Assert-ValidFixture {
    param([Parameter(Mandatory)][psobject]$Fixture)
    if ($null -eq $Fixture -or -not ($Fixture.PSObject.Properties.Name -contains 'Root') -or
        [string]::IsNullOrWhiteSpace([string]$Fixture.Root)) {
        throw 'Fixture must be an object returned by New-DeskSpaceFixture.'
    }
    $root = [DeskSpaceOnScreen]::LongPath([string]$Fixture.Root).TrimEnd('\', '/')
    $tempRoot = [DeskSpaceOnScreen]::LongPath($env:TEMP).TrimEnd('\', '/')
    $parent = [System.IO.Path]::GetDirectoryName($root)
    $leaf = [System.IO.Path]::GetFileName($root)
    if ($null -eq $parent -or $parent.TrimEnd('\', '/') -ine $tempRoot -or
        $leaf -notmatch '^deskspace-fixture-[0-9a-f]{32}$') {
        throw "Refused fixture root outside %TEMP%\deskspace-fixture-*: $root"
    }
    $root
}

function Assert-FixturePath {
    param(
        [Parameter(Mandatory)][psobject]$Fixture,
        [Parameter(Mandatory)][string]$Path
    )
    $root = Assert-ValidFixture -Fixture $Fixture
    if ([string]::IsNullOrWhiteSpace($Path)) {
        throw "Refused empty path for fixture '$root'."
    }
    $resolved = [DeskSpaceOnScreen]::LongPath($Path)
    $prefix = $root + '\'
    if (-not $resolved.StartsWith($prefix, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "Refused path outside fixture '$root': $Path"
    }
    $resolved
}

function Set-FixedTimes {
    param(
        [Parameter(Mandatory)][string]$Path,
        [Parameter(Mandatory)][datetime]$UtcTime
    )
    if (Test-Path -LiteralPath $Path -PathType Container) {
        [System.IO.Directory]::SetCreationTimeUtc($Path, $UtcTime)
        [System.IO.Directory]::SetLastWriteTimeUtc($Path, $UtcTime)
    } else {
        [System.IO.File]::SetCreationTimeUtc($Path, $UtcTime)
        [System.IO.File]::SetLastWriteTimeUtc($Path, $UtcTime)
    }
}

function New-DeskSpaceFixture {
    <#
    .SYNOPSIS
        Creates a fresh %TEMP% fixture folder with named files, folders, a
        shortcut, and fixed sizes and timestamps.
    #>
    $rawRoot = Join-Path $env:TEMP ('deskspace-fixture-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Force -Path $rawRoot | Out-Null
    $root = [DeskSpaceOnScreen]::LongPath($rawRoot).TrimEnd('\', '/')

    $alpha = Join-Path $root 'alpha.txt'
    $beta = Join-Path $root 'beta.log'
    $notes = Join-Path $root 'notes'
    $nested = Join-Path $notes 'readme.md'
    $empty = Join-Path $root 'empty'
    $shortcut = Join-Path $root 'alpha-link.lnk'

    New-Item -ItemType Directory -Force -Path $notes | Out-Null
    New-Item -ItemType Directory -Force -Path $empty | Out-Null

    [System.IO.File]::WriteAllBytes($alpha, [System.Text.Encoding]::ASCII.GetBytes('a' * 1024))
    [System.IO.File]::WriteAllBytes($beta, [System.Text.Encoding]::ASCII.GetBytes('b' * 4096))
    [System.IO.File]::WriteAllBytes($nested, [System.Text.Encoding]::ASCII.GetBytes('n' * 512))

    $wsh = New-Object -ComObject WScript.Shell
    try {
        $lnk = $wsh.CreateShortcut($shortcut)
        $lnk.TargetPath = $alpha
        $lnk.WorkingDirectory = $root
        $lnk.Description = 'DeskSpace fixture shortcut'
        $lnk.Save()
    } finally {
        [void][System.Runtime.InteropServices.Marshal]::FinalReleaseComObject($wsh)
    }

    Set-FixedTimes -Path $alpha -UtcTime ([datetime]::Parse('2026-01-15T12:00:00Z').ToUniversalTime())
    Set-FixedTimes -Path $beta -UtcTime ([datetime]::Parse('2026-02-20T15:30:00Z').ToUniversalTime())
    Set-FixedTimes -Path $nested -UtcTime ([datetime]::Parse('2026-03-10T09:00:00Z').ToUniversalTime())
    Set-FixedTimes -Path $notes -UtcTime ([datetime]::Parse('2026-03-10T09:00:00Z').ToUniversalTime())
    Set-FixedTimes -Path $empty -UtcTime ([datetime]::Parse('2026-04-05T08:00:00Z').ToUniversalTime())
    Set-FixedTimes -Path $shortcut -UtcTime ([datetime]::Parse('2026-05-01T10:00:00Z').ToUniversalTime())

    [pscustomobject]@{
        Root        = $root
        Alpha       = $alpha
        Beta        = $beta
        NotesFolder = $notes
        NestedFile  = $nested
        EmptyFolder = $empty
        Shortcut    = $shortcut
        Files       = @($alpha, $beta, $nested)
        Folders     = @($notes, $empty)
    }
}

function Set-FixtureReadOnly {
    <#
    .SYNOPSIS
        Sets or clears the ReadOnly attribute on a path inside a fixture.
    #>
    param(
        [Parameter(Mandatory)][psobject]$Fixture,
        [Parameter(Mandatory)][string]$Path,
        [bool]$ReadOnly = $true
    )
    $target = Assert-FixturePath -Fixture $Fixture -Path $Path
    if (-not (Test-Path -LiteralPath $target)) {
        throw "Fixture path does not exist: $target"
    }
    $attrs = [System.IO.File]::GetAttributes($target)
    if ($ReadOnly) {
        $attrs = $attrs -bor [System.IO.FileAttributes]::ReadOnly
    } else {
        $attrs = $attrs -band (-bnot [System.IO.FileAttributes]::ReadOnly)
    }
    [System.IO.File]::SetAttributes($target, $attrs)
}

function Hold-FixtureOpen {
    <#
    .SYNOPSIS
        Opens a fixture file with FileShare.None so moves, renames, and deletes
        are refused until the returned stream is closed.
    #>
    param(
        [Parameter(Mandatory)][psobject]$Fixture,
        [Parameter(Mandatory)][string]$Path
    )
    $target = Assert-FixturePath -Fixture $Fixture -Path $Path
    [System.IO.File]::Open(
        $target,
        [System.IO.FileMode]::Open,
        [System.IO.FileAccess]::ReadWrite,
        [System.IO.FileShare]::None
    )
}

function Get-RecycleBinItem {
    <#
    .SYNOPSIS
        Lists Recycle Bin items (Shell NameSpace(10)) whose original location
        lies inside the given fixture, optionally filtered by name or path.
    #>
    param(
        [Parameter(Mandatory)][psobject]$Fixture,
        [string]$Name = '',
        [string]$OriginalPath = ''
    )
    $root = Assert-ValidFixture -Fixture $Fixture
    $prefix = $root + '\'
    $wantedPath = if (-not [string]::IsNullOrEmpty($OriginalPath)) {
        Assert-FixturePath -Fixture $Fixture -Path $OriginalPath
    } else {
        ''
    }
    if (-not [string]::IsNullOrEmpty($Name)) {
        [void](Assert-FixturePath -Fixture $Fixture -Path (Join-Path $root $Name))
    }

    $shell = New-Object -ComObject Shell.Application
    $matches = [System.Collections.Generic.List[object]]::new()
    try {
        $bin = $shell.NameSpace(10)
        if ($null -eq $bin) { return @() }
        foreach ($item in $bin.Items()) {
            $deletedFrom = [string]$item.ExtendedProperty('System.Recycle.DeletedFrom')
            if ([string]::IsNullOrWhiteSpace($deletedFrom)) { continue }
            $displayName = [string]$item.Name
            $recyclePath = [string]$item.Path
            $origin = Join-Path $deletedFrom $displayName
            if ([string]::IsNullOrEmpty([System.IO.Path]::GetExtension($origin)) -and
                -not [string]::IsNullOrEmpty([System.IO.Path]::GetExtension($recyclePath))) {
                $origin = $origin + [System.IO.Path]::GetExtension($recyclePath)
            }
            $origin = [DeskSpaceOnScreen]::LongPath($origin)
            if (-not $origin.StartsWith($prefix, [System.StringComparison]::OrdinalIgnoreCase)) {
                continue
            }
            $leaf = [System.IO.Path]::GetFileName($origin)
            if ($wantedPath -and ($origin -ine $wantedPath)) { continue }
            if ($Name -and ($leaf -ine $Name) -and ($displayName -ine $Name)) { continue }
            $matches.Add([pscustomobject]@{
                    Name         = $leaf
                    OriginalPath = $origin
                    DeletedFrom  = $deletedFrom
                    RecyclePath  = $recyclePath
                    DeletedAt    = $item.ExtendedProperty('System.Recycle.DateDeleted')
                })
        }
    } finally {
        [void][System.Runtime.InteropServices.Marshal]::FinalReleaseComObject($shell)
    }
    $matches.ToArray()
}

function Clear-FixtureRecycleBin {
    <#
    .SYNOPSIS
        Permanently removes only the given fixture's items from the Recycle Bin,
        leaving every other item in the user's Recycle Bin untouched.
    #>
    param(
        [Parameter(Mandatory)][psobject]$Fixture,
        [string]$OriginalPath = ''
    )
    [void](Assert-ValidFixture -Fixture $Fixture)
    if (-not [string]::IsNullOrEmpty($OriginalPath)) {
        $OriginalPath = Assert-FixturePath -Fixture $Fixture -Path $OriginalPath
    }
    $items = @(Get-RecycleBinItem -Fixture $Fixture -OriginalPath $OriginalPath)
    $removed = 0
    foreach ($entry in $items) {
        [void](Assert-FixturePath -Fixture $Fixture -Path $entry.OriginalPath)
        $rPath = [string]$entry.RecyclePath
        $rDir = [System.IO.Path]::GetDirectoryName($rPath)
        $rLeaf = [System.IO.Path]::GetFileName($rPath)
        if ([string]::IsNullOrWhiteSpace($rDir) -or
            $rPath -notmatch '[\\/]\$Recycle\.Bin[\\/]' -or
            -not $rLeaf.StartsWith('$R', [System.StringComparison]::OrdinalIgnoreCase)) {
            throw "Refused unexpected Recycle Bin backing path: $rPath"
        }
        $iPath = Join-Path $rDir ('$I' + $rLeaf.Substring(2))
        foreach ($candidate in @($rPath, $iPath)) {
            if (Test-Path -LiteralPath $candidate) {
                Remove-Item -LiteralPath $candidate -Recurse -Force
            }
        }
        $removed++
    }
    $removed
}

function Send-MousePacket {
    param([int]$Dx, [int]$Dy, [uint32]$Flags)
    if ($null -ne $script:MousePacketHook) {
        & $script:MousePacketHook $Dx $Dy $Flags
    } else {
        [DeskSpaceOnScreen]::SendMousePacket($Dx, $Dy, $Flags)
    }
}

function Invoke-DeskSpaceClick {
    <#
    .SYNOPSIS
        Clicks, double-clicks, or drags on the virtual desktop via SendInput
        (MOUSEINPUT), releasing any pressed button in finally.
    #>
    param(
        [Parameter(Mandatory)][int[]]$At,
        [ValidateSet('Left', 'Right')][string]$Button = 'Left',
        [ValidateRange(1, 2)][int]$Count = 1,
        [int[]]$DragTo = $null,
        [ValidateRange(1, 500)][int]$Steps = 12
    )
    if ($At.Count -ne 2) {
        throw "Invoke-DeskSpaceClick -At expects two coordinates (x, y), got $($At.Count)."
    }
    if ($null -ne $DragTo) {
        if ($DragTo.Count -ne 2) {
            throw "Invoke-DeskSpaceClick -DragTo expects two coordinates (x, y), got $($DragTo.Count)."
        }
        if ($Count -ne 1) {
            throw 'Invoke-DeskSpaceClick cannot combine -DragTo with -Count 2.'
        }
    }

    [uint32]$MOVE_ABS_VDESK = 0x0001 -bor 0x8000 -bor 0x4000
    [uint32]$LEFT_DOWN = 0x0002
    [uint32]$LEFT_UP = 0x0004
    [uint32]$RIGHT_DOWN = 0x0008
    [uint32]$RIGHT_UP = 0x0010

    $downFlag = if ($Button -eq 'Right') { $RIGHT_DOWN } else { $LEFT_DOWN }
    $upFlag = if ($Button -eq 'Right') { $RIGHT_UP } else { $LEFT_UP }

    $startDx = 0
    $startDy = 0
    [DeskSpaceOnScreen]::VirtualDesktopPoint($At[0], $At[1], [ref]$startDx, [ref]$startDy)
    $curDx = $startDx
    $curDy = $startDy
    $leftDown = $false
    $rightDown = $false

    try {
        Send-MousePacket -Dx $curDx -Dy $curDy -Flags $MOVE_ABS_VDESK
        Start-Sleep -Milliseconds 15

        if ($null -ne $DragTo) {
            Send-MousePacket -Dx $curDx -Dy $curDy -Flags $downFlag
            if ($Button -eq 'Right') { $rightDown = $true } else { $leftDown = $true }
            Start-Sleep -Milliseconds 20

            for ($step = 1; $step -le $Steps; $step++) {
                $t = [double]$step / [double]$Steps
                $ix = [int][Math]::Round($At[0] + ($DragTo[0] - $At[0]) * $t)
                $iy = [int][Math]::Round($At[1] + ($DragTo[1] - $At[1]) * $t)
                [DeskSpaceOnScreen]::VirtualDesktopPoint($ix, $iy, [ref]$curDx, [ref]$curDy)
                Send-MousePacket -Dx $curDx -Dy $curDy -Flags $MOVE_ABS_VDESK
                Start-Sleep -Milliseconds 15
            }

            Send-MousePacket -Dx $curDx -Dy $curDy -Flags $upFlag
            $leftDown = $false
            $rightDown = $false
        } else {
            for ($click = 1; $click -le $Count; $click++) {
                if ($click -gt 1) {
                    Start-Sleep -Milliseconds 40
                }
                Send-MousePacket -Dx $curDx -Dy $curDy -Flags $downFlag
                if ($Button -eq 'Right') { $rightDown = $true } else { $leftDown = $true }
                Start-Sleep -Milliseconds 15
                Send-MousePacket -Dx $curDx -Dy $curDy -Flags $upFlag
                $leftDown = $false
                $rightDown = $false
            }
        }
        Start-Sleep -Milliseconds 50
    } finally {
        if ($leftDown) {
            try { Send-MousePacket -Dx $curDx -Dy $curDy -Flags $LEFT_UP } catch {}
        }
        if ($rightDown) {
            try { Send-MousePacket -Dx $curDx -Dy $curDy -Flags $RIGHT_UP } catch {}
        }
    }
}

function Get-DeskSpaceTrayRect {
    <#
    .SYNOPSIS
        The screen rectangle of the running DeskSpace's notification-area icon
        via Shell_NotifyIconGetRect, or $null when hidden or unavailable.
    #>
    if (-not $script:Instance) {
        throw 'DeskSpace is not running; call Start-DeskSpace first.'
    }
    # Controller class ("DeskSpaceController", win32/controller.rs) and tray
    # icon id (TRAY_ID = 1, win32/tray.rs).
    $controller = Get-DeskSpaceWindows |
        Where-Object { $_.Class -eq 'DeskSpaceController' } |
        Select-Object -First 1
    if ($null -eq $controller) {
        throw 'DeskSpaceController window was not found for the running instance.'
    }

    $id = New-Object DeskSpaceOnScreen+NOTIFYICONIDENTIFIER
    $id.cbSize = [uint32][System.Runtime.InteropServices.Marshal]::SizeOf([type][DeskSpaceOnScreen+NOTIFYICONIDENTIFIER])
    $id.hWnd = $controller.Handle
    $id.uID = [uint32]1
    $id.guidItem = [Guid]::Empty

    $rect = New-Object DeskSpaceOnScreen+RECT
    $hr = [DeskSpaceOnScreen]::Shell_NotifyIconGetRect([ref]$id, [ref]$rect)
    if ($hr -lt 0) {
        return $null
    }
    [pscustomobject]@{
        Left   = $rect.L
        Top    = $rect.T
        Right  = $rect.R
        Bottom = $rect.B
        Width  = $rect.R - $rect.L
        Height = $rect.B - $rect.T
    }
}

function Send-KeyPacket {
    param([uint16]$Vk, [uint16]$Scan, [uint32]$Flags)
    if ($null -ne $script:KeyPacketHook) {
        & $script:KeyPacketHook $Vk $Scan $Flags
    } else {
        [DeskSpaceOnScreen]::SendKeyPacket($Vk, $Scan, $Flags)
    }
}

function ConvertFrom-KeyToken {
    param([Parameter(Mandatory)][string]$Token)
    $upper = $Token.Trim().ToUpperInvariant()
    if ($upper.Length -eq 1) {
        $ch = $upper[0]
        if (($ch -ge 'A' -and $ch -le 'Z') -or ($ch -ge '0' -and $ch -le '9')) {
            return [pscustomobject]@{ Vk = [uint16][int]$ch; Extended = $false }
        }
        if ($ch -eq '+' -or $ch -eq '=') {
            return [pscustomobject]@{ Vk = [uint16]0xBB; Extended = $false }
        }
        if ($ch -eq '-') {
            return [pscustomobject]@{ Vk = [uint16]0xBD; Extended = $false }
        }
    }
    if ($upper -match '^F(\d{1,2})$') {
        $num = [int]$Matches[1]
        if ($num -ge 1 -and $num -le 24) {
            return [pscustomobject]@{ Vk = [uint16](0x70 + $num - 1); Extended = $false }
        }
    }
    switch ($upper) {
        'SPACE'       { return [pscustomobject]@{ Vk = [uint16]0x20; Extended = $false } }
        'TAB'         { return [pscustomobject]@{ Vk = [uint16]0x09; Extended = $false } }
        'ENTER'       { return [pscustomobject]@{ Vk = [uint16]0x0D; Extended = $false } }
        'RETURN'      { return [pscustomobject]@{ Vk = [uint16]0x0D; Extended = $false } }
        'ESC'         { return [pscustomobject]@{ Vk = [uint16]0x1B; Extended = $false } }
        'ESCAPE'      { return [pscustomobject]@{ Vk = [uint16]0x1B; Extended = $false } }
        'BACKSPACE'   { return [pscustomobject]@{ Vk = [uint16]0x08; Extended = $false } }
        'BACK'        { return [pscustomobject]@{ Vk = [uint16]0x08; Extended = $false } }
        'DELETE'      { return [pscustomobject]@{ Vk = [uint16]0x2E; Extended = $true } }
        'DEL'         { return [pscustomobject]@{ Vk = [uint16]0x2E; Extended = $true } }
        'HOME'        { return [pscustomobject]@{ Vk = [uint16]0x24; Extended = $true } }
        'END'         { return [pscustomobject]@{ Vk = [uint16]0x23; Extended = $true } }
        'PAGEUP'      { return [pscustomobject]@{ Vk = [uint16]0x21; Extended = $true } }
        'PGUP'        { return [pscustomobject]@{ Vk = [uint16]0x21; Extended = $true } }
        'PRIOR'       { return [pscustomobject]@{ Vk = [uint16]0x21; Extended = $true } }
        'PAGEDOWN'    { return [pscustomobject]@{ Vk = [uint16]0x22; Extended = $true } }
        'PGDN'        { return [pscustomobject]@{ Vk = [uint16]0x22; Extended = $true } }
        'NEXT'        { return [pscustomobject]@{ Vk = [uint16]0x22; Extended = $true } }
        'LEFT'        { return [pscustomobject]@{ Vk = [uint16]0x25; Extended = $true } }
        'LEFTARROW'   { return [pscustomobject]@{ Vk = [uint16]0x25; Extended = $true } }
        'UP'          { return [pscustomobject]@{ Vk = [uint16]0x26; Extended = $true } }
        'UPARROW'     { return [pscustomobject]@{ Vk = [uint16]0x26; Extended = $true } }
        'RIGHT'       { return [pscustomobject]@{ Vk = [uint16]0x27; Extended = $true } }
        'RIGHTARROW'  { return [pscustomobject]@{ Vk = [uint16]0x27; Extended = $true } }
        'DOWN'        { return [pscustomobject]@{ Vk = [uint16]0x28; Extended = $true } }
        'DOWNARROW'   { return [pscustomobject]@{ Vk = [uint16]0x28; Extended = $true } }
        'APPS'        { return [pscustomobject]@{ Vk = [uint16]0x5D; Extended = $true } }
        'MENU'        { return [pscustomobject]@{ Vk = [uint16]0x5D; Extended = $true } }
        'PLUS'        { return [pscustomobject]@{ Vk = [uint16]0xBB; Extended = $false } }
        'EQUALS'      { return [pscustomobject]@{ Vk = [uint16]0xBB; Extended = $false } }
        'MINUS'       { return [pscustomobject]@{ Vk = [uint16]0xBD; Extended = $false } }
        'ADD'         { return [pscustomobject]@{ Vk = [uint16]0x6B; Extended = $false } }
        'NUMPADPLUS'  { return [pscustomobject]@{ Vk = [uint16]0x6B; Extended = $false } }
        'SUBTRACT'    { return [pscustomobject]@{ Vk = [uint16]0x6D; Extended = $false } }
        'NUMPADMINUS' { return [pscustomobject]@{ Vk = [uint16]0x6D; Extended = $false } }
        'NUMPAD0'     { return [pscustomobject]@{ Vk = [uint16]0x60; Extended = $false } }
    }
    throw "Unknown key in chord: '$Token'"
}

function ConvertFrom-KeyChord {
    param([Parameter(Mandatory)][string]$Chord)
    $trimmed = $Chord.Trim()
    if ([string]::IsNullOrEmpty($trimmed)) {
        throw 'Key chord must not be empty.'
    }
    # Handle '+' as the main key in "+" or "Ctrl++".
    $normalized = if ($trimmed -eq '+') {
        'PLUS'
    } elseif ($trimmed.EndsWith('++')) {
        $trimmed.Substring(0, $trimmed.Length - 1) + 'PLUS'
    } else {
        $trimmed
    }

    $modifiers = [System.Collections.Generic.List[object]]::new()
    $seenMods = [System.Collections.Generic.HashSet[uint16]]::new()
    $mainKey = $null

    foreach ($rawPart in ($normalized -split '\+')) {
        $part = $rawPart.Trim()
        if ([string]::IsNullOrEmpty($part)) { continue }
        $upper = $part.ToUpperInvariant()
        $modEntry = switch ($upper) {
            { $_ -in @('CTRL', 'CONTROL') }    { [pscustomobject]@{ Vk = [uint16]0x11; Extended = $false }; break }
            'ALT'                              { [pscustomobject]@{ Vk = [uint16]0x12; Extended = $false }; break }
            'SHIFT'                            { [pscustomobject]@{ Vk = [uint16]0x10; Extended = $false }; break }
            { $_ -in @('WIN', 'SUPER', 'META') } { [pscustomobject]@{ Vk = [uint16]0x5B; Extended = $true }; break }
            default                            { $null }
        }
        if ($null -ne $modEntry) {
            if ($seenMods.Add($modEntry.Vk)) {
                $modifiers.Add($modEntry)
            }
        } else {
            if ($null -ne $mainKey) {
                throw "Chord '$Chord' names more than one non-modifier key."
            }
            $mainKey = ConvertFrom-KeyToken -Token $part
        }
    }

    if ($null -eq $mainKey) {
        throw "Chord '$Chord' has no non-modifier key."
    }
    [pscustomobject]@{
        Modifiers = $modifiers.ToArray()
        Key       = $mainKey
    }
}

function Send-DeskSpaceKey {
    <#
    .SYNOPSIS
        Focuses the desktop shell (Progman/WorkerW), sends a key chord or typed
        text via SendInput (KEYBDINPUT), and waits for DeskSpace to process it.
    #>
    [CmdletBinding(DefaultParameterSetName = 'Chord')]
    param(
        [Parameter(Mandatory, ParameterSetName = 'Chord', Position = 0)]
        [string]$Chord,

        [Parameter(Mandatory, ParameterSetName = 'Text')]
        [AllowEmptyString()]
        [string]$Text
    )

    [uint32]$KEYEVENTF_EXTENDEDKEY = 0x0001
    [uint32]$KEYEVENTF_KEYUP = 0x0002
    [uint32]$KEYEVENTF_UNICODE = 0x0004

    # Validate chord upfront before touching focus or input state.
    $parsedChord = if ($PSCmdlet.ParameterSetName -eq 'Chord') {
        ConvertFrom-KeyChord -Chord $Chord
    } else {
        $null
    }

    $focused = if ($null -ne $script:FocusDesktopHook) {
        & $script:FocusDesktopHook
    } else {
        [DeskSpaceOnScreen]::FocusDesktopShell()
    }
    if (-not $focused) {
        throw 'Could not bring the desktop shell (Progman/WorkerW) to the foreground.'
    }

    $held = [System.Collections.Generic.List[object]]::new()
    try {
        if ($null -ne $parsedChord) {
            foreach ($mod in $parsedChord.Modifiers) {
                $downFlags = if ($mod.Extended) { $KEYEVENTF_EXTENDEDKEY } else { [uint32]0 }
                Send-KeyPacket -Vk $mod.Vk -Scan 0 -Flags $downFlags
                $held.Add($mod)
            }
            $keyFlags = if ($parsedChord.Key.Extended) { $KEYEVENTF_EXTENDEDKEY } else { [uint32]0 }
            Send-KeyPacket -Vk $parsedChord.Key.Vk -Scan 0 -Flags $keyFlags
            Send-KeyPacket -Vk $parsedChord.Key.Vk -Scan 0 -Flags ($keyFlags -bor $KEYEVENTF_KEYUP)

            for ($i = $held.Count - 1; $i -ge 0; $i--) {
                $mod = $held[$i]
                $upFlags = if ($mod.Extended) { $KEYEVENTF_EXTENDEDKEY -bor $KEYEVENTF_KEYUP } else { $KEYEVENTF_KEYUP }
                Send-KeyPacket -Vk $mod.Vk -Scan 0 -Flags $upFlags
                $held.RemoveAt($i)
            }
        } else {
            foreach ($ch in $Text.ToCharArray()) {
                $scan = [DeskSpaceOnScreen]::VkKeyScanW($ch)
                if ($scan -ne -1) {
                    $vk = [uint16]($scan -band 0xFF)
                    $shiftState = ($scan -shr 8) -band 0xFF
                    $charMods = [System.Collections.Generic.List[object]]::new()
                    if (($shiftState -band 2) -ne 0) { $charMods.Add([pscustomobject]@{ Vk = [uint16]0x11; Extended = $false }) }
                    if (($shiftState -band 4) -ne 0) { $charMods.Add([pscustomobject]@{ Vk = [uint16]0x12; Extended = $false }) }
                    if (($shiftState -band 1) -ne 0) { $charMods.Add([pscustomobject]@{ Vk = [uint16]0x10; Extended = $false }) }
                    foreach ($mod in $charMods) {
                        Send-KeyPacket -Vk $mod.Vk -Scan 0 -Flags 0
                        $held.Add($mod)
                    }
                    Send-KeyPacket -Vk $vk -Scan 0 -Flags 0
                    Send-KeyPacket -Vk $vk -Scan 0 -Flags $KEYEVENTF_KEYUP
                    for ($i = $held.Count - 1; $i -ge 0; $i--) {
                        $mod = $held[$i]
                        Send-KeyPacket -Vk $mod.Vk -Scan 0 -Flags $KEYEVENTF_KEYUP
                        $held.RemoveAt($i)
                    }
                } else {
                    $code = [uint16][int]$ch
                    Send-KeyPacket -Vk 0 -Scan $code -Flags $KEYEVENTF_UNICODE
                    Send-KeyPacket -Vk 0 -Scan $code -Flags ($KEYEVENTF_UNICODE -bor $KEYEVENTF_KEYUP)
                }
            }
        }
    } finally {
        for ($i = $held.Count - 1; $i -ge 0; $i--) {
            $mod = $held[$i]
            $upFlags = if ($mod.Extended) { $KEYEVENTF_EXTENDEDKEY -bor $KEYEVENTF_KEYUP } else { $KEYEVENTF_KEYUP }
            try { Send-KeyPacket -Vk $mod.Vk -Scan 0 -Flags $upFlags } catch {}
        }
    }

    if ($script:Instance -and $null -eq $script:KeyPacketHook) {
        Start-Sleep -Milliseconds 80
        $controller = Get-DeskSpaceWindows |
            Where-Object { $_.Class -eq 'DeskSpaceController' } |
            Select-Object -First 1
        if ($null -ne $controller) {
            [DeskSpaceOnScreen]::WaitWindowProcessed($controller.Handle, 2000)
        }
    }
}

function ConvertFrom-DropEffect {
    param([uint32]$Mask)
    switch ($Mask) {
        0 { 'None' }
        1 { 'Move' }
        2 { 'Copy' }
        4 { 'Link' }
        default { "0x{0:X}" -f $Mask }
    }
}

function Invoke-DeskSpaceDrop {
    <#
    .SYNOPSIS
        Drives an OLE SHDoDragDrop of files (CF_HDROP) or a virtual shell item
        (FileGroupDescriptorW) onto screen coordinates (x, y).
    #>
    [CmdletBinding(DefaultParameterSetName = 'Files')]
    param(
        [Parameter(Mandatory, ParameterSetName = 'Files')]
        [string[]]$Path,

        [Parameter(Mandatory, ParameterSetName = 'ShellItem')]
        [string]$ShellItemName,

        [Parameter(ParameterSetName = 'ShellItem')]
        [byte[]]$ShellItemBytes = $null,

        [Parameter(Mandatory)]
        [int[]]$At,

        [ValidateSet('All', 'Move', 'Copy', 'Link')]
        [string]$Effect = 'All',

        [switch]$Shift,
        [switch]$Alt
    )

    if ($At.Count -ne 2) {
        throw "Invoke-DeskSpaceDrop -At expects two coordinates (x, y), got $($At.Count)."
    }

    [uint32]$DROPEFFECT_MOVE = 1
    [uint32]$DROPEFFECT_COPY = 2
    [uint32]$DROPEFFECT_LINK = 4
    [uint32]$allowed = switch ($Effect) {
        'All'  { $DROPEFFECT_MOVE -bor $DROPEFFECT_COPY -bor $DROPEFFECT_LINK }
        'Move' { $DROPEFFECT_MOVE }
        'Copy' { $DROPEFFECT_COPY }
        'Link' { $DROPEFFECT_LINK }
    }

    $dataObject = if ($PSCmdlet.ParameterSetName -eq 'Files') {
        $resolved = [System.Collections.Generic.List[string]]::new()
        foreach ($item in $Path) {
            if ([string]::IsNullOrWhiteSpace($item)) {
                throw 'Invoke-DeskSpaceDrop -Path received an empty path.'
            }
            $full = [System.IO.Path]::GetFullPath($item)
            if (-not (Test-Path -LiteralPath $full)) {
                throw "Invoke-DeskSpaceDrop -Path target does not exist: $full"
            }
            $resolved.Add([DeskSpaceOnScreen]::LongPath($full))
        }
        [DeskSpaceOnScreen+ScriptDataObject]::ForPaths($resolved.ToArray())
    } else {
        if ([string]::IsNullOrWhiteSpace($ShellItemName)) {
            throw 'Invoke-DeskSpaceDrop -ShellItemName must not be empty.'
        }
        [DeskSpaceOnScreen+ScriptDataObject]::ForShellItem($ShellItemName, $ShellItemBytes)
    }

    [uint16]$VK_SHIFT = 0x10
    [uint16]$VK_MENU = 0x12
    [uint32]$KEYEVENTF_KEYUP = 0x0002
    $heldMods = [System.Collections.Generic.List[uint16]]::new()
    try {
        if ($Shift) {
            Send-KeyPacket -Vk $VK_SHIFT -Scan 0 -Flags 0
            $heldMods.Add($VK_SHIFT)
        }
        if ($Alt) {
            Send-KeyPacket -Vk $VK_MENU -Scan 0 -Flags 0
            $heldMods.Add($VK_MENU)
        }
        if ($heldMods.Count -gt 0) {
            Start-Sleep -Milliseconds 15
        }

        if ($null -ne $script:DropHook) {
            $raw = & $script:DropHook $At[0] $At[1] $dataObject $allowed
        } else {
            $raw = [DeskSpaceOnScreen]::RunOleDrop($At[0], $At[1], $dataObject, $allowed)
        }
    } finally {
        for ($i = $heldMods.Count - 1; $i -ge 0; $i--) {
            try { Send-KeyPacket -Vk $heldMods[$i] -Scan 0 -Flags $KEYEVENTF_KEYUP } catch {}
        }
    }

    if ($script:Instance -and $null -eq $script:DropHook) {
        Start-Sleep -Milliseconds 80
        $controller = Get-DeskSpaceWindows |
            Where-Object { $_.Class -eq 'DeskSpaceController' } |
            Select-Object -First 1
        if ($null -ne $controller) {
            [DeskSpaceOnScreen]::WaitWindowProcessed($controller.Handle, 2000)
        }
    }

    [pscustomobject]@{
        HResult    = [int]$raw.HResult
        EffectMask = [uint32]$raw.Effect
        Effect     = ConvertFrom-DropEffect -Mask ([uint32]$raw.Effect)
        DataObject = $dataObject
    }
}

Export-ModuleMember -Function Assert-Check, Clear-FixtureRecycleBin, Complete-Checks, Get-CaptureState,
    Get-DeskSpaceTrayRect, Get-DeskSpaceWindows, Get-Pixel, Get-RecycleBinItem, Get-ScreenPixels,
    Hold-FixtureOpen, Invoke-DeskSpaceClick, Invoke-DeskSpaceDrop, New-DeskSpaceFixture, Send-DeskSpaceKey,
    Set-FixtureReadOnly, Show-Backdrop, Start-DeskSpace, Stop-Backdrop, Stop-DeskSpace
