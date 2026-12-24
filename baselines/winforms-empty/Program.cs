// The smallest honest Windows Forms app: one empty window.
using System;
using System.Windows.Forms;

static class Program
{
    [STAThread]
    static void Main()
    {
        Application.EnableVisualStyles();
        Application.SetHighDpiMode(HighDpiMode.SystemAware);
        Application.Run(new Form { Text = "Empty window", Width = 560, Height = 640 });
    }
}
