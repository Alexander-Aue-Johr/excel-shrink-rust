using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Windows.Forms;

// Inert private-desktop fixture: the marker detects any unintended button action.
public static class OfficeSigninDialog
{
    [STAThread]
    public static void Main(string[] args)
    {
        string ready = args[0];
        string accepted = args[1];
        bool complete = args[2] == "complete";
        Application.EnableVisualStyles();
        using (var owner = new Form { Text = "Owned sign-in fixture", Size = new Size(480, 300) })
        using (var dialog = new Form { Text = "Sign in to set up Office", Size = new Size(440, 250) })
        {
            dialog.Controls.Add(new Label {
                Text = "Sign in to get started with Office",
                AutoSize = true, Location = new Point(20, 20)
            });
            dialog.Controls.Add(new Label {
                Text = complete ? "I have a product key" : "Incomplete fixture text",
                AutoSize = true, Location = new Point(20, 60)
            });
            var signIn = new Button {
                Text = "Sign in or create account", Size = new Size(220, 30),
                Location = new Point(20, 110)
            };
            signIn.Click += (sender, eventArgs) => File.WriteAllText(accepted, "unexpected button click");
            dialog.Controls.Add(signIn);
            dialog.Shown += (sender, eventArgs) => File.WriteAllText(ready, Process.GetCurrentProcess().Id.ToString());
            owner.Shown += (sender, eventArgs) => dialog.ShowDialog(owner);
            Application.Run(owner);
        }
    }
}
