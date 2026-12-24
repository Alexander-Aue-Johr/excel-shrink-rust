using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Windows.Forms;

// Inert private-desktop fixture. The button marker detects unintended consent clicks.
public static class OfficePrivacyDialog
{
    [STAThread]
    public static void Main(string[] args)
    {
        string ready = args[0];
        string accepted = args[1];
        bool complete = args[2] == "complete";
        Application.EnableVisualStyles();
        using (var owner = new Form { Text = "Owned privacy fixture", Size = new Size(480, 260) })
        using (var dialog = new Form { Text = "Microsoft respects your privacy", Size = new Size(420, 220) })
        {
            dialog.Controls.Add(new Label {
                Text = "Required diagnostic data", AutoSize = true, Location = new Point(20, 20)
            });
            dialog.Controls.Add(new Label {
                Text = complete ? "Your privacy settings" : "Incomplete fixture text",
                AutoSize = true, Location = new Point(20, 60)
            });
            var next = new Button { Text = "Next", Location = new Point(20, 110) };
            next.Click += (sender, eventArgs) => File.WriteAllText(accepted, "unexpected button click");
            dialog.Controls.Add(next);
            dialog.Shown += (sender, eventArgs) => File.WriteAllText(ready, Process.GetCurrentProcess().Id.ToString());
            owner.Shown += (sender, eventArgs) => dialog.ShowDialog(owner);
            Application.Run(owner);
        }
    }
}
