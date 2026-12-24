using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using System.Threading;

/// <summary>Native chart operations use the worker's retained workbook reference.</summary>
public sealed partial class CaptureWorkbookSession
{
    static object Item(object collection, object key)
    {
        return collection.GetType().InvokeMember("Item", BindingFlags.GetProperty | BindingFlags.InvokeMethod,
            null, collection, new object[] { key }, AutomationCulture);
    }

    public object ChartSheets()
    {
        RequireCurrentWorkbook();
        object charts = null;
        try
        {
            VerifyProcess();
            charts = Get(currentWorkbook, "Charts");
            var result = new List<object>();
            int count = Convert.ToInt32(Get(charts, "Count"));
            for (int index = 1; index <= count; index++)
            {
                object chart = Item(charts, index);
                try
                {
                    string name = Convert.ToString(Get(chart, "Name"));
                    result.Add(new { sheet = name, name = name, kind = "chart_sheet" });
                }
                finally { Release(chart); }
            }
            return result;
        }
        catch { faulted = true; throw; }
        finally { Release(charts); }
    }

    /// <summary>Export the requested native chart from the retained owned workbook.</summary>
    public object ExportChart(string sheetName, string chartName, bool chartSheet, int? chartIndex, string output)
    {
        RequireCurrentWorkbook();
        string destination = Path.GetFullPath(output);
        if (File.Exists(destination)) throw new IOException("Chart output already exists.");
        if (chartSheet) return ExportChartSheet(chartName, destination);
        return ExportEmbeddedChart(sheetName, chartName, chartIndex, destination);
    }

    // Chart-sheet activation on an isolated desktop can trigger an expensive
    // redraw, including when restoring the previous active sheet after export.
    // Export the native chart reference without modifying any view properties.
    // Geometry describes the native ChartArea, not a normalized window size.
    object ExportChartSheet(string chartName, string destination)
    {
        object charts = null, chart = null, page = null, area = null;
        try
        {
            VerifyProcess();
            charts = Get(currentWorkbook, "Charts");
            chart = Item(charts, chartName);
            object visibility = Get(chart, "Visible");
            page = Get(chart, "PageSetup");
            object chartSize = Get(page, "ChartSize");
            ExportChartImage(chart, destination);
            area = Get(chart, "ChartArea");
            var geometry = new Dictionary<string, object>();
            geometry["width"] = Get(area, "Width");
            geometry["height"] = Get(area, "Height");
            geometry["visibility"] = visibility;
            geometry["page_chart_size"] = chartSize;
            geometry["export_method"] = "native-unactivated-chart-sheet-v1";
            VerifyProcess();
            return new { path = destination, geometry = geometry };
        }
        catch (Exception error)
        {
            faulted = true;
            throw new InvalidOperationException("Native unactivated chart-sheet export failed: " + error.GetBaseException().Message);
        }
        finally
        {
            Release(area); Release(page); Release(chart); Release(charts);
        }
    }

    object ExportEmbeddedChart(string sheetName, string chartName, int? chartIndex, string destination)
    {
        object sheets = null, sheet = null, objects = null, chartObject = null, chart = null;
        object active = null, visibility = null;
        string phase = "workbook identity";
        try
        {
            VerifyProcess();
            active = Get(currentWorkbook, "ActiveSheet");
            phase = "sheet selection";
            sheets = Get(currentWorkbook, "Worksheets");
            sheet = Item(sheets, sheetName);
            visibility = Get(sheet, "Visible");
            phase = "embedded chart collection";
            objects = sheet.GetType().InvokeMember("ChartObjects",
                BindingFlags.GetProperty | BindingFlags.InvokeMethod | BindingFlags.OptionalParamBinding,
                null, sheet, new object[] { Type.Missing }, AutomationCulture);
            phase = "embedded chart selection";
            if (chartIndex.HasValue)
            {
                if (chartIndex.Value < 0 || chartIndex.Value >= Convert.ToInt32(Get(objects, "Count")))
                    throw new ArgumentException("Invalid chart collection index.");
                chartObject = Item(objects, chartIndex.Value + 1);
                if (Convert.ToString(Get(chartObject, "Name")) != chartName)
                    throw new InvalidOperationException("Chart collection order changed since enumeration.");
            }
            else { chartObject = Item(objects, chartName); }
            phase = "embedded chart geometry";
            var geometry = new Dictionary<string, object>();
            foreach (string property in new[] { "Top", "Left", "Width", "Height" })
                geometry[property.ToLowerInvariant()] = Get(chartObject, property);
            geometry["export_method"] = "native-existing-process";
            if (Convert.ToDouble(geometry["width"]) == 0 || Convert.ToDouble(geometry["height"]) == 0)
                return new { non_rendering = true, reason = "zero-area-chart", geometry = geometry };
            phase = "embedded chart reference";
            chart = Get(chartObject, "Chart");
            phase = "sheet activation";
            Set(sheet, "Visible", -1);
            Invoke(sheet, "Activate", new object[0]);
            phase = "embedded chart activation";
            Invoke(chartObject, "Activate", new object[0]);
            phase = "image export";
            ExportChartImage(chart, destination);
            VerifyProcess();
            return new { path = destination, geometry = geometry };
        }
        catch (Exception error)
        {
            faulted = true;
            throw new InvalidOperationException("Native chart " + phase + " failed: " + error.GetBaseException().Message);
        }
        finally
        {
            try
            {
                if (active != null) Invoke(active, "Activate", new object[0]);
                if (visibility != null) Set(sheet, "Visible", visibility);
            }
            catch { faulted = true; throw; }
            finally
            {
                Release(chart); Release(chartObject); Release(objects); Release(sheet); Release(sheets); Release(active);
            }
        }
    }

    static void ExportChartImage(object chart, string destination)
    {
        Invoke(chart, "Refresh", new object[0]);
        for (int attempt = 0; attempt < 10; attempt++)
        {
            Thread.Sleep(200);
            bool exported = Convert.ToBoolean(Invoke(chart, "Export", new object[] { destination, "PNG", false }));
            if (exported && CapturePng.IsCompleteFile(destination)) return;
            Invoke(chart, "Refresh", new object[0]);
        }
        throw new IOException("Chart export did not produce a complete PNG.");
    }
}
