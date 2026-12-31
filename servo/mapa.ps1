#Requires -Version 7
# Onde está a memória de cada processo do motor: por tipo de região, só o que está na RAM e é só dele. Uso: mapa.ps1 <pids>
param([int[]]$Pids)
Add-Type @'
using System; using System.Collections.Generic; using System.Linq; using System.Runtime.InteropServices; using System.Text;
public static class Mapa {
  [StructLayout(LayoutKind.Sequential)] struct M { public ulong Base, Alloc; public uint Prot0; public ushort Part, P1; public ulong Size; public uint State, Prot, Type, P2; }
  [StructLayout(LayoutKind.Sequential)] struct W { public ulong Addr, Attr; }
  [DllImport("kernel32")] static extern IntPtr OpenProcess(uint a, bool b, int id);
  [DllImport("kernel32")] static extern UIntPtr VirtualQueryEx(IntPtr p, ulong a, out M m, UIntPtr n);
  [DllImport("kernel32", EntryPoint="K32QueryWorkingSetEx")] static extern bool QWS(IntPtr p, [In, Out] W[] w, int n);
  [DllImport("kernel32", EntryPoint="K32GetMappedFileNameW", CharSet=CharSet.Unicode)] static extern uint Nome(IntPtr p, ulong a, StringBuilder s, uint n);
  public static string De(int id) {
    var p = OpenProcess(0x410, false, id); if (p == IntPtr.Zero) return "sem acesso " + Marshal.GetLastWin32Error();
    var d = new Dictionary<string, long[]>(); ulong a = 0; M m;
    while (VirtualQueryEx(p, a, out m, (UIntPtr)Marshal.SizeOf<M>()) != UIntPtr.Zero) {
      if (m.State == 0x1000) {
        string k; var s = new StringBuilder(600);
        if (m.Type == 0x20000) k = "privada " + m.Alloc.ToString("x"); else { Nome(p, m.Base, s, 600); k = (m.Type == 0x1000000 ? "imagem " : "mapa ") + (s.Length > 0 ? System.IO.Path.GetFileName(s.ToString()) : m.Alloc.ToString("x")); }
        if (!d.ContainsKey(k)) d[k] = new long[4];
        d[k][0] += (long)m.Size;
        ulong n = m.Size / 4096;
        for (ulong i = 0; i < n; i += 65536) {
          var w = new W[Math.Min(65536, n - i)]; for (int j = 0; j < w.Length; j++) w[j].Addr = m.Base + (i + (ulong)j) * 4096;
          if (QWS(p, w, w.Length * 16)) foreach (var x in w) if ((x.Attr & 1) != 0) { d[k][1] += 4096; if ((x.Attr & 0x8000) == 0) d[k][2] += 4096; }
        }
      }
      a = m.Base + m.Size;
    }
    var r = new StringBuilder(); double MB = 1048576.0;
    r.AppendLine($"total confirmado {d.Values.Sum(x => x[0]) / MB:0.0}, na RAM {d.Values.Sum(x => x[1]) / MB:0.0}, só dele {d.Values.Sum(x => x[2]) / MB:0.0}");
    foreach (var g in d.GroupBy(x => x.Key.Split(' ')[0])) r.AppendLine($"  {g.Key}: {g.Count()} blocos, confirmado {g.Sum(x => x.Value[0]) / MB:0.0}, só dele {g.Sum(x => x.Value[2]) / MB:0.0}");
    foreach (var x in d.OrderByDescending(x => x.Value[2]).Take(45)) r.AppendLine($"    {x.Value[2] / MB,7:0.0} de {x.Value[0] / MB,7:0.0}  {x.Key}");
    return r.ToString();
  }
}
'@
foreach ($i in $Pids) { "MAPA $i $((Get-CimInstance Win32_Process -Filter "ProcessId=$i").CommandLine)"; [Mapa]::De($i) }
