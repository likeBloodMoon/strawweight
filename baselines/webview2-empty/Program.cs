// A small native shell around the system web view (WebView2), showing one line of text.
// This is the shape of app that looks light on disk and is a browser in memory.
using System;
using System.Windows.Forms;
using Microsoft.Web.WebView2.WinForms;

static class Program
{
    [STAThread]
    static void Main()
    {
        Application.EnableVisualStyles();
        Application.SetHighDpiMode(HighDpiMode.SystemAware);
        var form = new Form { Text = "Empty window", Width = 560, Height = 640 };
        var view = new WebView2 { Dock = DockStyle.Fill };
        form.Controls.Add(view);
        form.Load += async (_, _) =>
        {
            await view.EnsureCoreWebView2Async();
            view.NavigateToString("<!doctype html><meta charset=\"utf-8\"><title>Empty window</title><p>Hello.</p>");
        };
        Application.Run(form);
    }
}
