# Compiles GPUI's shaders with Windows' own d3dcompiler_47.dll, as fxc /O3 does (README.md).
param([Parameter(Mandatory)][string]$Source, [string]$Out = $PSScriptRoot)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class Fx {
  [ComImport, Guid("8BA5FB08-5195-40e2-AC58-0D989C3A0102"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  public interface IBlob { [PreserveSig] IntPtr GetBufferPointer(); [PreserveSig] IntPtr GetBufferSize(); }
  [DllImport("d3dcompiler_47.dll")]
  static extern int D3DCompile(byte[] data, IntPtr size, [MarshalAs(UnmanagedType.LPStr)] string name, IntPtr defines, IntPtr include,
    [MarshalAs(UnmanagedType.LPStr)] string entry, [MarshalAs(UnmanagedType.LPStr)] string target, uint f1, uint f2, out IBlob code, out IBlob errors);
  static byte[] Bytes(IBlob b) { if (b == null) return new byte[0]; var r = new byte[(int)b.GetBufferSize()]; Marshal.Copy(b.GetBufferPointer(), r, 0, r.Length); return r; }
  public static byte[] Compile(byte[] src, string entry, string target, out string log) {
    IBlob code, err; int hr = D3DCompile(src, (IntPtr)src.Length, "shaders.hlsl", IntPtr.Zero, IntPtr.Zero, entry, target, 1u << 15, 0, out code, out err);
    log = "hr=0x" + hr.ToString("X8") + " " + Encoding.ASCII.GetString(Bytes(err)); return hr < 0 ? null : Bytes(code); }
}
'@
$bytes = [IO.File]::ReadAllBytes((Resolve-Path $Source))
foreach ($m in 'quad','opaque_quad','shadow','path_tile','underline','monochrome_sprite','subpixel_sprite','polychrome_sprite') {
  foreach ($s in @(@('vertex','vs'), @('fragment','ps'))) {
    $msg = ''
    $code = [Fx]::Compile($bytes, "$($m)_$($s[0])", "$($s[1])_4_1", [ref]$msg)
    if (-not $code) { throw "$m $($s[1]): $msg" }
    [IO.File]::WriteAllBytes((Join-Path $Out "$($m)_$($s[1]).cso"), $code)
    "$m $($s[1]): $($code.Length) bytes $msg"
  }
}
