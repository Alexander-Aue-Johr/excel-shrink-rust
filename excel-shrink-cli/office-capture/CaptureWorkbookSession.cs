using System;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Xml;

/// <summary>
/// Switch read-only workbooks in one window-verified Excel application.
/// The caller owns process termination and transfers one COM application reference.
/// A failed operation faults the session, requiring its owner to discard the process.
/// </summary>
public sealed partial class CaptureWorkbookSession : IDisposable
{
    // Excel's automation object model uses LCID 1033 independently of display language.
    static readonly CultureInfo AutomationCulture = CultureInfo.GetCultureInfo(1033);
    readonly Process process;
    readonly long processBirthTicks;
    readonly string seedPath;
    object application;
    object currentWorkbook;
    bool faulted;
    int defaultMaxIterations;
    double defaultMaxChange;

    public CaptureWorkbookSession(object ownedApplication, Process ownedProcess, string seed)
    {
        if (ownedApplication == null) throw new ArgumentNullException("ownedApplication");
        if (ownedProcess == null) throw new ArgumentNullException("ownedProcess");
        application = ownedApplication;
        process = ownedProcess;
        processBirthTicks = process.StartTime.ToUniversalTime().Ticks;
        seedPath = Path.GetFullPath(seed);
    }

    public void Initialize()
    {
        try
        {
            VerifyProcess();
            VerifySeedOnly();
            Set(application, "Visible", true);
            Set(application, "DisplayAlerts", false);
            Set(application, "AutomationSecurity", 3);
            Set(application, "EnableEvents", false);
            Set(application, "Calculation", -4135);
            Set(application, "CalculateBeforeSave", false);
            defaultMaxIterations = Convert.ToInt32(Get(application, "MaxIterations"));
            defaultMaxChange = Convert.ToDouble(Get(application, "MaxChange"), AutomationCulture);
            object recovery = Get(application, "AutoRecover");
            try { Set(recovery, "Enabled", false); }
            finally { Release(recovery); }
        }
        catch { faulted = true; throw; }
    }

    /// <summary>Disable link updates and require the exact staged file to open read-only.</summary>
    public void OpenReadOnly(string path)
    {
        Open(path, true);
    }

    /// <summary>Open a caller-staged working copy for explicit save operations.</summary>
    public void OpenWorkingCopy(string path)
    {
        Open(path, false);
    }

    void Open(string path, bool readOnly)
    {
        EnsureUsable();
        if (currentWorkbook != null) throw new InvalidOperationException("Close the current workbook before opening another.");
        string expectedPath = Path.GetFullPath(path);
        if (String.Equals(expectedPath, seedPath, StringComparison.OrdinalIgnoreCase))
            throw new ArgumentException("The seed cannot be a comparison workbook.", "path");
        try
        {
            VerifyProcess();
            VerifySeedOnly();
            var iteration = ReadStoredIterationSettings(expectedPath, defaultMaxIterations, defaultMaxChange);
            ApplyIterationSettings(iteration);
            object workbooks = Get(application, "Workbooks");
            try
            {
                currentWorkbook = Invoke(workbooks, "Open", new object[] {
                    expectedPath, 0, readOnly, Type.Missing, "", "", true
                });
                VerifyProcess();
                if (!SamePath(Get(currentWorkbook, "FullName"), expectedPath) ||
                    Convert.ToBoolean(Get(currentWorkbook, "ReadOnly")) != readOnly ||
                    Convert.ToInt32(Get(workbooks, "Count")) != 2)
                    throw new InvalidOperationException("Opened workbook identity or read-only state differs from the request.");
                VerifyIterationSettings(iteration);
            }
            finally { Release(workbooks); }
        }
        catch { faulted = true; throw; }
    }

    sealed class IterationSettings
    {
        public bool Enabled;
        public int MaximumIterations;
        public double MaximumChange;
    }

