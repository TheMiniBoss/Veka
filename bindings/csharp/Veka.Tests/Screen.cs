using System.Collections.Concurrent;
using System.Runtime.ExceptionServices;
using Veka.Interop;

namespace Veka.Tests;

/// <summary>A view drawn in memory, used as a person does: what it shows, clicks, text.</summary>
internal sealed unsafe class Screen : IDisposable
{
    private readonly VekaHost* host;
    private readonly void* content;
    private byte[] pixels = [];
    private double now;

    internal sealed record Node(string Role, string Label, string Value, float X, float Y, float Width, float Height);

    internal Screen(Func<Element> view, float width = 400, float height = 400)
    {
        content = Callbacks.Own(view);
        host = Native.veka_host_new(null, null, &Window.Build, content);
        if (host is null)
        {
            throw VekaException.Last();
        }
        App.Check(Native.veka_host_resize(host, width, height, 1));
        Draw();
    }

    public void Dispose()
    {
        Native.veka_host_free(host);
        System.Runtime.InteropServices.GCHandle.FromIntPtr((nint)content).Free();
    }

    /// <summary>Draws until nothing moves.</summary>
    internal void Draw()
    {
        for (var i = 0; i < 600 && Native.veka_host_needs_frame(host) == 1; i++)
        {
            uint w, h;
            App.Check(Native.veka_host_pixel_size(host, &w, &h));
            Width = (int)w;
            pixels = pixels.Length == w * h * 4 ? pixels : new byte[w * h * 4];
            now += 1.0 / 30;
            fixed (byte* p = pixels)
            {
                if (Native.veka_host_render_rgba(host, now, p, (nuint)pixels.Length, null, null) < 0)
                {
                    throw VekaException.Last();
                }
            }
        }
    }

    private int Width { get; set; }

    internal (byte R, byte G, byte B) Pixel(int x, int y)
    {
        var i = (y * Width + x) * 4;
        return (pixels[i], pixels[i + 1], pixels[i + 2]);
    }

    internal List<Node> Nodes()
    {
        var count = Native.veka_host_accessibility_nodes(host, null, 0);
        var nodes = new VekaAccessNode[(int)count];
        fixed (VekaAccessNode* p = nodes)
        {
            Native.veka_host_accessibility_nodes(host, p, count);
        }
        return [.. nodes.Select(n => new Node(
            Utf8.Read(n.role) ?? "", Utf8.Read(n.label) ?? "", Utf8.Read(n.value) ?? "", n.x, n.y, n.width, n.height))];
    }

    /// <summary>Every text shown, a line each.</summary>
    internal string Texts => string.Join("\n", Nodes().Select(n => n.Label.Length > 0 ? n.Label : n.Value).Where(t => t.Length > 0));

    internal bool Shows(string text) => Nodes().Any(n => n.Label == text || n.Value == text);

    internal void Click(string label) => Click(Nodes().FirstOrDefault(n => n.Label == label && n.Width > 0)
        ?? throw new InvalidOperationException($"no \"{label}\" in:\n{Texts}"));

    internal void Click(Node node)
    {
        float x = node.X + node.Width / 2, y = node.Y + node.Height / 2;
        Send(new() { kind = VekaHostEventKind.PointerMoved, x = x, y = y });
        Send(new() { kind = VekaHostEventKind.PointerDown, x = x, y = y });
        Send(new() { kind = VekaHostEventKind.PointerUp, x = x, y = y });
        Draw();
    }

    internal void Type(string text)
    {
        foreach (var c in text.EnumerateRunes())
        {
            Send(new() { kind = VekaHostEventKind.Char, character = (uint)c.Value });
        }
        Draw();
    }

    private void Send(VekaHostEvent e) => Native.veka_host_event(host, &e);
}

/// <summary>The thread of the interface: the tests use Veka only there.</summary>
internal static class Ui
{
    private static readonly BlockingCollection<Action> Work = [];

    static Ui()
    {
        new Thread(() =>
        {
            App.EnterMainThread();
            SynchronizationContext.SetSynchronizationContext(new App.MainThreadContext());
            foreach (var work in Work.GetConsumingEnumerable())
            {
                work();
            }
        }) { IsBackground = true }.Start();
    }

    internal static void Run(Action test)
    {
        ExceptionDispatchInfo? error = null;
        using var done = new ManualResetEventSlim();
        Work.Add(() =>
        {
            try
            {
                test();
            }
            catch (Exception e)
            {
                error = ExceptionDispatchInfo.Capture(e);
            }
            finally
            {
                App.OnException = null;
                done.Set();
            }
        });
        done.Wait();
        error?.Throw();
    }
}