    static IterationSettings ReadStoredIterationSettings(string path, int defaultIterations, double defaultChange)
    {
        if (defaultIterations <= 0)
            throw new InvalidOperationException("Initialize the workbook session before opening a comparison.");
        var result = new IterationSettings {
            Enabled = false, MaximumIterations = defaultIterations, MaximumChange = defaultChange
        };
        using (var package = ZipFile.OpenRead(path))
        {
            ZipArchiveEntry workbook = null;
            foreach (var entry in package.Entries)
                if (String.Equals(entry.FullName, "xl/workbook.xml", StringComparison.OrdinalIgnoreCase))
                {
                    if (workbook != null) throw new InvalidDataException("Ambiguous workbook metadata.");
                    workbook = entry;
                }
            if (workbook == null || workbook.Length > 8 * 1024 * 1024)
                throw new InvalidDataException("Workbook calculation metadata is missing or oversized.");
            var settings = new XmlReaderSettings {
                DtdProcessing = DtdProcessing.Prohibit, XmlResolver = null,
                MaxCharactersInDocument = 8 * 1024 * 1024
            };
            var document = new XmlDocument { XmlResolver = null };
            using (var stream = workbook.Open())
            using (var reader = XmlReader.Create(stream, settings)) document.Load(reader);
            var root = document.DocumentElement;
            if (root == null || root.LocalName != "workbook" ||
                (root.NamespaceURI != "http://schemas.openxmlformats.org/spreadsheetml/2006/main" &&
                 root.NamespaceURI != "http://purl.oclc.org/ooxml/spreadsheetml/main"))
                throw new InvalidDataException("Unsupported workbook calculation namespace.");
            XmlElement calculation = null;
            foreach (XmlNode node in root.ChildNodes)
                if (node.LocalName == "calcPr" && node.NamespaceURI == root.NamespaceURI)
                {
                    if (calculation != null) throw new InvalidDataException("Duplicate calculation properties.");
                    calculation = (XmlElement)node;
                }
            if (calculation != null)
            {
                if (calculation.HasAttribute("iterate"))
                    result.Enabled = XmlConvert.ToBoolean(calculation.GetAttribute("iterate"));
                if (calculation.HasAttribute("iterateCount"))
                    result.MaximumIterations = XmlConvert.ToInt32(calculation.GetAttribute("iterateCount"));
                if (calculation.HasAttribute("iterateDelta"))
                    result.MaximumChange = XmlConvert.ToDouble(calculation.GetAttribute("iterateDelta"));
            }
        }
        if (result.MaximumIterations <= 0 || Double.IsNaN(result.MaximumChange) ||
            Double.IsInfinity(result.MaximumChange) || result.MaximumChange < 0)
            throw new InvalidDataException("Invalid workbook iteration limits.");
        return result;
    }

    void ApplyIterationSettings(IterationSettings settings)
    {
        // These are application-wide: the seed and previous workbook must not
        // determine how this comparison's circular references are calculated.
        Set(application, "MaxIterations", settings.MaximumIterations);
        Set(application, "MaxChange", settings.MaximumChange);
        Set(application, "Iteration", settings.Enabled);
        VerifyIterationSettings(settings);
    }

    void VerifyIterationSettings(IterationSettings settings)
    {
        if (Convert.ToBoolean(Get(application, "Iteration")) != settings.Enabled ||
            Convert.ToInt32(Get(application, "MaxIterations")) != settings.MaximumIterations ||
            Convert.ToDouble(Get(application, "MaxChange"), AutomationCulture) != settings.MaximumChange)
            throw new InvalidOperationException("Excel iteration settings differ from the requested workbook context.");
    }

    public void CloseCurrent()
    {
        EnsureUsable();
        try
        {
            VerifyProcess();
            if (currentWorkbook != null)
            {
                Invoke(currentWorkbook, "Close", new object[] { false });
                Release(currentWorkbook);
                currentWorkbook = null;
            }
            VerifySeedOnly();
        }
        catch { faulted = true; throw; }
    }

    /// <summary>Rebuild the current comparison and empty seed, requiring Excel's completed state.</summary>
    public void Rebuild()
    {
        RequireCurrentWorkbook();
        try
        {
            VerifyProcess();
            Invoke(application, "CalculateFullRebuild", new object[0]);
            VerifyProcess();
            if (Convert.ToInt32(Get(application, "CalculationState")) != 0)
                throw new InvalidOperationException("Excel did not complete the full rebuild.");
        }
        catch { faulted = true; throw; }
    }

    /// <summary>Serialize an XLSX snapshot without changing the open workbook or replacing an existing file.</summary>
    public void SaveCopy(string output)
    {
        RequireCurrentWorkbook();
        string destination = Path.GetFullPath(output);
        if (!String.Equals(Path.GetExtension(destination), ".xlsx", StringComparison.OrdinalIgnoreCase))
            throw new ArgumentException("Workbook snapshots require an .xlsx destination.", "output");
        if (File.Exists(destination)) throw new IOException("Workbook snapshot destination already exists.");
        string pending = Path.Combine(Path.GetDirectoryName(destination), ".snapshot-" + Guid.NewGuid().ToString("N") + ".xlsx");
        try
        {
            VerifyProcess();
            if (Convert.ToInt32(Get(currentWorkbook, "FileFormat")) != 51)
                throw new InvalidOperationException("Snapshot source must be an XLSX workbook.");
            string before = Convert.ToString(Get(currentWorkbook, "FullName"));
            Invoke(currentWorkbook, "SaveCopyAs", new object[] { pending });
            VerifyProcess();
            if (!SamePath(Get(currentWorkbook, "FullName"), before) || new FileInfo(pending).Length == 0)
                throw new InvalidOperationException("Workbook snapshot changed identity or produced an empty file.");
            // Move publishes only a completed snapshot and refuses a concurrent destination.
            File.Move(pending, destination);
        }
        catch { faulted = true; throw; }
        finally
        {
            if (File.Exists(pending))
            {
                try { File.Delete(pending); }
                catch (IOException error) { Console.Error.WriteLine("Snapshot cleanup failed: " + error.Message); }
                catch (UnauthorizedAccessException error) { Console.Error.WriteLine("Snapshot cleanup failed: " + error.Message); }
            }
        }
    }

    /// <summary>Save the live XLSX under a new name and verify Excel adopted that identity.</summary>
    public void SaveAs(string output)
    {
        RequireCurrentWorkbook();
        string destination = Path.GetFullPath(output);
        if (!String.Equals(Path.GetExtension(destination), ".xlsx", StringComparison.OrdinalIgnoreCase))
            throw new ArgumentException("Save As requires an .xlsx destination.", "output");
        if (File.Exists(destination)) throw new IOException("Save As destination already exists.");
        try
        {
            VerifyProcess();
            if (Convert.ToInt32(Get(currentWorkbook, "FileFormat")) != 51)
                throw new InvalidOperationException("Save As source must be an XLSX workbook.");
            // xlExclusive avoids converting the comparison into a shared workbook.
            Invoke(currentWorkbook, "SaveAs", new object[] {
                destination, 51, "", "", false, false, 3
            });
            VerifyProcess();
            if (!SamePath(Get(currentWorkbook, "FullName"), destination) ||
                new FileInfo(destination).Length == 0)
                throw new InvalidOperationException("Save As did not establish the requested workbook identity.");
        }
        catch { faulted = true; throw; }
    }

    void RequireCurrentWorkbook()
    {
        EnsureUsable();
        if (currentWorkbook == null) throw new InvalidOperationException("No comparison workbook is open.");
    }

    void EnsureUsable()
    {
        if (application == null) throw new ObjectDisposedException("CaptureWorkbookSession");
        if (faulted) throw new InvalidOperationException("The workbook session failed and its process must be discarded.");
    }

    void VerifyProcess()
    {
        EnsureUsable();
        uint owner;
        GetWindowThreadProcessId(new IntPtr(Convert.ToInt64(Get(application, "Hwnd"))), out owner);
        if (process.HasExited || owner != (uint)process.Id ||
            process.StartTime.ToUniversalTime().Ticks != processBirthTicks)
            throw new InvalidOperationException("Excel application no longer belongs to the owned process.");
    }

    void VerifySeedOnly()
    {
        object workbooks = Get(application, "Workbooks");
        object seed = null;
        try
        {
            if (Convert.ToInt32(Get(workbooks, "Count")) != 1)
                throw new InvalidOperationException("Expected only the worker seed workbook.");
            seed = workbooks.GetType().InvokeMember("Item", BindingFlags.GetProperty, null,
                workbooks, new object[] { 1 }, AutomationCulture);
            if (!SamePath(Get(seed, "FullName"), seedPath))
                throw new InvalidOperationException("The remaining workbook is not the worker seed.");
        }
        finally { Release(seed); Release(workbooks); }
    }

    static bool SamePath(object value, string path)
    {
        return String.Equals(Path.GetFullPath(Convert.ToString(value)), path, StringComparison.OrdinalIgnoreCase);
    }

    static object Get(object target, string name)
    {
        return target.GetType().InvokeMember(name, BindingFlags.GetProperty, null, target, null, AutomationCulture);
    }

    static void Set(object target, string name, object value)
    {
        target.GetType().InvokeMember(name, BindingFlags.SetProperty, null, target, new object[] { value }, AutomationCulture);
    }

    static object Invoke(object target, string name, object[] arguments)
    {
        return target.GetType().InvokeMember(name, BindingFlags.InvokeMethod | BindingFlags.OptionalParamBinding,
            null, target, arguments, AutomationCulture);
    }

    static void Release(object value)
    {
        if (value != null && Marshal.IsComObject(value)) Marshal.ReleaseComObject(value);
    }

    /// <summary>Release COM references. The caller retains responsibility for the owned process.</summary>
    public void Dispose()
    {
        Release(currentWorkbook);
        currentWorkbook = null;
        Release(application);
        application = null;
    }

    [DllImport("user32.dll")]
    static extern uint GetWindowThreadProcessId(IntPtr window, out uint processId);
}
